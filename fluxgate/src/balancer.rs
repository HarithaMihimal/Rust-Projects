#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BackendConfig, RouteConfig};

    fn make_balancer() -> LoadBalancer {
        let route = RouteConfig {
            prefix: "/api".into(),
            backends: vec![
                BackendConfig {
                    url: "http://localhost:9001".into(),
                },
                BackendConfig {
                    url: "http://localhost:9002".into(),
                },
            ],
        };

        LoadBalancer::new(&route)
    }

    #[test]
    fn rotates_backends() {
        let balancer = make_balancer();

        assert_eq!(
            balancer.select().unwrap(),
            "http://localhost:9001"
        );

        assert_eq!(
            balancer.select().unwrap(),
            "http://localhost:9002"
        );

        assert_eq!(
            balancer.select().unwrap(),
            "http://localhost:9001"
        );
    }

    #[test]
    fn skips_unhealthy_backend() {
        let balancer = make_balancer();

        balancer.backends[0].healthy
            .store(false, Ordering::Relaxed);

        assert_eq!(
            balancer.select().unwrap(),
            "http://localhost:9002"
        );
    }
}