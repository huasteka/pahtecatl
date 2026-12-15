mod create_gateway;
mod gateway_auth;
mod gateway_finance;
mod gateway_sales;
mod gateway_storage;
mod gateway_t;
mod listen_shutdown;
mod read_config;
mod redirect_to;

use listen_shutdown::listen_shutdown;
use reqwest::Client;
use salvo::cors::{AllowOrigin, CallNext, Cors, CorsHandler};
use salvo::http::Method;
use salvo::logging::Logger;
use salvo::prelude::*;
use std::{process::ExitCode, sync::Arc};

use create_gateway::create_gateway;
use create_gateway::GatewayType::{Auth, Finance, Sales, Storage};
use read_config::GatewayConfig;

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

    let mut router = Router::new();
    let gateway_config = match GatewayConfig::new() {
        Ok(config) => config,
        Err(err) => {
            tracing::error!("Invalid configuration: {err}");
            return ExitCode::FAILURE;
        }
    };

    let client = Arc::new(Client::new());
    for (service_type, service) in gateway_config.proxies {
        let client = client.clone();
        let client_path = format!("{}/{{**rest_path}}", service_type);
        let gateway_type = match create_gateway(service_type.clone(), service, client) {
            Ok(gateway_type) => gateway_type,
            Err(err) => {
                tracing::error!("proxies.{service_type}: {err}");
                return ExitCode::FAILURE;
            }
        };

        let route = match gateway_type {
            Auth(proxy) => Router::with_path(client_path).goal(proxy),
            Finance(proxy) => Router::with_path(client_path).goal(proxy),
            Sales(proxy) => Router::with_path(client_path).goal(proxy),
            Storage(proxy) => Router::with_path(client_path).goal(proxy),
        };

        router = router.push(route);
    }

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
