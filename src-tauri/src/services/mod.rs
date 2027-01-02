//! Application services: business logic that sits between the persistence
//! layer (`database`) and the command / API layers. Nothing here calls Tauri.

pub mod apps;
pub mod audit;
pub mod auth;
pub mod devices;
pub mod enforcement;
pub mod family;
pub mod homework;
pub mod notifications;
pub mod policy;
pub mod reports;
pub mod requests;
pub mod screen_time;
pub mod tamper;
pub mod web;

#[cfg(feature = "remote")]
pub mod remote;

pub const CONFIG_REV_KEY: &str = "config_rev";
