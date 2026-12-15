# Pahtecatl diagnostic

Written 2026-12-14, after the dependency upgrade on `develop`.

Items are grouped by severity. The text below describes the code as it was on that date.

**Status on 2026-12-15:**
- Fixed: High 1, 2, 3, 5 and 6; Medium 7 and 8 (hop-by-hop headers, by the library); Medium 10; the per-request auth
  proxy; the identical gateway files; the missing request tests; `target_port` type; the fixed listen address.
- Every backend now goes through salvo's `Proxy`, so the auth rows under "Behaviour that changed anyway" apply to all
  of them. `Host` is the one the client sent, with its port, for all four.
- Open: High 4 (timeouts), Medium 9 (`X-Forwarded-*`), Medium 11 (CORS), and the rest of Low and Tooling.

"Confirmed" means the behaviour was reproduced against the running gateway with a local stub backend.
"By reading" means it follows from the code and was not reproduced.

## Upgrade notes

| Crate | Before | After |
|---|---|---|
| salvo | 0.68.5 | 1.3.0 |
| reqwest | 0.12.5 | 0.13.5 |
| config | 0.14.0 | 0.15.27 |
| serde | 1 (+ `serde_derive`) | 1.0.230 with `derive` |
| tokio | 1 | 1.54 (`rt-multi-thread` now declared) |
| tracing / tracing-subscriber | 0.1 / 0.3 | 0.1.44 / 0.3.23 |
| dotenv | 0.15.0 | removed (unused) |

salvo 2.0 is only a release candidate, so it was not adopted.

**Toolchain.** The minimum Rust version is now 1.95. Docker uses `rust:1.100-bookworm` and CircleCI `cimg/rust:1.100`.
The builder must stay on bookworm while the runtime image is `distroless/cc-debian12`: the plain `rust:1.100` tag is
Debian trixie, and its binaries need a newer glibc.

**TLS.** reqwest now uses rustls with the operating system's trust store, instead of native TLS. No configured backend
uses HTTPS, so this path is untested.

### Code changes the upgrade forced

- Routes use `{**rest_path}`, and the parameter is read as `rest_path`. The old `<**rest_path>` still compiles but
  answers **404 to every request**.
- The auth proxy sets `default_host_header_getter`, so `Host` is still sent without the port.
- CORS uses `CallNext::After`, so a backend's own CORS headers still win and preflights still reach it.

### Behaviour that changed anyway

These come from salvo itself and were observed by running the same requests against the old and new builds.

| Request | Before | Now |
|---|---|---|
| Backend answers `/auth/...` with a redirect | gateway followed it | 3xx passed to the client |
| `/auth/a%20b` | empty `200` | forwarded as `/a%20b` |
| `/auth/a%3Fb`, `/auth/a%23b` | forwarded as `/a?b`, `/a` | encoding preserved |
| `/auth/a%2Fb` | forwarded as `/a/b` | `400 Bad Request` |
| Backend sends two `Set-Cookie` on `/auth/...` | second one dropped | both kept |
| Path with no matching route | `200` with an error page | `404` |
| Encoded `..` (`%2e%2e`) in the path | resolved and forwarded | `404` |
| Invalid UTF-8 in the path (`%ff`), non-auth routes | forwarded with a replacement character | `400` |

`GET` requests on `/auth/...` now reach the backend with `Content-Length: 0`, and error pages differ slightly.

**Check before deploying:** if any client relies on the gateway following an auth redirect, or sends `%2F` in an auth
path, it will now behave differently.

## High

### 1. Query strings are dropped for finance, sales and storage (confirmed)
`src/redirect_to.rs:13-18` builds the URL from the path only. `/finance/items?page=2` reaches the backend as `/items`,
so filtering and pagination silently do nothing. The auth route keeps the query.
**Fix:** append `req.uri().query()` to the URL.

### 2. Request bodies over 64 KiB crash the request (confirmed)
`src/redirect_to.rs:27` unwraps `req.payload()`, which fails above salvo's default 64 KiB limit. A 200 KB `POST` to
finance, sales or storage panics the task and resets the connection with no HTTP response. The server keeps running.
The auth route streams its body and has no such limit.
**Fix:** return `413` on the error, and set a deliberate limit with salvo's `SecureMaxSize`, or stream the body.

### 3. Encoded characters change the meaning of the URL (confirmed)
For finance, sales and storage the path is percent-decoded and then pasted into a URL (`src/redirect_to.rs:14-18`):
`a%3Fadmin=1` becomes path `/a` with query `admin=1`, `a%2541` is decoded twice, and `%23` truncates the path. A client
can add query parameters or reach a different backend route than the gateway matched.
**Fix:** re-encode each segment before building the URL, as salvo's `Proxy` does, or build the URL from the raw request
path.

### 4. No timeouts (by reading)
`src/main.rs:44` uses `Client::new()`, which has no request or connect timeout, and the auth proxy's client is the same.
A backend that never answers holds the gateway request open indefinitely.
**Fix:** build the clients with `connect_timeout` and `timeout`.

### 5. Environment variables do not override the config (confirmed)
`src/read_config.rs:23`. With prefix `proxies` and separator `_`, `PROXIES_AUTH_TARGET_PORT` loses the `proxies` part
and splits `target_port` into `target.port`. Setting it has no effect and produces no warning.
**Fix:** `Environment::with_prefix("APP").prefix_separator("__").separator("__")`, giving
`APP__PROXIES__AUTH__TARGET_PORT`.

