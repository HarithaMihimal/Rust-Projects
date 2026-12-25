use serde::Deserialize;
use std::error::Error;
use std::fs;
use std::net::SocketAddr;

#[derive(Debug, Deserialize)]
pub struct Config {
    pub listen: SocketAddr,
    pub health_interval_secs: u64,
    pub requests_per_minute: usize,
    pub request_timeout_secs: u64,
    pub routes: Vec<RouteConfig>,
}

#[derive(Debug, Deserialize)]
pub struct RouteConfig {
    pub prefix: String,
    pub backends: Vec<BackendConfig>,
}

#[derive(Debug, Deserialize)]
pub struct BackendConfig {
    pub url: String,
}

impl Config {
    pub fn load(path: &str) -> Result<Self, Box<dyn Error>> {
        let content = fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;

        if config.health_interval_secs == 0
            || config.request_timeout_secs == 0
            || config.requests_per_minute == 0
            || config.routes.is_empty()
        {
            return Err("Invalid gateway configuration".into());
        }

        for route in &config.routes {
            if !route.prefix.starts_with('/')
                || route.backends.is_empty()
            {
                return Err("Invalid route configuration".into());
            }

            for backend in &route.backends {
                let url = reqwest::Url::parse(&backend.url)?;

                if !matches!(url.scheme(), "http" | "https")
                    || url.host_str().is_none()
                    || url.query().is_some()
                    || url.fragment().is_some()
                    || url.path() != "/"
                {
                    return Err("Backend must be an HTTP origin".into());
                }
            }
        }

        Ok(config)
    }
}