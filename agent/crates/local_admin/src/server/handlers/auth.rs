use axum::{
    extract::{ConnectInfo, Extension, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use chrono::{Duration, Utc};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use tracing::warn;

use crate::server::types::*;
use crate::server::ServerState;
use crate::server::{check_auth, extract_token, generate_token};

const MAX_FAILED_AUTH_ATTEMPTS: u32 = 5;
const AUTH_LOCKOUT_SECONDS: i64 = 60;

fn client_ip(connect_info: Option<Extension<ConnectInfo<SocketAddr>>>) -> IpAddr {
    connect_info
        .map(|Extension(ConnectInfo(addr))| addr.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
}

async fn check_ip_rate_limit(state: &ServerState, ip: IpAddr) -> Option<i64> {
    let mut map = state.login_rate_limits.lock().await;
    let now = Utc::now();
    if let Some((_, Some(locked_until))) = map.get(&ip) {
        if *locked_until > now {
            return Some((*locked_until - now).num_seconds().max(1));
        }
        map.remove(&ip);
    }
    None
}

async fn record_auth_failure(state: &ServerState, ip: IpAddr) {
    let mut map = state.login_rate_limits.lock().await;
    let entry = map.entry(ip).or_insert((0, None));
    entry.0 += 1;
    if entry.0 >= MAX_FAILED_AUTH_ATTEMPTS {
        entry.1 = Some(Utc::now() + Duration::seconds(AUTH_LOCKOUT_SECONDS));
        warn!(
            "Rate-limited LAN/local auth from {} after {} failed attempts",
            ip, entry.0
        );
    }
}

async fn clear_auth_failures(state: &ServerState, ip: IpAddr) {
    state.login_rate_limits.lock().await.remove(&ip);
}

fn is_totp_only_on_pc(state: &ServerState) -> bool {
    state
        .service
        .storage()
        .get_meta("totp_only_on_pc")
        .ok()
        .flatten()
        .map(|v| v.trim().eq_ignore_ascii_case("true") || v.trim() == "1")
        .unwrap_or(false)
}

fn verify_totp_or_backup(
    state: &ServerState,
    totp_cfg: &famshield_storage::ParentTotpConfigRecord,
    raw_code: &str,
    now: chrono::DateTime<Utc>,
) -> bool {
    let trimmed_code = raw_code.trim();
    if trimmed_code.len() == 6 && trimmed_code.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(unprotected) =
            crate::secret_protection::unprotect_secret(&totp_cfg.encrypted_secret)
        {
            let computer_name = famshield_windows::get_computer_name();
            let account_name = format!("Parent ({})", computer_name);
            if let Ok(true) = crate::totp::TotpManager::verify_code(
                &unprotected.plaintext,
                &account_name,
                trimmed_code,
            ) {
                let mut updated_cfg = totp_cfg.clone();
                updated_cfg.last_verified_at = Some(now);
                let _ = state.service.storage().set_parent_totp_config(&updated_cfg);
                return true;
            }
        }
    }

    let code_hash = crate::totp::TotpManager::hash_backup_code(trimmed_code);
    if let Ok(true) = state
        .service
        .storage()
        .verify_and_consume_backup_code(&code_hash)
    {
        tracing::info!("Parent logged in using a single-use emergency backup code");
        return true;
    }

    false
}

pub(crate) async fn handle_get_auth_mode(
    State(state): State<ServerState>,
) -> Json<serde_json::Value> {
    let totp_enabled = state
        .service
        .storage()
        .get_parent_totp_config()
        .ok()
        .flatten()
        .map(|c| c.enabled)
        .unwrap_or(false);
    let totp_only_on_pc = totp_enabled && is_totp_only_on_pc(&state);
    Json(serde_json::json!({
        "totp_enabled": totp_enabled,
        "totp_only_on_pc": totp_only_on_pc,
    }))
}

pub(crate) async fn handle_login(
    State(state): State<ServerState>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(req): Json<LoginRequest>,
) -> impl IntoResponse {
    let ip = client_ip(connect_info);
    if let Some(retry_secs) = check_ip_rate_limit(&state, ip).await {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(LoginResponse {
                success: false,
                token: None,
                expires_at: None,
                requires_totp: None,
                temp_auth_token: None,
                message: None,
                error: Some(format!(
                    "Quá nhiều lần thử đăng nhập sai. Vui lòng thử lại sau {} giây.",
                    retry_secs
                )),
            }),
        )
            .into_response();
    }

    if is_totp_only_on_pc(&state) {
        let totp_enabled = state
            .service
            .storage()
            .get_parent_totp_config()
            .ok()
            .flatten()
            .map(|c| c.enabled)
            .unwrap_or(false);
        if totp_enabled {
            return (
                StatusCode::FORBIDDEN,
                Json(LoginResponse {
                    success: false,
                    token: None,
                    expires_at: None,
                    requires_totp: Some(true),
                    temp_auth_token: None,
                    message: None,
                    error: Some(
                        "Chế độ chỉ dùng mã OTP 1 lần đang bật. Vui lòng đăng nhập bằng mã Authenticator hoặc mã dự phòng."
                            .to_string(),
                    ),
                }),
            )
                .into_response();
        }
    }

    match state.service.authenticate_storage(&req.pin) {
        Ok(valid) if valid => {
            clear_auth_failures(&state, ip).await;
            // Check if Parent 2FA TOTP is enabled

            let totp_cfg = state
                .service
                .storage()
                .get_parent_totp_config()
                .ok()
                .flatten();

            if let Some(cfg) = totp_cfg {
                if cfg.enabled {
                    let temp_token = format!("tmp-totp-{}", generate_token());

                    let temp_expiry = Utc::now() + Duration::minutes(5);

                    state
                        .temp_auth_tokens
                        .lock()
                        .await
                        .insert(temp_token.clone(), (temp_expiry, "parent".to_string()));

                    return (

                        StatusCode::OK,

                        Json(LoginResponse {

                            success: true,

                            token: None,

                            expires_at: None,

                            requires_totp: Some(true),

                            temp_auth_token: Some(temp_token),

                            message: Some(

                                "Vui lòng nhập mã OTP 6 số từ ứng dụng Authenticator hoặc mã dự phòng"

                                    .to_string(),

                            ),

                            error: None,

                        }),

                    )

                        .into_response();
                }
            }

            let token = generate_token();

            let expires_at = Utc::now() + Duration::hours(1);

            state
                .sessions
                .lock()
                .await
                .insert(token.clone(), expires_at);

            let cookie_val = format!(
                "famshield_session={}; HttpOnly; SameSite=Strict; Path=/; Max-Age=3600",
                token
            );

            let body = Json(LoginResponse {
                success: true,

                token: Some(token),

                expires_at: Some(expires_at),

                requires_totp: Some(false),

                temp_auth_token: None,

                message: None,

                error: None,
            });

            (StatusCode::OK, [(header::SET_COOKIE, cookie_val)], body).into_response()
        }

        Ok(_) => {
            record_auth_failure(&state, ip).await;
            (
                StatusCode::UNAUTHORIZED,
                Json(LoginResponse {
                    success: false,

                    token: None,

                    expires_at: None,

                    requires_totp: None,

                    temp_auth_token: None,

                    message: None,

                    error: Some("Mã Master PIN không chính xác (Invalid Master PIN)".to_string()),
                }),
            )
                .into_response()
        }

        Err(e) => {
            warn!("Master PIN authentication error: {}", e);

            (
                StatusCode::TOO_MANY_REQUESTS,
                Json(LoginResponse {
                    success: false,

                    token: None,

                    expires_at: None,

                    requires_totp: None,

                    temp_auth_token: None,

                    message: None,

                    error: Some(format!("Lỗi xác thực: {}", e)),
                }),
            )
                .into_response()
        }
    }
}

pub(crate) async fn handle_login_totp(
    State(state): State<ServerState>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(req): Json<TotpLoginRequest>,
) -> impl IntoResponse {
    let ip = client_ip(connect_info);
    if let Some(retry_secs) = check_ip_rate_limit(&state, ip).await {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(LoginResponse {
                success: false,
                token: None,
                expires_at: None,
                requires_totp: None,
                temp_auth_token: None,
                message: None,
                error: Some(format!(
                    "Quá nhiều lần thử OTP sai. Vui lòng thử lại sau {} giây.",
                    retry_secs
                )),
            }),
        )
            .into_response();
    }
    let now = Utc::now();

    // 1. Verify temp_auth_token

    let is_valid_temp = {
        let mut tokens = state.temp_auth_tokens.lock().await;

        tokens.retain(|_, (exp, _)| *exp > now);

        if let Some((exp, _)) = tokens.get(&req.temp_auth_token) {
            *exp > now
        } else {
            false
        }
    };

    if !is_valid_temp {
        return (

            StatusCode::UNAUTHORIZED,

            Json(LoginResponse {

                success: false,

                token: None,

                expires_at: None,

                requires_totp: Some(true),

                temp_auth_token: None,

                message: None,

                error: Some(

                    "Phiên đăng nhập tạm thời đã hết hạn hoặc không hợp lệ. Vui lòng đăng nhập lại."

                        .to_string(),

                ),

            }),

        )

            .into_response();
    }

    // 2. Fetch 2FA config

    let totp_cfg = match state.service.storage().get_parent_totp_config() {
        Ok(Some(cfg)) if cfg.enabled => cfg,

        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(LoginResponse {
                    success: false,

                    token: None,

                    expires_at: None,

                    requires_totp: None,

                    temp_auth_token: None,

                    message: None,

                    error: Some("Xác thực 2FA chưa được cấu hình hoặc đã bị tắt".to_string()),
                }),
            )
                .into_response();
        }
    };

    let verified = verify_totp_or_backup(&state, &totp_cfg, &req.code, now);

    if !verified {
        record_auth_failure(&state, ip).await;
        return (
            StatusCode::UNAUTHORIZED,
            Json(LoginResponse {
                success: false,

                token: None,

                expires_at: None,

                requires_totp: Some(true),

                temp_auth_token: Some(req.temp_auth_token),

                message: None,

                error: Some("Mã OTP 6 số hoặc mã dự phòng không chính xác".to_string()),
            }),
        )
            .into_response();
    }

    // 3. Consume temp_auth_token and issue formal session token
    clear_auth_failures(&state, ip).await;

    state
        .temp_auth_tokens
        .lock()
        .await
        .remove(&req.temp_auth_token);

    let token = generate_token();

    let expires_at = now + Duration::hours(1);

    state
        .sessions
        .lock()
        .await
        .insert(token.clone(), expires_at);

    let cookie_val = format!(
        "famshield_session={}; HttpOnly; SameSite=Strict; Path=/; Max-Age=3600",
        token
    );

    let body = Json(LoginResponse {
        success: true,

        token: Some(token),

        expires_at: Some(expires_at),

        requires_totp: Some(false),

        temp_auth_token: None,

        message: Some("Xác thực 2 lớp thành công".to_string()),

        error: None,
    });

    (StatusCode::OK, [(header::SET_COOKIE, cookie_val)], body).into_response()
}

