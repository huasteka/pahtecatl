use reqwest::Client;
use std::{error::Error, sync::Arc};

use crate::{
    gateway_auth::GatewayAuth, gateway_finance::GatewayFinance, gateway_sales::GatewaySales,
    gateway_storage::GatewayStorage, gateway_t::ApiGatewayService, read_config::GatewayService,
};

pub enum GatewayType {
    Auth(GatewayAuth),
    Finance(GatewayFinance),
    Sales(GatewaySales),
    Storage(GatewayStorage),
}

pub fn create_gateway(
    service_type: String,
    service: GatewayService,
    client: Arc<Client>,
) -> Result<GatewayType, Box<dyn Error>> {
    let client = Arc::clone(&client);

    match service_type.as_str() {
        "auth" => Ok(GatewayType::Auth(GatewayAuth::new(service))),
        "finance" => Ok(GatewayType::Finance(GatewayFinance::new(client, service))),
        "sales" => Ok(GatewayType::Sales(GatewaySales::new(client, service))),
        "storage" => Ok(GatewayType::Storage(GatewayStorage::new(client, service))),
        _ => Err(From::from("Could not find a proper gateway")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gateway_for(name: &str) -> Result<GatewayType, Box<dyn Error>> {
        create_gateway(
            name.to_string(),
            GatewayService::default(),
            Arc::new(Client::new()),
        )
    }

    #[test]
    fn creates_the_gateway_matching_the_proxy_name() {
        assert!(matches!(gateway_for("auth"), Ok(GatewayType::Auth(_))));
        assert!(matches!(
            gateway_for("finance"),
            Ok(GatewayType::Finance(_))
        ));
        assert!(matches!(gateway_for("sales"), Ok(GatewayType::Sales(_))));
        assert!(matches!(
            gateway_for("storage"),
            Ok(GatewayType::Storage(_))
        ));
    }

    #[test]
    fn rejects_an_unknown_proxy_name() {
        assert!(gateway_for("billing").is_err());
    }
}
