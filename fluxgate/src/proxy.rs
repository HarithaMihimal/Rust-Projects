use crate::balancer::LoadBalancer;
use crate::rate_limit::RateLimiter;

use axum::{
    body::{Body, to_bytes},
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};

use reqwest::Client;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

pub struct Route {
    pub prefix: String,
    pub balancer: Arc<LoadBalancer>,
}

pub struct GatewayState {
    pub routes: Vec<Route>,
    pub client: Client,
    pub limiter: RateLimiter,
}

fn matches_prefix(path: &str, prefix: &str) -> bool {
    let prefix = prefix.trim_end_matches('/');

    prefix.is_empty()
        || path == prefix
        || path.strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn clean_headers(headers: &mut HeaderMap) {
    let nominated: Vec<String> = headers
        .get_all("connection")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(|v| v.trim().to_string())
        .collect();

    for name in nominated {
        headers.remove(name.as_str());
    }

    for name in [
        "connection",
        "keep-alive",
        "proxy-authenticate",
        "proxy-authorization",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
    ] {
        headers.remove(name);
    }
}

pub async fn forward(
    State(state): State<Arc<GatewayState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
) -> Response {
    let start = Instant::now();

    if !state.limiter.allow(addr.ip()) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            "Rate limit exceeded",
        ).into_response();
    }

    let path = req.uri().path();

    let route = state.routes
        .iter()
        .filter(|r| matches_prefix(path, &r.prefix))
        .max_by_key(|r| r.prefix.len());

    let Some(route) = route else {
        return (
            StatusCode::NOT_FOUND,
            "Route not found",
        ).into_response();
    };

    let Some(backend) = route.balancer.select() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "No healthy backend",
        ).into_response();
    };

    let path_and_query = req.uri()
        .path_and_query()
        .map(|p| p.as_str())
        .unwrap_or("/");

    let target = format!("{backend}{path_and_query}");

    let (parts, body) = req.into_parts();

    let mut headers = parts.headers;
    clean_headers(&mut headers);
    headers.remove("host");

    let body = match to_bytes(body, 10 * 1024 * 1024).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return (
                StatusCode::PAYLOAD_TOO_LARGE,
                "Request body too large or invalid",
            ).into_response();
        }
    };

    let result = state.client
        .request(parts.method, &target)
        .headers(headers)
        .body(body)
        .send()
        .await;

    match result {
        Ok(upstream) => {
            let status = upstream.status();
            let mut headers = upstream.headers().clone();

            clean_headers(&mut headers);

            tracing::info!(
                backend = %backend,
                status = %status,
                latency_ms = start.elapsed().as_millis(),
                "Request forwarded"
            );

            let body = Body::from_stream(upstream.bytes_stream());

            let mut response = Response::new(body);
            *response.status_mut() = status;
            *response.headers_mut() = headers;

            response
        }

        Err(error) => {
            tracing::warn!(
                backend = %backend,
                error = %error,
                "Upstream request failed"
            );

            let status = if error.is_timeout() {
                StatusCode::GATEWAY_TIMEOUT
            } else {
                StatusCode::BAD_GATEWAY
            };

            (status, "Backend request failed").into_response()
        }
    }
}