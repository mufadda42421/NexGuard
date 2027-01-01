//! Remote parent management API.
//!
//! Transport: HTTPS with a self-signed certificate generated on first start
//! (stored in the data directory). Authentication: every request must carry
//! `Authorization: Bearer <device pairing key>`. The key is a 256-bit random
//! secret stored encrypted in the database and compared in constant time.
//! The API is disabled by default and listens on the configured port only
//! after a parent enables it.
//!
//! The remote caller is treated as a parent (`Role::Parent`), so every service
//! function still applies its own validation and audit logging.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::{Path, Query, Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::database::{self, Database};
use crate::error::{AppError, AppResult};
use crate::models::{now_local_naive, AppRuleKind, RequestStatus, Role, WebsiteRuleKind};
use crate::security::constant_time_eq;
use crate::services::{apps, auth, devices, homework, notifications, reports, requests, screen_time, web};

#[derive(Clone)]
struct RemoteState {
    db: Arc<Database>,
}

struct ApiError(AppError);

impl From<AppError> for ApiError {
    fn from(e: AppError) -> Self {
        ApiError(e)
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(e: serde_json::Error) -> Self {
        ApiError(AppError::Serde(e))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            AppError::Auth(_) => StatusCode::UNAUTHORIZED,
            AppError::Forbidden(_) => StatusCode::FORBIDDEN,
            AppError::NotFound(_) => StatusCode::NOT_FOUND,
            AppError::Validation(_) => StatusCode::BAD_REQUEST,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(json!({ "error": self.0.kind(), "message": self.0.to_string() }))).into_response()
    }
}

type ApiResult = Result<Json<Value>, ApiError>;

/// Constant-time device key check.
async fn require_device_key(State(state): State<RemoteState>, request: Request, next: Next) -> Response {
    let provided = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|s| s.trim().to_string());
    let Some(provided) = provided else {
        return ApiError(AppError::Auth("missing bearer token".into())).into_response();
    };
    let expected = {
        let device = match devices::ensure_local_device(&state.db) {
            Ok(d) => d,
            Err(e) => return ApiError(e).into_response(),
        };
        crate::security::crypto::decrypt_string(&state.db.key, &device.device_key)
    };
    match expected {
        Ok(key) if constant_time_eq(key.as_bytes(), provided.as_bytes()) => next.run(request).await,
        _ => {
            let conn = state.db.conn();
            let _ = database::notifications::insert_audit(
                &conn,
                "remote",
                "remote.auth_failed",
                "Remote API request with invalid device key",
            );
            ApiError(AppError::Auth("invalid device key".into())).into_response()
        }
    }
}

fn ok(v: Value) -> ApiResult {
    Ok(Json(v))
}

async fn health() -> ApiResult {
    ok(json!({ "status": "ok", "service": "nexguard", "version": crate::services::tamper::SERVICE_VERSION }))
}

async fn status(State(state): State<RemoteState>) -> ApiResult {
    let summary = reports::family_summary(&state.db, Role::Parent, now_local_naive())?;
    ok(serde_json::to_value(summary)?)
}

async fn device_list(State(state): State<RemoteState>) -> ApiResult {
    let list = devices::list_devices(&state.db)?;
    ok(serde_json::to_value(list)?)
}

#[derive(Deserialize)]
struct ReportQuery {
    child_id: Option<i64>,
    days: Option<i64>,
}

async fn report(State(state): State<RemoteState>, Query(q): Query<ReportQuery>) -> ApiResult {
    let report = reports::activity_report(
        &state.db,
        Role::Parent,
        q.child_id,
        q.days.unwrap_or(7),
        now_local_naive(),
    )?;
    ok(serde_json::to_value(report)?)
}

#[derive(Deserialize)]
struct RequestQuery {
    status: Option<String>,
    child_id: Option<i64>,
}

async fn request_list(State(state): State<RemoteState>, Query(q): Query<RequestQuery>) -> ApiResult {
    let status = q.status.as_deref().and_then(RequestStatus::parse);
    let list = requests::list_requests(&state.db, Role::Parent, q.child_id, status, 100)?;
    ok(serde_json::to_value(list)?)
}

