use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct Window {
    start: Instant,
    count: usize,
}

pub struct RateLimiter {
    limit: usize,
    clients: Mutex<HashMap<IpAddr, Window>>,
}

impl RateLimiter {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            clients: Mutex::new(HashMap::new()),
        }
    }

    pub fn allow(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let duration = Duration::from_secs(60);

        let mut clients = self.clients.lock().unwrap();

        clients.retain(|_, window| {
            now.duration_since(window.start) < duration
        });

        let window = clients.entry(ip).or_insert(Window {
            start: now,
            count: 0,
        });

        if window.count >= self.limit {
            return false;
        }

        window.count += 1;
        true
    }
}