use config::{Config, ConfigError, Environment, File};
use serde_derive::Deserialize;
use std::{collections::HashMap, env};

#[derive(Clone, Debug, Default, Deserialize)]
pub struct GatewayService {
    pub target_service: String,
    pub target_port: i32,
}

#[derive(Debug, Default, Deserialize)]
pub struct GatewayConfig {
    pub proxies: HashMap<String, GatewayService>,
}

impl GatewayConfig {
    pub fn new() -> Result<Self, ConfigError> {
        let app_env = env::var("APP_ENV").unwrap_or_else(|_| "development".into());

        let cfg = Config::builder()
            .add_source(File::with_name("config/default"))
            .add_source(File::with_name(&format!("config/{}", app_env)).required(false))
            .add_source(Environment::with_prefix("proxies").separator("_"))
            .build()?;
        
        cfg.try_deserialize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Reads the files in ./config, assuming APP_ENV is unset (so `development`)
    #[test]
    fn loads_every_proxy_of_the_development_environment() {
        let config = GatewayConfig::new().expect("the configuration should load");

        let expected = [
            ("auth", "http://app-auth", 1337),
            ("finance", "http://app-finance", 9703),
            ("sales", "http://app-sales", 9704),
            ("storage", "http://app-storage", 3000),
        ];
        assert_eq!(config.proxies.len(), expected.len());
        for (name, target_service, target_port) in expected {
            let proxy = &config.proxies[name];
            assert_eq!(proxy.target_service, target_service, "{name}");
            assert_eq!(proxy.target_port, target_port, "{name}");
        }
    }
}
