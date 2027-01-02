//! NexGuard core library.
//!
//! Modules:
//! - `models`     plain domain data structures
//! - `database`   SQLite schema, migrations and repositories
//! - `security`   password hashing, encryption, RBAC, validation
//! - `services`   policy engine and all business logic
//! - `windows`    Win32 integration (processes, registry, services, hosts, DPAPI)
//! - `commands`   Tauri command surface (desktop shell, feature `desktop`)
//! - `app`        shared application state for the desktop shell

pub mod database;
pub mod error;
pub mod models;
pub mod security;
pub mod services;
pub mod windows;

#[cfg(feature = "desktop")]
pub mod app;
#[cfg(feature = "desktop")]
pub mod commands;
