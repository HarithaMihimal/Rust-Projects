# FluxGate

A lightweight asynchronous API gateway and reverse proxy
implemented in Rust using Tokio, Axum and Reqwest.

## Features

- HTTP request forwarding
- Round-robin load balancing
- Periodic backend health checks
- Automatic exclusion of unhealthy backends
- Per-client fixed-window rate limiting
- TOML-based configuration
- Structured request logging
- Docker deployment
- Unit tests

## Architecture

Client → FluxGate → Backend Servers

## Run locally

```bash
cargo run --bin backend -- 9001
cargo run --bin backend -- 9002
cargo run --bin backend -- 9003
cargo run --bin fluxgate
```

Run each command in a separate terminal.

Gateway endpoint: http://127.0.0.1:8080/api

## Testing

```bash
cargo test
cargo clippy --all-targets
```

## Current limitations

- Rate limiting is local to each gateway instance.
- Request bodies are buffered up to 10 MB.
- Health checks use the /health endpoint.
- WebSocket upgrades are not supported.
- TLS termination is not implemented.