mod listen_shutdown;
mod read_config;

use listen_shutdown::listen_shutdown;
use salvo::cors::{AllowOrigin, CallNext, Cors, CorsHandler};
use salvo::http::Method;
use salvo::logging::Logger;
use salvo::prelude::*;
use salvo::proxy::{preserve_original_host_header_getter, Proxy};
use std::{collections::HashMap, process::ExitCode};

use read_config::{GatewayConfig, GatewayService};

/// Routes `/<name>/<rest>` to `<upstream>/<rest>` for every configured proxy.
fn build_router(proxies: HashMap<String, GatewayService>) -> Result<Router, String> {
    let mut router = Router::new();
    for (name, service) in proxies {
        let upstream = service
            .upstream()
            .map_err(|err| format!("proxies.{name}: {err}"))?;
        // Backends keep seeing the `Host` the client sent; Rails rejects unknown host names
        let proxy = Proxy::use_reqwest_client(upstream)
            .host_header_getter(preserve_original_host_header_getter);
        router = router.push(Router::with_path(format!("{name}/{{**rest_path}}")).goal(proxy));
    }

    Ok(router)
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt().init();

    let cors = Cors::new()
        .allow_origin(AllowOrigin::any())
        .allow_methods(vec![
            Method::OPTIONS,
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
        ])
        .allow_headers(vec!["authorization", "content-type"]);
    // `After` writes the CORS headers before the route runs, so a backend's own CORS
    // headers still win and preflights still reach it. salvo 1.x defaults to `Before`.
    let cors = CorsHandler::new(cors, CallNext::After);

    let gateway_config = match GatewayConfig::new() {
        Ok(config) => config,
        Err(err) => {
            tracing::error!("Invalid configuration: {err}");
            return ExitCode::FAILURE;
        }
    };

    let router = match build_router(gateway_config.proxies) {
        Ok(router) => router,
        Err(err) => {
            tracing::error!("Invalid configuration: {err}");
            return ExitCode::FAILURE;
        }
    };

    let service = Service::new(router).hoop(cors).hoop(Logger::new());
    let listen = gateway_config.server.listen;
    let listener = match TcpListener::new(listen.clone()).try_bind().await {
        Ok(listener) => listener,
        Err(err) => {
            tracing::error!("Could not listen on {listen}: {err}");
            return ExitCode::FAILURE;
        }
    };

    let server = Server::new(listener);
    let server_handler = server.handle();
    tokio::spawn(listen_shutdown(server_handler));
    server.serve(service).await;
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use salvo::test::{ResponseExt, TestClient};

    #[handler]
    async fn echo(req: &mut Request) -> String {
        let length = req.payload_with_max_size(1 << 20).await.unwrap().len();
        let host = req.header::<String>("host").unwrap_or_default();
        format!("{} {} {length} {host}", req.method(), req.uri())
    }

    fn free_port() -> u16 {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    }

    fn gateway_to(port: u16) -> Service {
        let upstream = GatewayService {
            target_service: "http://127.0.0.1".into(),
            target_port: port,
        };
        Service::new(build_router(HashMap::from([("sales".into(), upstream)])).unwrap())
    }

    #[tokio::test]
    async fn forwards_the_request_without_the_proxy_prefix() {
        let port = free_port();
        let acceptor = TcpListener::new(("127.0.0.1", port)).bind().await;
        tokio::spawn(Server::new(acceptor).serve(Router::with_path("{**rest}").goal(echo)));

        let mut response = TestClient::post("http://gateway.test/sales/api/clients?page=2")
            .add_header("host", "gateway.test", true)
            .body(vec![b'x'; 200_000])
            .send(&gateway_to(port))
            .await;

        let seen = response.take_string().await.unwrap();
        assert!(seen.starts_with("POST "), "{seen}");
        assert!(
            seen.contains("/api/clients?page=2 200000 gateway.test"),
            "{seen}"
        );
        assert!(!seen.contains("/sales/"), "{seen}");
    }

    #[tokio::test]
    async fn answers_bad_gateway_when_the_service_is_down() {
        let response = TestClient::get("http://gateway.test/sales/api/clients")
            .send(&gateway_to(free_port()))
            .await;

        assert_eq!(response.status_code, Some(StatusCode::BAD_GATEWAY));
    }
}