pub(crate) async fn handle_login_totp_only(
    State(state): State<ServerState>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(req): Json<TotpOnlyLoginRequest>,
) -> impl IntoResponse {
    let ip = client_ip(connect_info);
    if let Some(retry_secs) = check_ip_rate_limit(&state, ip).await {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(LoginResponse {
                success: false,
                token: None,
                expires_at: None,
                requires_totp: Some(true),
                temp_auth_token: None,
                message: None,
                error: Some(format!(
                    "Quá nhiều lần thử OTP sai. Vui lòng thử lại sau {} giây.",
                    retry_secs
                )),
            }),
        )
            .into_response();
    }

    if !is_totp_only_on_pc(&state) {
        return (
            StatusCode::BAD_REQUEST,
            Json(LoginResponse {
                success: false,
                token: None,
                expires_at: None,
                requires_totp: None,
                temp_auth_token: None,
                message: None,
                error: Some("Chế độ chỉ dùng mã OTP 1 lần chưa được bật".to_string()),
            }),
        )
            .into_response();
    }

    let totp_cfg = match state.service.storage().get_parent_totp_config() {
        Ok(Some(cfg)) if cfg.enabled => cfg,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(LoginResponse {
                    success: false,
                    token: None,
                    expires_at: None,
                    requires_totp: None,
                    temp_auth_token: None,
                    message: None,
                    error: Some("Xác thực 2FA chưa được cấu hình hoặc đã bị tắt".to_string()),
                }),
            )
                .into_response();
        }
    };

    let now = Utc::now();
    if !verify_totp_or_backup(&state, &totp_cfg, &req.code, now) {
        record_auth_failure(&state, ip).await;
        return (
            StatusCode::UNAUTHORIZED,
            Json(LoginResponse {
                success: false,
                token: None,
                expires_at: None,
                requires_totp: Some(true),
                temp_auth_token: None,
                message: None,
                error: Some("Mã OTP 6 số hoặc mã dự phòng không chính xác".to_string()),
            }),
        )
            .into_response();
    }

    clear_auth_failures(&state, ip).await;
    let token = generate_token();
    let expires_at = now + Duration::hours(1);
    state
        .sessions
        .lock()
        .await
        .insert(token.clone(), expires_at);

    let cookie_val = format!(
        "famshield_session={}; HttpOnly; SameSite=Strict; Path=/; Max-Age=3600",
        token
    );

    let body = Json(LoginResponse {
        success: true,
        token: Some(token),
        expires_at: Some(expires_at),
        requires_totp: Some(false),
        temp_auth_token: None,
        message: Some("Đăng nhập bằng mã OTP 1 lần thành công".to_string()),
        error: None,
    });

    (StatusCode::OK, [(header::SET_COOKIE, cookie_val)], body).into_response()
}