### 6. A native `cargo run` targets the Docker hostnames (by reading)
`APP_ENV` defaults to `development` (`src/read_config.rs:18`), and `config/development.toml` overrides
`default.toml` with `http://app-*`. Following the README (edit `default.toml`, then `cargo run`) has no effect unless
`APP_ENV` is set to something else.
**Fix:** default to no overlay and set `APP_ENV=development` in Compose, or document it.

## Medium

### 7. Redirects are followed on finance, sales and storage (confirmed)
The shared reqwest client follows backend redirects itself. The client never sees the `3xx`, cookies set on it are
lost, a `POST` can be turned into a `GET`, and the gateway will fetch whatever URL a backend names, including hosts
that are not backends.
**Fix:** `Client::builder().redirect(Policy::none())`.

### 8. Headers are copied as they are, in both directions (partly confirmed)
`src/redirect_to.rs:24` and `:47`. The backend receives the gateway's `Host` (`127.0.0.1:9705`, confirmed), and a
backend's `Connection: close` reaches the client (confirmed). Other hop-by-hop headers (`Keep-Alive`, `TE`, `Upgrade`,
anything named in `Connection`) are not stripped either. Chunked bodies worked in both directions when tested.
**Fix:** remove hop-by-hop headers and `Host`, and let reqwest and salvo set the framing headers.

### 9. No `X-Forwarded-For`, `-Proto` or `-Host` (by reading)
Backends cannot see the real client address or the public URL. Any inbound values are passed through, so a client can
spoof them.
**Fix:** overwrite them in the gateway.

### 10. Other panics (by reading)
- `src/redirect_to.rs:18`: `Url::parse`, for example with a port outside `0-65535`.
- `src/redirect_to.rs:44`: a backend that drops the connection mid-response.
- `src/redirect_to.rs:48`: `write_body`.
- `src/main.rs:42` and `:48`: bad config or an unknown proxy name stops startup with an unhelpful message.

**Fix:** map runtime errors to `502`, and report startup errors with the offending key.

### 11. CORS (partly confirmed)
- `src/main.rs:28`: any origin is allowed.
- `src/main.rs:29-35`: `PATCH` is not in the method list, so browsers will block cross-origin `PATCH`.
- `src/main.rs:36`: only `authorization` and `content-type` are allowed request headers.
- Preflights are forwarded to the backend (confirmed). If it answers `OPTIONS` with an error, for example `401`, the
  preflight fails.
- A backend's CORS headers replace the gateway's (confirmed), so the gateway's policy is not authoritative.

**Fix:** list the allowed origins, add `PATCH`, and decide whether the gateway or each backend owns CORS. If the
gateway does, `CallNext::Before` answers preflights itself; strip backend CORS headers too.

### 12. The container runs as root (by reading)
`Dockerfile:18`.
**Fix:** `gcr.io/distroless/cc-debian12:nonroot`.

## Low

### Reliability and performance
- `src/gateway_auth.rs:32` builds a new proxy and HTTP client on every request, so auth connections are not pooled.
  Latency on loopback was the same before and after the upgrade; the cost is more likely to show against a remote or
  TLS backend. **Fix:** build the `Proxy` once in `GatewayAuth::new`.
- `src/redirect_to.rs:27` and `:44` buffer whole bodies in memory. There is no streaming and no response size limit.
- `src/redirect_to.rs` cannot proxy WebSocket or other upgrades. The auth route can.
- `src/listen_shutdown.rs:34`: `stop_graceful(None)` waits without limit for open requests. Pass a timeout.

### Correctness and configuration
- `src/read_config.rs:8`: `target_port` is `i32`. Use `u16`.
- `src/main.rs:61`: the listen address `0.0.0.0:9705` is hard-coded.
- `src/main.rs:25`: no `env-filter`, so `RUST_LOG` is ignored and the `debug!` lines in `redirect_to.rs` never print.
- `src/redirect_to.rs:30-33`: the "request body" debug line prints no content, only `Body`.
- `src/gateway_auth.rs:35`: `with_current_subscriber()` does nothing useful here.
- `src/listen_shutdown.rs:21-27`: on Windows, `terminate` is a second Ctrl+C handler.

### Maintainability
- `gateway_finance.rs`, `gateway_sales.rs` and `gateway_storage.rs` are identical apart from the type name, and
  `ApiGatewayService` exists only for `new`. One generic handler would make adding a service a config-only change.

### Tooling
- Only three unit tests, none of which sends a request. The route syntax change in this upgrade broke every route while
  all tests passed. **Add** tests with salvo's `TestClient` and a stub backend: prefix stripping, query, body, errors.
- No health endpoint.
- CI does not run `cargo fmt --check`, and `clippy` runs without `-D warnings`.
- No `cargo audit` or `cargo deny`. No advisory scan was run for this report.
- `Dockerfile` has no dependency-cache layer, builds without `--locked`, and there is no `.dockerignore`, so `target/`
  is sent with the build context.

## Not verified

- **Docker image:** the local Docker daemon returned errors, so `docker build` was not run.
- **Linux and CI:** the build, tests and smoke requests ran on Windows only. CircleCI has not run these commits.
- **Real backends:** all requests went to stub servers, not to the stack's services.
- **HTTPS backends:** untested, as noted above.