async fn request_approve(State(state): State<RemoteState>, Path(id): Path<i64>) -> ApiResult {
    let parent_id = parent_user_id(&state.db)?;
    let r = requests::approve(&state.db, Role::Parent, parent_id, id, now_local_naive())?;
    ok(serde_json::to_value(r)?)
}

async fn request_deny(State(state): State<RemoteState>, Path(id): Path<i64>) -> ApiResult {
    let parent_id = parent_user_id(&state.db)?;
    let r = requests::deny(&state.db, Role::Parent, parent_id, id)?;
    ok(serde_json::to_value(r)?)
}

#[derive(Deserialize)]
struct LimitsBody {
    daily_limit_minutes: i64,
    weekly_limit_minutes: i64,
}

async fn set_limits(State(state): State<RemoteState>, Path(id): Path<i64>, Json(body): Json<LimitsBody>) -> ApiResult {
    let child = screen_time::set_daily_weekly(
        &state.db,
        Role::Parent,
        id,
        body.daily_limit_minutes,
        body.weekly_limit_minutes,
    )?;
    ok(serde_json::to_value(child)?)
}

#[derive(Deserialize)]
struct BedtimeBody {
    bedtime_start: Option<String>,
    bedtime_end: Option<String>,
    wind_down_minutes: Option<i64>,
}

async fn set_bedtime(State(state): State<RemoteState>, Path(id): Path<i64>, Json(body): Json<BedtimeBody>) -> ApiResult {
    let child = screen_time::set_bedtime(
        &state.db,
        Role::Parent,
        id,
        body.bedtime_start.as_deref(),
        body.bedtime_end.as_deref(),
        body.wind_down_minutes.unwrap_or(30),
    )?;
    ok(serde_json::to_value(child)?)
}

#[derive(Deserialize)]
struct AppRuleBody {
    app_id: i64,
    kind: String,
    daily_limit_minutes: Option<i64>,
    allowed_window: Option<String>,
}

async fn set_app_rule(State(state): State<RemoteState>, Path(id): Path<i64>, Json(body): Json<AppRuleBody>) -> ApiResult {
    let kind = AppRuleKind::parse(&body.kind.to_lowercase())
        .ok_or_else(|| AppError::Validation("kind must be 'allow' or 'block'".into()))?;
    let rule = apps::set_app_rule(
        &state.db,
        Role::Parent,
        id,
        body.app_id,
        kind,
        body.daily_limit_minutes,
        body.allowed_window.as_deref(),
    )?;
    ok(serde_json::to_value(rule)?)
}

async fn app_list(State(state): State<RemoteState>) -> ApiResult {
    let list = apps::list_applications(&state.db, Role::Parent)?;
    ok(serde_json::to_value(list)?)
}

#[derive(Deserialize)]
struct WebsiteRuleBody {
    pattern: String,
    kind: String,
    category: Option<String>,
}

async fn set_website_rule(State(state): State<RemoteState>, Path(id): Path<i64>, Json(body): Json<WebsiteRuleBody>) -> ApiResult {
    let kind = WebsiteRuleKind::parse(&body.kind.to_lowercase())
        .ok_or_else(|| AppError::Validation("kind must be 'allow' or 'block'".into()))?;
    let rule = web::set_rule(&state.db, Role::Parent, id, &body.pattern, kind, body.category.as_deref(), None)?;
    ok(serde_json::to_value(rule)?)
}

async fn delete_website_rule(State(state): State<RemoteState>, Path(id): Path<i64>) -> ApiResult {
    web::delete_rule(&state.db, Role::Parent, id)?;
    ok(json!({ "deleted": true }))
}

#[derive(Deserialize)]
struct HomeworkBody {
    profile_id: Option<i64>,
    duration_minutes: Option<i64>,
}

async fn start_homework(State(state): State<RemoteState>, Path(id): Path<i64>, Json(body): Json<HomeworkBody>) -> ApiResult {
    let session = homework::start_session(&state.db, Role::Parent, id, body.profile_id, body.duration_minutes, now_local_naive())?;
    ok(serde_json::to_value(session)?)
}

async fn stop_homework(State(state): State<RemoteState>, Path(id): Path<i64>) -> ApiResult {
    homework::stop_session(&state.db, Role::Parent, id, "remote_stop")?;
    ok(json!({ "stopped": true }))
}

