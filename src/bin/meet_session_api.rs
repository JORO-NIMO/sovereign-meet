//! Transitional same-origin session API. TLS terminates at the local proxy.
use grafana::{identity::Identity, livekit::LiveKitConfig, session_api};
use sqlx::{
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
    types::Uuid,
};
use std::{env, net::Ipv4Addr, process::ExitCode, sync::Arc, time::Duration};
use tokio::net::TcpListener;

fn required(name: &str) -> Result<String, &'static str> {
    env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or("missing required configuration")
}

async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let Ok(mut term) = signal(SignalKind::terminate()) else {
            eprintln!("Could not install shutdown handler");
            return;
        };
        tokio::select! {
            _ = term.recv() => {},
            _ = tokio::signal::ctrl_c() => {},
        }
    }
    #[cfg(not(unix))]
    if tokio::signal::ctrl_c().await.is_err() {
        eprintln!("Could not install shutdown handler");
    }
}

async fn run() -> Result<(), &'static str> {
    let tenant = required("MEET_ORG_ID")?
        .parse::<Uuid>()
        .map_err(|_| "invalid tenant")?;
    let origin = required("MEET_ORIGIN")?;
    let port = env::var("MEET_PORT")
        .unwrap_or_else(|_| "8081".into())
        .parse::<u16>()
        .map_err(|_| "invalid port")?;
    if port == 0 {
        return Err("invalid port");
    }
    let options = required("MEET_DATABASE_URL")?
        .parse::<PgConnectOptions>()
        .map_err(|_| "invalid database configuration")?
        .ssl_mode(PgSslMode::VerifyFull);
    let pool = PgPoolOptions::new()
        .max_connections(12)
        .acquire_timeout(Duration::from_secs(3))
        .connect_with(options)
        .await
        .map_err(|_| "database unavailable")?;
    let identity = Identity::new(pool.clone())
        .await
        .map_err(|_| "unsafe or unavailable database role")?;
    let livekit = match env::var("LIVEKIT_URL").ok().filter(|v| !v.is_empty()) {
        Some(url) => {
            let key = required("LIVEKIT_API_KEY")?;
            let secret = required("LIVEKIT_API_SECRET")?;
            let ttl = env::var("LIVEKIT_TTL_SECS")
                .unwrap_or_else(|_| "600".into())
                .parse::<u64>()
                .map_err(|_| "invalid LIVEKIT_TTL_SECS")?;
            Some(LiveKitConfig::new(url, key, secret, ttl)?)
        }
        None => None,
    };
    let app = session_api::router_with_media(Arc::new(identity), tenant, &origin, livekit)?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .await
        .map_err(|_| "loopback bind failed")?;
    let result = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await;
    pool.close().await;
    result.map_err(|_| "server failed")
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("Session API stopped: {reason}");
            ExitCode::FAILURE
        }
    }
}
