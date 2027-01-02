//! Shared desktop application state.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::database::migrations;
use crate::database::{self, Database};
use crate::error::AppResult;
use crate::services::enforcement::Enforcer;
use crate::services::{audit, requests};

pub struct AppState {
    pub db: Arc<Database>,
    pub stop: Arc<AtomicBool>,
}

impl AppState {
    /// Open the database, apply migrations and seed default settings.
    pub fn initialize() -> AppResult<Self> {
        let data_dir = database::default_data_dir();
        let db = Arc::new(Database::open(&data_dir)?);
        {
            let conn = db.conn();
            migrations::seed_defaults(&conn)?;
        }
        let _ = requests::expire_stale(&db);
        Ok(AppState {
            db,
            stop: Arc::new(AtomicBool::new(false)),
        })
    }

    /// If the Windows service is not running (for example on a developer
    /// machine or before installation), run the same enforcement engine
    /// inside the desktop process so protection still works while the app is
    /// open. When the service is running, it is the only enforcer.
    pub fn spawn_embedded_enforcer(&self) {
        let status = crate::windows::service_ctl::status();
        if status.available && status.running {
            return;
        }
        let db = self.db.clone();
        let stop = self.stop.clone();
        let _ = std::thread::Builder::new()
            .name("nexguard-embedded-enforcer".into())
            .spawn(move || {
                audit::record(
                    &db,
                    "desktop",
                    "enforcer.embedded_start",
                    "Windows service not active; desktop process runs the enforcement engine",
                );
                let enforcer = Enforcer::new(db.clone());
                enforcer.run(stop);
            });
    }

    /// Spawn the remote API when enabled, and a periodic housekeeping thread
    /// that keeps homework timers and service health notifications current
    /// while the app is open.
    pub fn spawn_background_tasks(&self) {
        #[cfg(feature = "remote")]
        {
            let db = self.db.clone();
            let _ = std::thread::Builder::new()
                .name("nexguard-remote-boot".into())
                .spawn(move || {
                    if let Err(e) = crate::services::remote::start_if_enabled(db) {
                        eprintln!("[nexguard] remote API not started: {e}");
                    }
                });
        }

        let db = self.db.clone();
        let stop = self.stop.clone();
        let _ = std::thread::Builder::new()
            .name("nexguard-housekeeping".into())
            .spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    let now_utc = crate::models::now_utc_string();
                    let _ = crate::services::homework::tick(&db, &now_utc);
                    if let Ok(Some(session)) = current_parent_session(&db) {
                        let _ = crate::services::tamper::check_and_notify(&db, session);
                    }
                    let mut waited = 0;
                    while waited < 15_000 && !stop.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(250));
                        waited += 250;
                    }
                }
            });
    }
}

fn current_parent_session(db: &Database) -> AppResult<Option<crate::models::Role>> {
    // The housekeeping task runs as the system, not as a logged-in user, so
    // the role is simply Parent for the health notification check.
    let _ = db;
    Ok(Some(crate::models::Role::Parent))
}
