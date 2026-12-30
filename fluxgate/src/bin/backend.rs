use axum::{
    routing::get,
    Json,
    Router,
};
use std::net::SocketAddr;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let port: u16 = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "9001".to_string())
        .parse()
        .expect("Port must be a valid number");

    let app = Router::new()
        .route("/health", get(|| async { "OK" }))
        .route(
            "/api",
            get(move || async move {
                Json(serde_json::json!({
                    "message": "Response from backend",
                    "port": port
                }))
            }),
        );

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = TcpListener::bind(addr).await.unwrap();

    println!("Backend running on {addr}");

    axum::serve(listener, app).await.unwrap();
}