pub(crate) async fn handle_get_totp_status(
    State(state): State<ServerState>,

    headers: HeaderMap,

    Query(query): Query<QueryParams>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    if !check_auth(&state, &headers, query.token.as_deref()).await {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Unauthorized" })),
        ));
    }

    let cfg = state
        .service
        .storage()
        .get_parent_totp_config()
        .unwrap_or(None);

    let unused_backup_codes = state
        .service
        .storage()
        .count_unused_backup_codes()
        .unwrap_or(0);

    let (enabled, created_at, last_verified_at) = match cfg {
        Some(c) => (
            c.enabled,
            Some(c.created_at.to_rfc3339()),
            c.last_verified_at.map(|dt| dt.to_rfc3339()),
        ),

        None => (false, None, None),
    };

    let totp_only_on_pc = enabled && is_totp_only_on_pc(&state);

    Ok(Json(serde_json::json!({

        "enabled": enabled,

        "created_at": created_at,

        "last_verified_at": last_verified_at,

        "unused_backup_codes": unused_backup_codes,

        "totp_only_on_pc": totp_only_on_pc,

    })))
}

pub(crate) async fn handle_set_totp_pc_mode(
    State(state): State<ServerState>,
    headers: HeaderMap,
    Query(query): Query<QueryParams>,
    Json(req): Json<SetTotpPcModeRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    if !check_auth(&state, &headers, query.token.as_deref()).await {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Unauthorized" })),
        ));
    }

    if req.totp_only_on_pc {
        let totp_enabled = state
            .service
            .storage()
            .get_parent_totp_config()
            .ok()
            .flatten()
            .map(|c| c.enabled)
            .unwrap_or(false);
        if !totp_enabled {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "error": "Cần kích hoạt 2FA Authenticator trước khi tắt PIN tĩnh trên PC"
                })),
            ));
        }
    }

    state
        .service
        .storage()
        .set_meta(
            "totp_only_on_pc",
            if req.totp_only_on_pc { "true" } else { "false" },
        )
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("Lỗi lưu cấu hình: {}", e) })),
            )
        })?;

    Ok(Json(serde_json::json!({
        "success": true,
        "totp_only_on_pc": req.totp_only_on_pc,
        "message": if req.totp_only_on_pc {
            "Đã bật chế độ chỉ dùng mã OTP 1 lần trên PC (tắt PIN tĩnh)"
        } else {
            "Đã cho phép đăng nhập lại bằng Master PIN + OTP"
        }
    })))
}

