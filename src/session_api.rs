//! Single-tenant session routes. Serve only behind the configured same-origin HTTPS proxy.
use crate::{
    identity::{Identity, IdentityError},
    livekit::{LiveKitConfig, MediaGrant},
    meetings::Meetings,
};
use axum::{
    extract::{DefaultBodyLimit, Path, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode, Uri},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Uuid;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::Semaphore;

const COOKIE: &str = "__Host-meet";
const WINDOW: Duration = Duration::from_secs(60);

#[derive(Clone)]
struct Context {
    identity: Arc<Identity>,
    meetings: Arc<Meetings>,
    livekit: Option<Arc<LiveKitConfig>>,
    tenant: Uuid,
    origin: HeaderValue,
    limits: Arc<Mutex<Limits>>,
    capacity: Arc<Semaphore>,
}

struct Limits {
    since: Instant,
    total: usize,
    logins: HashMap<String, usize>,
}

impl Limits {
    fn allow(&mut self, principal: Option<&str>) -> bool {
        if self.since.elapsed() >= WINDOW {
            self.since = Instant::now();
            self.total = 0;
            self.logins.clear();
        }
        if let Some(email) = principal {
            let key = email.trim().to_lowercase();
            if self.logins.len() >= 600 && !self.logins.contains_key(&key) {
                return false;
            }
            let count = self.logins.entry(key).or_default();
            if *count >= 5 {
                return false;
            }
            *count += 1;
        } else {
            if self.total >= 600 {
                return false;
            }
            self.total += 1;
        }
        true
    }
}

impl Context {
    fn permit(&self, email: Option<&str>) -> bool {
        self.limits
            .lock()
            .is_ok_and(|mut limits| limits.allow(email))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    email: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Register {
    invite_token: String,
    email: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Verify {
    token: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResetConfirm {
    token: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MeetingRef {
    meeting_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AdmitPeer {
    meeting_id: String,
    user_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConsentVote {
    meeting_id: String,
    ballot_id: String,
    approved: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConsentRevoke {
    meeting_id: String,
    ballot_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartRecording {
    ballot_id: String,
    retain_days: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StopRecording {
    recording_id: String,
}

fn parse_uuid(raw: &str) -> Result<Uuid, Response> {
    Uuid::parse_str(raw).map_err(|_| reject(StatusCode::BAD_REQUEST))
}

#[derive(Serialize)]
struct Profile {
    user_id: String,
    administrator: bool,
}

fn reject(code: StatusCode) -> Response {
    (code, Json(serde_json::json!({"error":code.as_u16()}))).into_response()
}

fn failure(err: IdentityError) -> Response {
    reject(match err {
        IdentityError::Denied | IdentityError::InvalidInput => StatusCode::UNAUTHORIZED,
        IdentityError::Busy => StatusCode::TOO_MANY_REQUESTS,
        IdentityError::Storage => StatusCode::SERVICE_UNAVAILABLE,
    })
}

fn cookie(headers: &HeaderMap) -> Option<&str> {
    let mut session = None;
    for field in headers.get_all(header::COOKIE) {
        for pair in field.to_str().ok()?.split(';') {
            let Some((key, value)) = pair.trim().split_once('=') else {
                continue;
            };
            if key == COOKIE {
                let entropy = value.strip_prefix("tok_")?;
                if session.is_some()
                    || entropy.len() != 64
                    || !entropy.bytes().all(|b| b.is_ascii_hexdigit())
                {
                    return None;
                }
                session = Some(value);
            }
        }
    }
    session
}

fn set_session(value: &str, remove: bool) -> Response {
    let expiry = if remove { "; Max-Age=0" } else { "" };
    let Ok(mut field) = HeaderValue::from_str(&format!(
        "{COOKIE}={value}; HttpOnly; Secure; SameSite=Strict; Path=/{expiry}"
    )) else {
        return reject(StatusCode::INTERNAL_SERVER_ERROR);
    };
    field.set_sensitive(true);
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, field)]).into_response()
}

async fn login(
    State(ctx): State<Context>,
    body: Result<Json<Login>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Json(input) = match body {
        Ok(value) => value,
        Err(error) => return reject(error.status()),
    };
    if !ctx.permit(Some(&input.email)) {
        return reject(StatusCode::TOO_MANY_REQUESTS);
    }
    match ctx
        .identity
        .login(ctx.tenant, &input.email, &input.password)
        .await
    {
        Ok(token) => set_session(&token, false),
        Err(err) => failure(err),
    }
}

async fn me(State(ctx): State<Context>, headers: HeaderMap) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    match ctx.identity.resolve(ctx.tenant, token).await {
        Ok(principal) => Json(Profile {
            user_id: principal.user_id.to_string(),
            administrator: principal.administrator,
        })
        .into_response(),
        Err(err) => failure(err),
    }
}

async fn logout(State(ctx): State<Context>, headers: HeaderMap) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    match ctx.identity.logout(ctx.tenant, token).await {
        Ok(()) | Err(IdentityError::Denied) => set_session("", true),
        Err(err) => failure(err),
    }
}

async fn register(
    State(ctx): State<Context>,
    body: Result<Json<Register>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Json(input) = match body {
        Ok(value) => value,
        Err(error) => return reject(error.status()),
    };
    if !ctx.permit(Some(&input.email)) {
        return reject(StatusCode::TOO_MANY_REQUESTS);
    }
    match ctx
        .identity
        .redeem_enrollment_invite(
            ctx.tenant,
            &input.invite_token,
            &input.email,
            &input.password,
        )
        .await
    {
        // Never return the verification challenge in the HTTP response.
        Ok(_challenge) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => failure(err),
    }
}

async fn verify(
    State(ctx): State<Context>,
    body: Result<Json<Verify>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Json(input) = match body {
        Ok(value) => value,
        Err(error) => return reject(error.status()),
    };
    match ctx.identity.verify(ctx.tenant, &input.token).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => failure(err),
    }
}

async fn reset_confirm(
    State(ctx): State<Context>,
    body: Result<Json<ResetConfirm>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Json(input) = match body {
        Ok(value) => value,
        Err(error) => return reject(error.status()),
    };
    match ctx
        .identity
        .reset(ctx.tenant, &input.token, &input.password)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => failure(err),
    }
}

async fn create_meeting(State(ctx): State<Context>, headers: HeaderMap) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    match ctx.meetings.create_meeting(ctx.tenant, token).await {
        Ok(meeting_id) => (
            StatusCode::CREATED,
            Json(serde_json::json!({"meeting_id": meeting_id.to_string()})),
        )
            .into_response(),
        Err(err) => failure(err),
    }
}

async fn join_peer(
    State(ctx): State<Context>,
    headers: HeaderMap,
    body: Result<Json<MeetingRef>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    let Json(input) = match body {
        Ok(value) => value,
        Err(error) => return reject(error.status()),
    };
    let meeting_id = match parse_uuid(&input.meeting_id) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    match ctx
        .meetings
        .join_meeting(ctx.tenant, token, meeting_id)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => failure(err),
    }
}

async fn admit_peer(
    State(ctx): State<Context>,
    headers: HeaderMap,
    body: Result<Json<AdmitPeer>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    let Json(input) = match body {
        Ok(value) => value,
        Err(error) => return reject(error.status()),
    };
    let (meeting_id, user_id) = match (parse_uuid(&input.meeting_id), parse_uuid(&input.user_id)) {
        (Ok(m), Ok(u)) => (m, u),
        (Err(resp), _) | (_, Err(resp)) => return resp,
    };
    match ctx
        .meetings
        .admit_participant(ctx.tenant, token, meeting_id, user_id)
        .await
    {
        Ok(roster_revision) => {
            Json(serde_json::json!({"roster_revision": roster_revision})).into_response()
        }
        Err(err) => failure(err),
    }
}

async fn leave_peer(
    State(ctx): State<Context>,
    headers: HeaderMap,
    body: Result<Json<MeetingRef>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    let Json(input) = match body {
        Ok(value) => value,
        Err(error) => return reject(error.status()),
    };
    let meeting_id = match parse_uuid(&input.meeting_id) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    match ctx
        .meetings
        .leave_meeting(ctx.tenant, token, meeting_id)
        .await
    {
        Ok(roster_revision) => {
            Json(serde_json::json!({"roster_revision": roster_revision})).into_response()
        }
        Err(err) => failure(err),
    }
}

async fn request_consent(
    State(ctx): State<Context>,
    headers: HeaderMap,
    body: Result<Json<MeetingRef>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    let Json(input) = match body {
        Ok(value) => value,
        Err(error) => return reject(error.status()),
    };
    let meeting_id = match parse_uuid(&input.meeting_id) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    match ctx
        .meetings
        .request_consent_ballot(ctx.tenant, token, meeting_id)
        .await
    {
        Ok(ballot_id) => (
            StatusCode::CREATED,
            Json(serde_json::json!({"ballot_id": ballot_id.to_string()})),
        )
            .into_response(),
        Err(err) => failure(err),
    }
}

async fn vote_consent(
    State(ctx): State<Context>,
    headers: HeaderMap,
    body: Result<Json<ConsentVote>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    let Json(input) = match body {
        Ok(value) => value,
        Err(error) => return reject(error.status()),
    };
    let (meeting_id, ballot_id) =
        match (parse_uuid(&input.meeting_id), parse_uuid(&input.ballot_id)) {
            (Ok(m), Ok(b)) => (m, b),
            (Err(resp), _) | (_, Err(resp)) => return resp,
        };
    match ctx
        .meetings
        .vote_consent(ctx.tenant, token, meeting_id, ballot_id, input.approved)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => failure(err),
    }
}

async fn revoke_consent(
    State(ctx): State<Context>,
    headers: HeaderMap,
    body: Result<Json<ConsentRevoke>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    let Json(input) = match body {
        Ok(value) => value,
        Err(error) => return reject(error.status()),
    };
    let (meeting_id, ballot_id) =
        match (parse_uuid(&input.meeting_id), parse_uuid(&input.ballot_id)) {
            (Ok(m), Ok(b)) => (m, b),
            (Err(resp), _) | (_, Err(resp)) => return resp,
        };
    match ctx
        .meetings
        .revoke_consent(ctx.tenant, token, meeting_id, ballot_id)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => failure(err),
    }
}

