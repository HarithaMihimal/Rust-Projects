mod balancer;
mod config;
mod health;
mod proxy;
mod rate_limit;

use axum::{
    routing::get,
    Router,
};

use balancer::LoadBalancer;
use config::Config;
use proxy::{GatewayState, Route};
use rate_limit::RateLimiter;

use std::error::Error;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = Config::load("gateway.toml")?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(
            config.request_timeout_secs,
        ))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;

    let mut routes = Vec::new();
    let mut balancers = Vec::new();

    for route in &config.routes {
        let balancer = Arc::new(LoadBalancer::new(route));

        balancers.push(Arc::clone(&balancer));

        routes.push(Route {
            prefix: route.prefix.clone(),
            balancer,
        });
    }

    let state = Arc::new(GatewayState {
        routes,
        client: client.clone(),
        limiter: RateLimiter::new(config.requests_per_minute),
    });

    tokio::spawn(health::monitor(
        balancers,
        client,
        config.health_interval_secs,
    ));

    let app = Router::new()
        .route("/health", get(|| async { "FluxGate is running" }))
        .fallback(proxy::forward)
        .with_state(state);

    let listener = TcpListener::bind(config.listen).await?;

    tracing::info!(
        address = %config.listen,
        "FluxGate started"
    );

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;

    Ok(())
}