pub(crate) async fn handle_setup_totp(
    State(state): State<ServerState>,

    headers: HeaderMap,

    Query(query): Query<QueryParams>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    if !check_auth(&state, &headers, query.token.as_deref()).await {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Unauthorized" })),
        ));
    }

    let computer_name = famshield_windows::get_computer_name();

    let account_name = format!("Parent ({})", computer_name);

    let (secret, url, qr_base64, backup_codes) =
        match crate::totp::TotpManager::generate_setup(&account_name) {
            Ok(res) => res,

            Err(e) => {
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error": format!("Lỗi khởi tạo TOTP: {}", e) })),
                ));
            }
        };

    let expiry = Utc::now() + Duration::minutes(10);

    *state.pending_totp_setup.lock().await = Some((secret.clone(), backup_codes.clone(), expiry));

    Ok(Json(serde_json::json!({

        "success": true,

        "secret": secret,

        "url": url,

        "qr_base64": qr_base64,

        "backup_codes": backup_codes,

    })))
}

pub(crate) async fn handle_confirm_totp(
    State(state): State<ServerState>,

    headers: HeaderMap,

    Query(query): Query<QueryParams>,

    Json(req): Json<ConfirmTotpRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    if !check_auth(&state, &headers, query.token.as_deref()).await {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Unauthorized" })),
        ));
    }

    let pending = state.pending_totp_setup.lock().await.take();

    let (secret, backup_codes, expiry) = match pending {
        Some(p) if p.2 > Utc::now() => p,

        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({

                    "error": "Yêu cầu thiết lập TOTP đã hết hạn hoặc chưa được tạo. Vui lòng bấm tạo lại mã QR."

                })),
            ));
        }
    };

    let computer_name = famshield_windows::get_computer_name();

    let account_name = format!("Parent ({})", computer_name);

    match crate::totp::TotpManager::verify_code(&secret, &account_name, &req.code) {
        Ok(true) => {
            let encrypted = match crate::secret_protection::protect_secret(&secret) {
                Ok(enc) => enc,

                Err(e) => {
                    return Err((
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(
                            serde_json::json!({ "error": format!("Lỗi bảo vệ khóa bằng DPAPI: {}", e) }),
                        ),
                    ));
                }
            };

            let now = Utc::now();

            let config = famshield_storage::ParentTotpConfigRecord {
                enabled: true,

                encrypted_secret: encrypted,

                created_at: now,

                last_verified_at: Some(now),
            };

            if let Err(e) = state.service.storage().set_parent_totp_config(&config) {
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error": format!("Lỗi lưu cấu hình 2FA: {}", e) })),
                ));
            }

            let code_hashes: Vec<String> = backup_codes
                .iter()
                .map(|code| crate::totp::TotpManager::hash_backup_code(code))
                .collect();

            if let Err(e) = state
                .service
                .storage()
                .save_parent_backup_codes(&code_hashes)
            {
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error": format!("Lỗi lưu mã dự phòng: {}", e) })),
                ));
            }

            Ok(Json(serde_json::json!({

                "success": true,

                "message": "Đã kích hoạt xác thực 2 lớp (2FA TOTP) thành công"

            })))
        }

        Ok(false) => {
            *state.pending_totp_setup.lock().await = Some((secret, backup_codes, expiry));

            Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({

                    "error": "Mã xác nhận 6 số không chính xác. Vui lòng kiểm tra lại đồng hồ của điện thoại và máy tính."

                })),
            ))
        }

        Err(e) => {
            *state.pending_totp_setup.lock().await = Some((secret, backup_codes, expiry));

            Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": format!("Lỗi xác thực mã TOTP: {}", e) })),
            ))
        }
    }
}