async fn consent_status(
    State(ctx): State<Context>,
    headers: HeaderMap,
    Path(raw_meeting_id): Path<String>,
) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    let meeting_id = match parse_uuid(&raw_meeting_id) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    match ctx
        .meetings
        .consent_status(ctx.tenant, token, meeting_id)
        .await
    {
        Ok(status) => Json(status).into_response(),
        Err(err) => failure(err),
    }
}

async fn retired() -> Response {
    reject(StatusCode::GONE)
}

async fn openapi_spec(State(ctx): State<Context>, headers: HeaderMap) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    match ctx.identity.resolve(ctx.tenant, token).await {
        Ok(p) if p.administrator => Json(serde_json::json!({
            "openapi": "3.1.0",
            "info": {
                "title": "Sovereign Meet API",
                "version": crate::VERSION,
            },
            "paths": {
                "/api/health": {"get": {"summary": "Liveness probe"}},
                "/api/openapi.json": {"get": {"summary": "Administrator OpenAPI contract"}},
                "/api/auth/register": {"post": {"summary": "Redeem enrollment invitation"}},
                "/api/auth/verify": {"post": {"summary": "Verify account challenge"}},
                "/api/auth/reset/confirm": {"post": {"summary": "Confirm password reset"}},
                "/api/auth/login": {"post": {"summary": "Create cookie session"}},
                "/api/auth/me": {"get": {"summary": "Current principal"}},
                "/api/auth/logout": {"post": {"summary": "Revoke cookie session"}},
                "/api/meetings": {"post": {"summary": "Create meeting"}},
                "/api/peers/join": {"post": {"summary": "Request lobby entry"}},
                "/api/peers/admit": {"post": {"summary": "Admit pending participant"}},
                "/api/peers/leave": {"post": {"summary": "Leave meeting"}},
                "/api/consensus/request": {"post": {"summary": "Open recording consent ballot"}},
                "/api/consensus/vote": {"post": {"summary": "Cast recording consent vote"}},
                "/api/consensus/revoke": {"post": {"summary": "Revoke recording consent"}},
                "/api/meetings/{meeting_id}/consensus/status": {"get": {"summary": "Honest recording consent state"}},
                "/api/meetings/{meeting_id}/media-token": {"post": {"summary": "Issue short-lived LiveKit SFU token"}},
                "/api/meetings/{meeting_id}/recordings/start": {"post": {"summary": "Start consent-gated recording"}},
                "/api/meetings/{meeting_id}/recordings/stop": {"post": {"summary": "Stop active recording"}}
            }
        }))
        .into_response(),
        Ok(_) => reject(StatusCode::FORBIDDEN),
        Err(err) => failure(err),
    }
}

