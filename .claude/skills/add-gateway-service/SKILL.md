---
name: add-gateway-service
description: Add a new backend service (proxy/route) to the Pahtecatl gateway. Use when asked to add, register, or proxy a new microservice/backend through the gateway, or to add a new [proxies.<name>] entry.
---

# Add a backend service to the gateway

Routing is config only. `<name>` is the lowercase service name and becomes the URL prefix (letters, digits, `-`, `_`; not `health`).

`config/default.toml` (running natively; ports 9701-9704 are taken, the gateway uses 9705):

```toml
[proxies.<name>]
target_service = "http://127.0.0.1"
target_port = <port>
```

`config/development.toml` (Compose, used when `APP_ENV=development`):

```toml
[proxies.<name>]
target_service = "http://app-<name>"
target_port = <container port>
```

`target_service` is the scheme and host with no port or path.

## Verify

```sh
cargo test           # update the expected proxies in src/read_config.rs
cargo run            # from the repo root, since config is read from ./config
curl -i http://localhost:9705/<name>/<some-path>
```

The `/<name>` prefix is stripped. If nothing is listening upstream, the gateway returns `502`, which still shows the route is wired. If the backend rejects unknown host names, note that it receives the `Host` the client sent.