pub(crate) async fn handle_disable_totp(
    State(state): State<ServerState>,

    headers: HeaderMap,

    Query(query): Query<QueryParams>,

    Json(req): Json<DisableTotpRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    if !check_auth(&state, &headers, query.token.as_deref()).await {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Unauthorized" })),
        ));
    }

    // Authenticate Master PIN first

    match state.service.authenticate_storage(&req.pin) {
        Ok(true) => {}

        Ok(false) => {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "error": "Master PIN không chính xác" })),
            ));
        }

        Err(e) => {
            return Err((
                StatusCode::TOO_MANY_REQUESTS,
                Json(serde_json::json!({ "error": format!("Lỗi xác thực PIN: {}", e) })),
            ));
        }
    }

    // If 2FA is active and code was supplied, verify it

    if let Ok(Some(cfg)) = state.service.storage().get_parent_totp_config() {
        if cfg.enabled {
            if let Some(code) = req.code.as_deref() {
                let trimmed = code.trim();

                let mut code_valid = false;

                if trimmed.len() == 6 && trimmed.chars().all(|c| c.is_ascii_digit()) {
                    if let Ok(unprotected) =
                        crate::secret_protection::unprotect_secret(&cfg.encrypted_secret)
                    {
                        let computer_name =
                            std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Desktop".to_string());

                        let account_name = format!("Parent ({})", computer_name);

                        if let Ok(true) = crate::totp::TotpManager::verify_code(
                            &unprotected.plaintext,
                            &account_name,
                            trimmed,
                        ) {
                            code_valid = true;
                        }
                    }
                }

                if !code_valid {
                    let code_hash = crate::totp::TotpManager::hash_backup_code(trimmed);

                    if let Ok(consumed) = state
                        .service
                        .storage()
                        .verify_and_consume_backup_code(&code_hash)
                    {
                        if consumed {
                            code_valid = true;
                        }
                    }
                }

                if !code_valid {
                    return Err((
                        StatusCode::BAD_REQUEST,
                        Json(
                            serde_json::json!({ "error": "Mã OTP hoặc mã dự phòng không chính xác" }),
                        ),
                    ));
                }
            }
        }
    }

    if let Err(e) = state.service.storage().disable_parent_totp() {
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("Lỗi tắt 2FA: {}", e) })),
        ));
    }
    let _ = state.service.storage().set_meta("totp_only_on_pc", "false");

    Ok(Json(serde_json::json!({

        "success": true,

        "message": "Đã tắt tính năng xác thực 2 lớp (2FA)"

    })))
}

