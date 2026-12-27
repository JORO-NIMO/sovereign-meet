#![cfg(feature = "session-api")]
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use grafana::{identity::Identity, session_api};
use sqlx::{postgres::PgPoolOptions, types::Uuid};
use std::{env, sync::Arc};
use tower::ServiceExt;

const ORIGIN: &str = "https://meet.example.invalid";

async fn send(
    app: &Router,
    method: &str,
    path: &str,
    body: &str,
    origin: &str,
    csrf: bool,
    cookie: &str,
) -> axum::response::Response {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json");
    if !origin.is_empty() {
        request = request.header(header::ORIGIN, origin);
    }
    if csrf {
        request = request.header("x-meet-csrf", "1");
    }
    if !cookie.is_empty() {
        request = request.header(header::COOKIE, cookie);
    }
    app.clone()
        .oneshot(request.body(Body::from(body.to_owned())).unwrap())
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "requires isolated PostgreSQL fixture"]
async fn session_http_contract() {
    let pool = PgPoolOptions::new()
        .max_connections(3)
        .connect(&env::var("MEET_FIXTURE_DATABASE").unwrap())
        .await
        .unwrap();
    let service = Arc::new(Identity::new(pool.clone()).await.unwrap());
    let tenant = Uuid::from_u128(0x10000000000040008000000000000001);
    let challenge = service
        .enroll(
            tenant,
            "http@example.invalid",
            "a synthetic phrase for tests",
        )
        .await
        .unwrap();
    service.verify(tenant, &challenge).await.unwrap();
    assert!(session_api::router(service.clone(), tenant, "https://*").is_err());
    let app = session_api::router(service, tenant, ORIGIN).unwrap();
    let path = "/api/auth/login";
    let input = r#"{"email":"http@example.invalid","password":"a synthetic phrase for tests"}"#;
    for (origin, csrf) in [("", true), ("https://other.invalid", true), (ORIGIN, false)] {
        let res = send(&app, "POST", path, input, origin, csrf, "").await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
        assert_eq!(res.headers()[header::CACHE_CONTROL], "no-store");
    }
    assert_eq!(
        send(&app, "POST", path, &"x".repeat(4097), ORIGIN, true, "")
            .await
            .status(),
        413
    );
    assert_eq!(
        send(&app, "GET", "/api/auth/me?token=ignored", "", "", false, "")
            .await
            .status(),
        400
    );
    assert_eq!(
        send(&app, "GET", "/api/auth/me", "", "", false, "")
            .await
            .status(),
        401
    );
    let res = send(&app, "POST", path, input, ORIGIN, true, "").await;
    assert_eq!(res.status(), 204);
    let field = res.headers()[header::SET_COOKIE].to_str().unwrap();
    for flag in [
        "__Host-meet=",
        "HttpOnly",
        "Secure",
        "SameSite=Strict",
        "Path=/",
    ] {
        assert!(field.contains(flag));
    }
    let cookie = field.split(';').next().unwrap();
    assert_eq!(
        send(&app, "GET", "/api/auth/me", "", "", false, cookie)
            .await
            .status(),
        200
    );
    let duplicate = format!("{cookie}; {cookie}");
    assert_eq!(
        send(&app, "GET", "/api/auth/me", "", "", false, &duplicate)
            .await
            .status(),
        401
    );
    assert_eq!(
        send(&app, "POST", "/api/auth/logout", "", ORIGIN, true, cookie)
            .await
            .status(),
        204
    );
    assert_eq!(
        send(&app, "GET", "/api/auth/me", "", "", false, cookie)
            .await
            .status(),
        401
    );
    for _ in 0..4 {
        assert_eq!(
            send(
                &app,
                "POST",
                path,
                &input.replace("phrase", "wrong"),
                ORIGIN,
                true,
                ""
            )
            .await
            .status(),
            401
        );
    }
    assert_eq!(
        send(&app, "POST", path, input, ORIGIN, true, "")
            .await
            .status(),
        429
    );
    // Registration without a valid enrollment invitation is rejected (fail-closed).
    let bad_reg = r#"{"invite_token":"tok_0000000000000000000000000000000000000000000000000000000000000000","email":"new@example.invalid","password":"a synthetic phrase for tests"}"#;
    assert_eq!(
        send(
            &app,
            "POST",
            "/api/auth/register",
            bad_reg,
            ORIGIN,
            true,
            ""
        )
        .await
        .status(),
        401
    );
    // Verification and reset confirmation reject invalid tokens.
    assert_eq!(
        send(
            &app,
            "POST",
            "/api/auth/verify",
            r#"{"token":"tok_invalid"}"#,
            ORIGIN,
            true,
            ""
        )
        .await
        .status(),
        401
    );
    assert_eq!(
        send(
            &app,
            "POST",
            "/api/auth/reset/confirm",
            r#"{"token":"tok_invalid","password":"a synthetic phrase for tests"}"#,
            ORIGIN,
            true,
            ""
        )
        .await
        .status(),
        401
    );
    // Retired misleading/unsafe routes return 410 Gone; unauthenticated meeting creation returns 401.
    assert_eq!(
        send(&app, "GET", "/api/anticapture/status", "", "", false, "")
            .await
            .status(),
        410
    );
    assert_eq!(
        send(&app, "POST", "/api/meetings", "{}", ORIGIN, true, "")
            .await
            .status(),
        401
    );
    pool.close().await;
}
