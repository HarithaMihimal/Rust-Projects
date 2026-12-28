use crate::config::RouteConfig;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

pub struct Backend {
    pub url: String,
    pub healthy: AtomicBool,
}

pub struct LoadBalancer {
    pub backends: Vec<Backend>,
    next: AtomicUsize,
}

impl LoadBalancer {
    pub fn new(route: &RouteConfig) -> Self {
        let backends = route
            .backends
            .iter()
            .map(|backend| Backend {
                url: backend.url.trim_end_matches('/').to_string(),
                healthy: AtomicBool::new(true),
            })
            .collect();

        Self {
            backends,
            next: AtomicUsize::new(0),
        }
    }

    pub fn select(&self) -> Option<String> {
        let total = self.backends.len();

        if total == 0 {
            return None;
        }

        let start = self.next.fetch_add(1, Ordering::Relaxed);

        for offset in 0..total {
            let index = start.wrapping_add(offset) % total;
            let backend = &self.backends[index];

            if backend.healthy.load(Ordering::Relaxed) {
                return Some(backend.url.clone());
            }
        }

        None
    }
}