async fn notification_list(State(state): State<RemoteState>) -> ApiResult {
    let list = notifications::list(&state.db, Role::Parent, 50, false)?;
    ok(serde_json::to_value(list)?)
}

fn parent_user_id(db: &Database) -> AppResult<i64> {
    let conn = db.conn();
    conn.query_row("SELECT id FROM users WHERE role = 'parent' ORDER BY id LIMIT 1", [], |r| r.get(0))
        .map_err(|_| AppError::Internal("no parent account".into()))
}

pub fn router(db: Arc<Database>) -> Router {
    let state = RemoteState { db };
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/status", get(status))
        .route("/api/v1/devices", get(device_list))
        .route("/api/v1/apps", get(app_list))
        .route("/api/v1/reports", get(report))
        .route("/api/v1/requests", get(request_list))
        .route("/api/v1/requests/:id/approve", post(request_approve))
        .route("/api/v1/requests/:id/deny", post(request_deny))
        .route("/api/v1/children/:id/limits", put(set_limits))
        .route("/api/v1/children/:id/bedtime", put(set_bedtime))
        .route("/api/v1/children/:id/app-rules", put(set_app_rule))
        .route("/api/v1/children/:id/website-rules", put(set_website_rule))
        .route("/api/v1/children/:id/homework/start", post(start_homework))
        .route("/api/v1/children/:id/homework/stop", post(stop_homework))
        .route("/api/v1/website-rules/:id", delete(delete_website_rule))
        .route("/api/v1/notifications", get(notification_list))
        .layer(middleware::from_fn_with_state(state.clone(), require_device_key))
        .with_state(state)
}

/// Load or create the self-signed TLS certificate. Returns `(cert_pem, key_pem)`.
fn load_or_create_cert(data_dir: &std::path::Path) -> AppResult<(String, String)> {
    let cert_path = data_dir.join("remote_cert.pem");
    let key_path = data_dir.join("remote_key.pem");
    if cert_path.exists() && key_path.exists() {
        return Ok((
            std::fs::read_to_string(&cert_path)?,
            std::fs::read_to_string(&key_path)?,
        ));
    }
    std::fs::create_dir_all(data_dir)?;
    let cert = rcgen::generate_simple_self_signed(vec!["nexguard.local".to_string()])
        .map_err(|e| AppError::Crypto(format!("certificate generation failed: {e}")))?;
    let cert_pem = cert.cert.pem();
    let key_pem = cert.key_pair.serialize_pem();
    std::fs::write(&cert_path, &cert_pem)?;
    std::fs::write(&key_path, &key_pem)?;
    Ok((cert_pem, key_pem))
}

/// Start the remote API if a parent enabled it. Returns the listening port.
pub fn start_if_enabled(db: Arc<Database>) -> AppResult<Option<u16>> {
    let (enabled, port) = {
        let conn = db.conn();
        let enabled = database::notifications::get_bool_setting(&conn, "remote_api_enabled", false)?;
        let port = database::notifications::get_setting(&conn, "remote_api_port")?
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(47820);
        (enabled, port)
    };
    if !enabled {
        return Ok(None);
    }
    if port < 1024 {
        return Err(AppError::Validation("remote API port must be >= 1024".into()));
    }
    let (cert_pem, key_pem) = load_or_create_cert(&db.data_dir)?;
    let app = router(db);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    std::thread::Builder::new()
        .name("nexguard-remote".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
                Ok(rt) => rt,
                Err(e) => {
                    eprintln!("[nexguard] remote runtime failed: {e}");
                    return;
                }
            };
            rt.block_on(async move {
                let config = match axum_server::tls_rustls::RustlsConfig::from_pem(
                    cert_pem.into_bytes(),
                    key_pem.into_bytes(),
                )
                .await
                {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!("[nexguard] TLS config failed: {e}");
                        return;
                    }
                };
                eprintln!("[nexguard] remote API listening on https://{addr}/api/v1");
                if let Err(e) = axum_server::bind_rustls(addr, config)
                    .serve(app.into_make_service())
                    .await
                {
                    eprintln!("[nexguard] remote API stopped: {e}");
                }
            });
        })
        .map_err(|e| AppError::Internal(format!("cannot start remote API thread: {e}")))?;
    Ok(Some(port))
}