async fn media_token(
    State(ctx): State<Context>,
    headers: HeaderMap,
    Path(raw_meeting_id): Path<String>,
) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    let Some(lk) = &ctx.livekit else {
        return reject(StatusCode::SERVICE_UNAVAILABLE);
    };
    let meeting_id = match parse_uuid(&raw_meeting_id) {
        Ok(id) => id,
        Err(resp) => return resp,
    };
    let (user_id, room_admin) = match ctx
        .meetings
        .is_admitted(ctx.tenant, token, meeting_id)
        .await
    {
        Ok(admitted) => admitted,
        Err(err) => return failure(err),
    };
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return reject(StatusCode::INTERNAL_SERVER_ERROR);
    };
    let org_str = ctx.tenant.to_string();
    let meeting_str = meeting_id.to_string();
    let user_str = user_id.to_string();
    match lk.issue_room_token(
        &MediaGrant {
            org_id: &org_str,
            meeting_id: &meeting_str,
            user_id: &user_str,
            can_publish: true,
            can_subscribe: true,
            can_publish_data: true,
            room_admin,
        },
        now.as_secs(),
    ) {
        Ok(jwt) => Json(serde_json::json!({
            "url": lk.url(),
            "token": jwt,
            "expires_in": lk.ttl_secs(),
        }))
        .into_response(),
        Err(_) => reject(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn start_recording(
    State(ctx): State<Context>,
    headers: HeaderMap,
    Path(raw_meeting_id): Path<String>,
    body: Result<Json<StartRecording>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    let Json(input) = match body {
        Ok(value) => value,
        Err(error) => return reject(error.status()),
    };
    let (meeting_id, ballot_id) = match (parse_uuid(&raw_meeting_id), parse_uuid(&input.ballot_id))
    {
        (Ok(m), Ok(b)) => (m, b),
        (Err(resp), _) | (_, Err(resp)) => return resp,
    };
    match ctx
        .meetings
        .start_recording(ctx.tenant, token, meeting_id, ballot_id, input.retain_days)
        .await
    {
        Ok(recording_id) => (
            StatusCode::CREATED,
            Json(serde_json::json!({"recording_id": recording_id.to_string()})),
        )
            .into_response(),
        Err(err) => failure(err),
    }
}

async fn stop_recording(
    State(ctx): State<Context>,
    headers: HeaderMap,
    Path(raw_meeting_id): Path<String>,
    body: Result<Json<StopRecording>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Some(token) = cookie(&headers) else {
        return reject(StatusCode::UNAUTHORIZED);
    };
    let Json(input) = match body {
        Ok(value) => value,
        Err(error) => return reject(error.status()),
    };
    let (meeting_id, recording_id) =
        match (parse_uuid(&raw_meeting_id), parse_uuid(&input.recording_id)) {
            (Ok(m), Ok(r)) => (m, r),
            (Err(resp), _) | (_, Err(resp)) => return resp,
        };
    match ctx
        .meetings
        .stop_recording(ctx.tenant, token, meeting_id, recording_id)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => failure(err),
    }
}

async fn handle(ctx: Context, req: Request, next: Next) -> Response {
    if req.uri().query().is_some() || req.headers().contains_key(header::AUTHORIZATION) {
        return reject(StatusCode::BAD_REQUEST);
    }
    let mut origins = req.headers().get_all(header::ORIGIN).iter();
    let origin = origins.next();
    if origins.next().is_some()
        || origin.is_some_and(|o| o != ctx.origin)
        || (req.method() == Method::POST
            && (origin.is_none() || req.headers().get("x-meet-csrf").is_none_or(|v| v != "1")))
    {
        return reject(StatusCode::FORBIDDEN);
    }
    if req.uri().path() != "/api/health" && !ctx.permit(None) {
        return reject(StatusCode::TOO_MANY_REQUESTS);
    }
    let Ok(_permit) = ctx.capacity.try_acquire() else {
        return reject(StatusCode::SERVICE_UNAVAILABLE);
    };
    tokio::time::timeout(Duration::from_secs(10), next.run(req))
        .await
        .unwrap_or_else(|_| reject(StatusCode::REQUEST_TIMEOUT))
}

async fn protect(State(ctx): State<Context>, req: Request, next: Next) -> Response {
    let mut response = handle(ctx, req, next).await;
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
    );
    response
}