pub(crate) async fn handle_logout(
    State(state): State<ServerState>,

    headers: HeaderMap,

    Query(query): Query<QueryParams>,
) -> impl IntoResponse {
    if let Some(tok) = extract_token(&headers, query.token.as_deref()) {
        state.sessions.lock().await.remove(&tok);
    }

    let clear_cookie = "famshield_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0";

    (
        StatusCode::OK,
        [(header::SET_COOKIE, clear_cookie)],
        Json(serde_json::json!({ "success": true })),
    )
}

pub(crate) async fn handle_verify(
    State(state): State<ServerState>,

    headers: HeaderMap,

    Query(query): Query<QueryParams>,
) -> impl IntoResponse {
    let auth = check_auth(&state, &headers, query.token.as_deref()).await;

    Json(VerifyResponse {
        authenticated: auth,
    })
}

pub(crate) async fn handle_change_pin(
    State(state): State<ServerState>,

    headers: HeaderMap,

    Query(query): Query<QueryParams>,

    Json(req): Json<ChangePinRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    if !check_auth(&state, &headers, query.token.as_deref()).await {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Unauthorized" })),
        ));
    }

    if let Some(curr) = &req.current_pin {
        match state.service.authenticate_storage(curr) {
            Ok(true) => match state.service.set_master_pin(&req.new_pin) {
                Ok(key) => Ok(Json(
                    serde_json::json!({ "success": true, "recovery_key": key }),
                )),

                Err(e) => Err((
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({ "error": format!("Failed to set PIN: {}", e) })),
                )),
            },

            Ok(false) => Err((
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "error": "Mã PIN hiện tại không chính xác" })),
            )),

            Err(e) => Err((
                StatusCode::TOO_MANY_REQUESTS,
                Json(serde_json::json!({ "error": format!("Lỗi xác thực: {}", e) })),
            )),
        }
    } else if let Some(rec) = &req.recovery_key {
        match state.service.reset_pin_with_recovery_key(rec, &req.new_pin) {
            Ok(()) => Ok(Json(serde_json::json!({ "success": true }))),

            Err(e) => Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": format!("Lỗi khôi phục: {}", e) })),
            )),
        }
    } else {
        Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Cần cung cấp current_pin hoặc recovery_key" })),
        ))
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct RecoveryChallengeQuery {
    pub regenerate: Option<bool>,
}

