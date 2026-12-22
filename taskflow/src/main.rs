
mod api;
mod db;
mod jobs;
mod workers;

use anyhow::Result;
use tokio::net::TcpListener;

use crate::api::routes::create_routes;
use crate::db::database::initialize_database;
use crate::workers::worker::start_workers;

#[tokio::main]
async fn main() -> Result<()> {

    println!("=================================");
    println!("       TASKFLOW JOB SYSTEM       ");
    println!("=================================");

    // 1. Initialize database.
    let pool = initialize_database().await?;

    // 2. Start background workers.
    start_workers(pool.clone(), 3);

    // 3. Configure API routes.
    let app = create_routes(pool);

    // 4. Start HTTP server.
    let listener = TcpListener::bind("127.0.0.1:3000").await?;

    println!("TaskFlow API running at http://127.0.0.1:3000");

    // 5. Serve API and support graceful shutdown.
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            println!("Shutdown signal received.");
        })
        .await?;

    println!("TaskFlow stopped.");

    Ok(())
}
