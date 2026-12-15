# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

Pahtecatl is an API gateway written in Rust (edition 2021, Rust 1.95+) on the Salvo web framework. It listens on `0.0.0.0:9705` by default and forwards requests to backend microservices (auth, finance, sales, storage) defined in TOML config.

## Commands

```sh
cargo build              # build
cargo run                # run (must be started from the repo root: config is loaded from ./config)
cargo test               # run all tests (unit tests at the bottom of each source file)
cargo test <name>        # run tests whose name matches <name>
cargo clippy             # lint
cargo fmt                # format
docker build -t pahtecatl .   # multi-stage build -> distroless image, copies ./config next to the binary
```

## Architecture

Request flow: `main.rs` reads `GatewayConfig`, then for each `[proxies.<name>]` entry builds a route `/<name>/{**rest_path}` whose handler is chosen by `create_gateway`. The `<name>` prefix is stripped, so `/finance/foo/bar` goes to `{target_service}:{target_port}/foo/bar`. CORS (any origin; `authorization` and `content-type` headers) and the request logger are applied to all routes. `listen_shutdown` handles graceful shutdown on Ctrl+C or SIGTERM.

There are two forwarding strategies:
- **auth** (`gateway_auth.rs`) uses Salvo's built-in `Proxy::use_reqwest_client`.
- **finance / sales / storage** (`gateway_*.rs`) are thin `Handler` impls that call the shared `redirect_to.rs`. It rebuilds the request with a shared `Arc<reqwest::Client>`, copying method, headers and body, then copies status, headers and body back. Upstream connection errors become `502 Bad Gateway`.

To add a new backend service you have to touch several places, because routing is not generic:
1. Add `[proxies.<name>]` to `config/default.toml` (and to `development.toml` if needed).
2. Create `src/gateway_<name>.rs` that implements `ApiGatewayService` (`gateway_t.rs`) and `salvo::Handler`, and declare it as a `mod` in `main.rs`.
3. Add a `GatewayType` variant and a match arm in `create_gateway.rs`.
4. Add the matching arm in the route `match` in `main.rs`.

A proxy name in config that is not matched in `create_gateway` stops startup.

## Configuration

`read_config.rs` layers its sources in this order:
1. `config/default.toml`: local hosts (`127.0.0.1`, ports 9701–9704).
2. `config/{APP_ENV}.toml`, only when `APP_ENV` is set. `config/development.toml` holds the Docker Compose hostnames; the Docker image and Compose set `APP_ENV=development`.
3. Environment variables with prefix `APP` and separator `__`, e.g. `APP__PROXIES__AUTH__TARGET_PORT`.

Each proxy entry has `target_service` (`http(s)://host`, no port or path) and `target_port`. `[server] listen` sets the listen address (default `0.0.0.0:9705`). Invalid configuration stops startup with a message naming the proxy.
