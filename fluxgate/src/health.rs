use crate::balancer::LoadBalancer;
use reqwest::Client;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tokio::time;

pub async fn monitor(
    balancers: Vec<Arc<LoadBalancer>>,
    client: Client,
    interval_secs: u64,
) {
    let mut interval =
        time::interval(Duration::from_secs(interval_secs));

    loop {
        interval.tick().await;

        for balancer in &balancers {
            for backend in &balancer.backends {
                let health_url =
                    format!("{}/health", backend.url);

                let healthy = match client.get(&health_url).send().await {
                    Ok(response) => response.status().is_success(),
                    Err(_) => false,
                };

                let previous = backend.healthy
                    .swap(healthy, Ordering::Relaxed);

                if previous != healthy {
                    tracing::info!(
                        backend = %backend.url,
                        healthy = healthy,
                        "Backend health changed"
                    );
                }
            }
        }
    }
}