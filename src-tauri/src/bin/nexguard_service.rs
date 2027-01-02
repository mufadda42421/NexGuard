//! NexGuard protection service (`nexguard-service.exe`).
//!
//! A normal Windows service registered with the Service Control Manager under
//! the name `NexGuardProtection`. It runs the enforcement engine from
//! `nexguard_lib::services::enforcement` every five seconds. It is visible in
//! services.msc, stops cleanly on request and is removed by an administrator
//! through the installer or the app's Settings page.

#[cfg(windows)]
mod win {
    use std::ffi::OsString;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    use nexguard_lib::database::{self, migrations, Database};
    use nexguard_lib::services::enforcement::Enforcer;
    use nexguard_lib::windows::SERVICE_NAME;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows_service::service::{
        ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
        ServiceType,
    };
    use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
    use windows_service::{define_windows_service, service_dispatcher};

    define_windows_service!(ffi_service_main, nexguard_service_main);

    pub fn main() -> windows_service::Result<()> {
        service_dispatcher::start(SERVICE_NAME, ffi_service_main)
    }

    fn nexguard_service_main(_arguments: Vec<OsString>) {
        if let Err(e) = run() {
            eprintln!("[nexguard-service] fatal: {e}");
        }
    }

    /// Single instance guard. Two services cannot run at once because the SCM
    /// only allows one instance per service, and a named mutex also blocks a
    /// second manually started copy.
    fn acquire_single_instance() -> bool {
        let name: Vec<u16> = "Global\\NexGuardProtectionServiceMutex\0".encode_utf16().collect();
        unsafe {
            match CreateMutexW(None, false, PCWSTR(name.as_ptr())) {
                Ok(_handle) => GetLastError() != ERROR_ALREADY_EXISTS,
                Err(_) => false,
            }
        }
    }

    fn run() -> Result<(), Box<dyn std::error::Error>> {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_handler = stop.clone();

        let status_handle = service_control_handler::register(SERVICE_NAME, move |control| match control {
            ServiceControl::Stop | ServiceControl::Shutdown => {
                stop_for_handler.store(true, Ordering::SeqCst);
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            _ => ServiceControlHandlerResult::NotImplemented,
        })?;

        status_handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: ServiceState::Running,
            controls_accepted: ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
            exit_code: ServiceExitCode::Win32(0),
            checkpoint: 0,
            wait_hint: Duration::from_secs(10),
            process_id: None,
        })?;

        if !acquire_single_instance() {
            eprintln!("[nexguard-service] another instance is already running; exiting");
            let _ = status_handle.set_service_status(ServiceStatus {
                service_type: ServiceType::OWN_PROCESS,
                current_state: ServiceState::Stopped,
                controls_accepted: ServiceControlAccept::empty(),
                exit_code: ServiceExitCode::Win32(0),
                checkpoint: 0,
                wait_hint: Duration::ZERO,
                process_id: None,
            });
            return Ok(());
        }

        let data_dir = database::default_data_dir();
        let db = Arc::new(Database::open(&data_dir)?);
        {
            let conn = db.conn();
            migrations::seed_defaults(&conn)?;
        }

        #[cfg(feature = "remote")]
        {
            if let Err(e) = nexguard_lib::services::remote::start_if_enabled(db.clone()) {
                eprintln!("[nexguard-service] remote API not started: {e}");
            }
        }

        let enforcer = Enforcer::new(db.clone());
        enforcer.run(stop);

        let _ = status_handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: ServiceState::Stopped,
            controls_accepted: ServiceControlAccept::empty(),
            exit_code: ServiceExitCode::Win32(0),
            checkpoint: 0,
            wait_hint: Duration::ZERO,
            process_id: None,
        });
        Ok(())
    }
}

#[cfg(windows)]
fn main() {
    if let Err(e) = win::main() {
        eprintln!("[nexguard-service] dispatcher error: {e}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("nexguard-service is a Windows service and only runs on Windows.");
    std::process::exit(1);
}
