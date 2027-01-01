//! Windows Service Control Manager integration for the protection service.

use serde::{Deserialize, Serialize};

use crate::error::AppResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub installed: bool,
    pub running: bool,
    pub start_type: Option<String>,
    pub state: String,
    pub pid: Option<u32>,
    pub available: bool,
}

impl ServiceStatus {
    pub fn unavailable() -> Self {
        ServiceStatus {
            installed: false,
            running: false,
            start_type: None,
            state: "unavailable".into(),
            pid: None,
            available: false,
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::error::AppError;
    use crate::windows::{SERVICE_BINARY_NAME, SERVICE_DESCRIPTION, SERVICE_DISPLAY_NAME, SERVICE_NAME};
    use windows::core::PCWSTR;
    use windows::Win32::System::Services::{
        ChangeServiceConfig2W, CloseServiceHandle, ControlService, CreateServiceW,
        DeleteService, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx, StartServiceW,
        SC_MANAGER_ALL_ACCESS, SC_MANAGER_CONNECT, SERVICE_ACCEPT_STOP, SERVICE_ALL_ACCESS,
        SERVICE_AUTO_START, SERVICE_CONTROL_STOP, SERVICE_DESCRIPTIONW, SERVICE_ERROR_NORMAL,
        SERVICE_QUERY_STATUS, SERVICE_START, SERVICE_STATUS, SERVICE_STATUS_PROCESS,
        SERVICE_STOP, SERVICE_WIN32_OWN_PROCESS, SC_STATUS_PROCESS_INFO,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Query state and PID through an opened service handle.
    unsafe fn query_status_handle(
        sc: windows::Win32::System::Services::SC_HANDLE,
        name: &[u16],
    ) -> Option<(u32, u32)> {
        let svc = OpenServiceW(sc, PCWSTR(name.as_ptr()), SERVICE_QUERY_STATUS).ok()?;
        let mut status = SERVICE_STATUS_PROCESS::default();
        let mut needed = 0u32;
        let result = QueryServiceStatusEx(
            svc,
            SC_STATUS_PROCESS_INFO,
            Some(&mut status as *mut _ as *mut u8),
            std::mem::size_of::<SERVICE_STATUS_PROCESS>() as u32,
            &mut needed,
        );
        let _ = CloseServiceHandle(svc);
        result.ok()?;
        Some((status.dwCurrentState.0, status.dwProcessId))
    }

    pub fn status() -> ServiceStatus {
        unsafe {
            let Ok(sc) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT) else {
                return ServiceStatus::unavailable();
            };
            let wname = to_wide(SERVICE_NAME);
            let Ok(svc) = OpenServiceW(sc, PCWSTR(wname.as_ptr()), SERVICE_QUERY_STATUS) else {
                let _ = CloseServiceHandle(sc);
                return ServiceStatus {
                    installed: false,
                    running: false,
                    start_type: None,
                    state: "not_installed".into(),
                    pid: None,
                    available: true,
                };
            };
            let info = query_status_handle(sc, &wname);
            let _ = CloseServiceHandle(svc);
            let _ = CloseServiceHandle(sc);
            let (state_code, pid) = info.unwrap_or((0, 0));
            let (state, running) = match state_code {
                1 => ("stopped", false),
                2 => ("starting", false),
                3 => ("stopping", true),
                4 => ("running", true),
                5 => ("paused", false),
                _ => ("unknown", false),
            };
            ServiceStatus {
                installed: true,
                running,
                start_type: None,
                state: state.into(),
                pid: if pid > 0 { Some(pid) } else { None },
                available: true,
            }
        }
    }

    pub fn start() -> AppResult<()> {
        unsafe {
            let sc = OpenSCManagerW(None, None, SC_MANAGER_CONNECT)
                .map_err(|e| AppError::Windows(format!("open service manager: {e}")))?;
            let wname = to_wide(SERVICE_NAME);
            let svc = OpenServiceW(sc, PCWSTR(wname.as_ptr()), SERVICE_START | SERVICE_QUERY_STATUS)
                .map_err(|e| AppError::Windows(format!("open service: {e}")))?;
            let result = StartServiceW(svc, None)
                .map_err(|e| AppError::Windows(format!("start service: {e}")));
            let _ = CloseServiceHandle(svc);
            let _ = CloseServiceHandle(sc);
            result
        }
    }

    pub fn stop() -> AppResult<()> {
        unsafe {
            let sc = OpenSCManagerW(None, None, SC_MANAGER_CONNECT)
                .map_err(|e| AppError::Windows(format!("open service manager: {e}")))?;
            let wname = to_wide(SERVICE_NAME);
            let svc = OpenServiceW(sc, PCWSTR(wname.as_ptr()), SERVICE_STOP | SERVICE_QUERY_STATUS)
                .map_err(|e| AppError::Windows(format!("open service: {e}")))?;
            let mut status = SERVICE_STATUS::default();
            let result = ControlService(svc, SERVICE_CONTROL_STOP, &mut status)
                .map_err(|e| AppError::Windows(format!("stop service: {e}")));
            let _ = CloseServiceHandle(svc);
            let _ = CloseServiceHandle(sc);
            result
        }
    }

    /// Create the service (auto-start, LocalSystem) and start it. Requires an
    /// elevated process. `binary_path` must point to `nexguard-service.exe`.
    pub fn install(binary_path: &str) -> AppResult<()> {
        if !std::path::Path::new(binary_path).exists() {
            return Err(AppError::Windows(format!(
                "service binary not found at {binary_path}"
            )));
        }
        unsafe {
            let sc = OpenSCManagerW(None, None, SC_MANAGER_ALL_ACCESS)
                .map_err(|e| AppError::Windows(format!("open service manager (run as administrator): {e}")))?;
            let wname = to_wide(SERVICE_NAME);
            let wdisplay = to_wide(SERVICE_DISPLAY_NAME);
            let wbinary = to_wide(&format!("\"{binary_path}\""));
            let svc = match OpenServiceW(sc, PCWSTR(wname.as_ptr()), SERVICE_ALL_ACCESS) {
                Ok(s) => s,
                Err(_) => CreateServiceW(
                    sc,
                    PCWSTR(wname.as_ptr()),
                    PCWSTR(wdisplay.as_ptr()),
                    SERVICE_ALL_ACCESS,
                    SERVICE_WIN32_OWN_PROCESS,
                    SERVICE_AUTO_START,
                    SERVICE_ERROR_NORMAL,
                    PCWSTR(wbinary.as_ptr()),
                    None,
                    None,
                    None,
                    None,
                    None,
                )
                .map_err(|e| AppError::Windows(format!("create service: {e}")))?,
            };

            // Description shown in services.msc (transparency).
            let desc_text = to_wide(SERVICE_DESCRIPTION);
            let mut desc = SERVICE_DESCRIPTIONW {
                lpDescription: windows::core::PWSTR(desc_text.as_ptr() as *mut u16),
            };
            let _ = ChangeServiceConfig2W(
                svc,
                windows::Win32::System::Services::SERVICE_CONFIG_DESCRIPTION,
                Some(&mut desc as *mut _ as *mut std::ffi::c_void),
            );

            let start_result = StartServiceW(svc, None);
            let _ = CloseServiceHandle(svc);
            let _ = CloseServiceHandle(sc);
            // ERROR_SERVICE_ALREADY_RUNNING is fine.
            if let Err(e) = start_result {
                let code = e.code().0 as u32 & 0xFFFF;
                if code != 1056 {
                    return Err(AppError::Windows(format!("start service: {e}")));
                }
            }
            Ok(())
        }
    }

    /// Stop and delete the service. Requires an elevated process.
    pub fn uninstall() -> AppResult<()> {
        unsafe {
            let sc = OpenSCManagerW(None, None, SC_MANAGER_ALL_ACCESS)
                .map_err(|e| AppError::Windows(format!("open service manager (run as administrator): {e}")))?;
            let wname = to_wide(SERVICE_NAME);
            let svc = OpenServiceW(sc, PCWSTR(wname.as_ptr()), SERVICE_STOP | SERVICE_QUERY_STATUS | windows::Win32::System::Services::DELETE)
                .map_err(|e| AppError::Windows(format!("open service: {e}")))?;
            let mut status = SERVICE_STATUS::default();
            let _ = ControlService(svc, SERVICE_CONTROL_STOP, &mut status);
            let result = DeleteService(svc)
                .map_err(|e| AppError::Windows(format!("delete service: {e}")));
            let _ = CloseServiceHandle(svc);
            let _ = CloseServiceHandle(sc);
            result
        }
    }

    pub fn service_binary_path() -> Option<String> {
        // Prefer the binary next to the running application.
        if let Ok(exe) = std::env::current_exe() {
            let candidate = exe.with_file_name(SERVICE_BINARY_NAME);
            if candidate.exists() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
        let installed = format!("C:\\Program Files\\NexGuard\\{SERVICE_BINARY_NAME}");
        if std::path::Path::new(&installed).exists() {
            return Some(installed);
        }
        None
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    use crate::error::{AppError, AppResult};

    pub fn status() -> ServiceStatus {
        ServiceStatus::unavailable()
    }
    pub fn start() -> AppResult<()> {
        Err(AppError::Windows("Windows services are only available on Windows".into()))
    }
    pub fn stop() -> AppResult<()> {
        Err(AppError::Windows("Windows services are only available on Windows".into()))
    }
    pub fn install(_binary_path: &str) -> AppResult<()> {
        Err(AppError::Windows("Windows services are only available on Windows".into()))
    }
    pub fn uninstall() -> AppResult<()> {
        Err(AppError::Windows("Windows services are only available on Windows".into()))
    }
    pub fn service_binary_path() -> Option<String> {
        None
    }
}

pub use imp::{install, service_binary_path, start, status, stop, uninstall};
