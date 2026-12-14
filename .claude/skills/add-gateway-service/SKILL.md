---
name: add-gateway-service
description: Add a new backend service (proxy/route) to the Pahtecatl gateway. Use when asked to add, register, or proxy a new microservice/backend through the gateway, or to add a new [proxies.<name>] entry.
---

# Add a backend service to the gateway

Routing in Pahtecatl is not generic. A new service needs changes in **four places**, and missing any of them either fails to compile or panics at startup. Use `finance` as the reference implementation throughout. Below, `<name>` is the lowercase service name (it becomes the URL prefix) and `<Name>` is its PascalCase form.

## 1. Config

`config/default.toml` (local defaults; ports 9701–9704 are taken, the gateway itself uses 9705):

```toml
[proxies.<name>]
target_service = "http://127.0.0.1"
target_port = <port>
```

`config/development.toml` (container hostnames):

```toml
[proxies.<name>]
target_service = "http://app-<name>"
target_port = <port>
```

`APP_ENV` defaults to `development`, so the `development.toml` values win unless `APP_ENV` is set to something else. `target_service` holds the scheme and host with no port, and the two values are joined as `{target_service}:{target_port}`.

## 2. Gateway handler: `src/gateway_<name>.rs`

Copy `src/gateway_finance.rs` and rename the struct to `Gateway<Name>`. It must:
- implement `ApiGatewayService` (`src/gateway_t.rs`) with `new(client, service)`
- implement `salvo::Handler` by delegating to `redirect_to(self.client.clone(), self.service.clone(), req, res)` (`src/redirect_to.rs`)

Then declare it in `src/main.rs`: `mod gateway_<name>;`

(Only `auth` uses Salvo's built-in `Proxy` instead of `redirect_to`. Don't copy it unless you specifically need that behaviour.)

## 3. Factory: `src/create_gateway.rs`

- Import `gateway_<name>::Gateway<Name>`.
- Add the variant `<Name>(Gateway<Name>)` to `GatewayType`.
- Add the match arm `"<name>" => Ok(GatewayType::<Name>(Gateway<Name>::new(client, service))),`

A config key with no matching arm makes `main` panic at startup (`create_gateway(...).unwrap()`).

## 4. Router: `src/main.rs`

- Add `<Name>` to `use create_gateway::GatewayType::{...}`.
- Add the arm `<Name>(proxy) => Router::with_path(client_path).goal(proxy),` to the route `match`.

## 5. Verify

```sh
cargo build
cargo run            # from the repo root, since config is read from ./config
curl -i http://localhost:9705/<name>/<some-path>
```

The `/<name>` prefix is stripped, so the request above reaches `{target_service}:{target_port}/<some-path>`. If nothing is listening upstream, the gateway returns `502 Bad Gateway`, which still shows the route is wired correctly.