pub fn router(identity: Arc<Identity>, tenant: Uuid, origin: &str) -> Result<Router, &'static str> {
    router_with_media(identity, tenant, origin, None)
}

pub fn router_with_media(
    identity: Arc<Identity>,
    tenant: Uuid,
    origin: &str,
    livekit: Option<LiveKitConfig>,
) -> Result<Router, &'static str> {
    let uri = origin.parse::<Uri>().map_err(|_| "invalid origin")?;
    let authority = uri.authority().ok_or("missing authority")?;
    if uri.scheme_str() != Some("https")
        || origin != format!("https://{authority}")
        || authority.as_str().contains(['@', '*'])
        || tenant.is_nil()
    {
        return Err("expected one HTTPS origin and a non-nil tenant");
    }
    let meetings = Arc::new(Meetings::new(identity.clone()));
    let ctx = Context {
        identity,
        meetings,
        livekit: livekit.map(Arc::new),
        tenant,
        origin: HeaderValue::from_str(origin).map_err(|_| "invalid origin")?,
        limits: Arc::new(Mutex::new(Limits {
            since: Instant::now(),
            total: 0,
            logins: HashMap::new(),
        })),
        capacity: Arc::new(Semaphore::new(32)),
    };
    Ok(Router::new()
        .route("/api/health", get(|| async { StatusCode::NO_CONTENT }))
        .route("/api/openapi.json", get(openapi_spec))
        .route("/api/auth/login", post(login))
        .route("/api/auth/register", post(register))
        .route("/api/auth/verify", post(verify))
        .route("/api/auth/reset/confirm", post(reset_confirm))
        .route("/api/auth/me", get(me))
        .route("/api/auth/logout", post(logout))
        .route("/api/meetings", post(create_meeting))
        .route("/api/peers/join", post(join_peer))
        .route("/api/peers/admit", post(admit_peer))
        .route("/api/peers/leave", post(leave_peer))
        .route("/api/consensus/request", post(request_consent))
        .route("/api/consensus/vote", post(vote_consent))
        .route("/api/consensus/revoke", post(revoke_consent))
        .route(
            "/api/meetings/{meeting_id}/consensus/status",
            get(consent_status),
        )
        .route("/api/meetings/{meeting_id}/media-token", post(media_token))
        .route(
            "/api/meetings/{meeting_id}/recordings/start",
            post(start_recording),
        )
        .route(
            "/api/meetings/{meeting_id}/recordings/stop",
            post(stop_recording),
        )
        .route("/api/anticapture/status", get(retired))
        .route("/api/quit", post(retired))
        .route("/api/cloud/sync", post(retired))
        .route("/api/cloud/status", get(retired))
        .fallback(|| async { reject(StatusCode::NOT_FOUND) })
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn_with_state(ctx.clone(), protect))
        .with_state(ctx))
}