#[derive(serde::Deserialize)]
pub(crate) struct RecoveryResetRequest {
    pub response_code: String,
    pub new_pin: String,
}

pub(crate) async fn handle_get_recovery_challenge(
    State(state): State<ServerState>,
    Query(query): Query<RecoveryChallengeQuery>,
) -> Result<Json<crate::RecoveryChallengeInfo>, (StatusCode, Json<serde_json::Value>)> {
    let force_new = query.regenerate.unwrap_or(false);
    crate::MasterPinAuthenticator::get_or_create_recovery_challenge(
        state.service.storage(),
        force_new,
    )
    .map(Json)
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("Không thể tạo Khóa 1: {}", e) })),
        )
    })
}

pub(crate) async fn handle_recovery_reset_pin(
    State(state): State<ServerState>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(req): Json<RecoveryResetRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let ip = client_ip(connect_info);
    if let Some(retry_secs) = check_ip_rate_limit(&state, ip).await {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({
                "success": false,
                "error": format!("Thử sai quá nhiều lần. Vui lòng thử lại sau {} giây.", retry_secs)
            })),
        ));
    }

    let trimmed_pin = req.new_pin.trim();
    if trimmed_pin.len() != 6 || !trimmed_pin.chars().all(|c| c.is_ascii_digit()) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "success": false,
                "error": "Master PIN mới phải gồm đúng 6 chữ số."
            })),
        ));
    }

    match crate::MasterPinAuthenticator::reset_pin_with_challenge_response(
        state.service.storage(),
        &req.response_code,
        trimmed_pin,
    ) {
        Ok(()) => {
            clear_auth_failures(&state, ip).await;
            Ok(Json(serde_json::json!({
                "success": true,
                "message": "Đã đặt lại Master PIN mới thành công!"
            })))
        }
        Err(crate::AuthError::InvalidRecoveryKey) => {
            record_auth_failure(&state, ip).await;
            Err((
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "success": false,
                    "error": "Khóa 2 không chính xác hoặc chưa có Khóa 1 đang chờ."
                })),
            ))
        }
        Err(e) => Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "success": false,
                "error": format!("Lỗi đặt lại Master PIN: {}", e)
            })),
        )),
    }
}
