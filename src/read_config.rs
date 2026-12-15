use config::{Config, ConfigError, Environment, File, Map};
use reqwest::Url;
use serde::Deserialize;
use std::{collections::HashMap, env};

#[derive(Clone, Debug, Default, Deserialize)]
pub struct GatewayService {
    pub target_service: String,
    pub target_port: u16,
}

impl GatewayService {
    /// `{target_service}:{target_port}`, rejected unless it is a bare http(s) origin.
    pub fn upstream(&self) -> Result<String, String> {
        let upstream = format!("{}:{}", self.target_service, self.target_port);
        let url =
            Url::parse(&upstream).map_err(|err| format!("invalid URL {upstream:?}: {err}"))?;

        let is_origin = matches!(url.scheme(), "http" | "https")
            && url.has_host()
            && url.path() == "/"
            && url.query().is_none()
            && url.fragment().is_none();
        if !is_origin {
            return Err(format!(
                "{upstream:?} must be http(s)://host, with the port in target_port"
            ));
        }

        Ok(upstream)
    }
}

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    pub listen: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            listen: "0.0.0.0:9705".into(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct GatewayConfig {
    #[serde(default)]
    pub server: ServerConfig,
    pub proxies: HashMap<String, GatewayService>,
}

impl GatewayConfig {
    pub fn new() -> Result<Self, ConfigError> {
        let app_env = env::var("APP_ENV").ok();
        Self::load(app_env.as_deref(), None)
    }

    /// Layers `config/default.toml`, then `config/{app_env}.toml`, then `APP__*` variables.
    /// `variables` replaces the process environment, for tests.
    fn load(
        app_env: Option<&str>,
        variables: Option<Map<String, String>>,
    ) -> Result<Self, ConfigError> {
        let mut builder = Config::builder().add_source(File::with_name("config/default"));
        if let Some(app_env) = app_env {
            let overlay = File::with_name(&format!("config/{app_env}")).required(false);
            builder = builder.add_source(overlay);
        }

        // e.g. APP__PROXIES__AUTH__TARGET_PORT sets proxies.auth.target_port
        let environment = Environment::with_prefix("APP")
            .prefix_separator("__")
            .separator("__")
            .source(variables);

        let config: Self = builder.add_source(environment).build()?.try_deserialize()?;
        config.validate()?;

        Ok(config)
    }

    fn validate(&self) -> Result<(), ConfigError> {
        for (name, service) in &self.proxies {
            let is_segment = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if !is_segment || name == "health" {
                return Err(ConfigError::Message(format!(
                    "proxies.{name}: the name must be letters, digits, `-` or `_`, and not `health`"
                )));
            }
            service
                .upstream()
                .map_err(|err| ConfigError::Message(format!("proxies.{name}: {err}")))?;
        }

        Ok(())
    }
}

// These read the files in ./config
#[cfg(test)]
mod tests {
    use super::*;

    fn load(
        app_env: Option<&str>,
        variables: &[(&str, &str)],
    ) -> Result<GatewayConfig, ConfigError> {
        let variables = variables
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect();
        GatewayConfig::load(app_env, Some(variables))
    }

    fn assert_proxies(config: &GatewayConfig, expected: [(&str, &str, u16); 4]) {
        assert_eq!(config.proxies.len(), expected.len());
        for (name, target_service, target_port) in expected {
            let proxy = &config.proxies[name];
            assert_eq!(proxy.target_service, target_service, "{name}");
            assert_eq!(proxy.target_port, target_port, "{name}");
        }
    }

    #[test]
    fn targets_local_services_without_app_env() {
        let config = load(None, &[]).expect("the configuration should load");

        assert_eq!(config.server.listen, "0.0.0.0:9705");
        assert_proxies(
            &config,
            [
                ("auth", "http://127.0.0.1", 9701),
                ("finance", "http://127.0.0.1", 9703),
                ("sales", "http://127.0.0.1", 9704),
                ("storage", "http://127.0.0.1", 9702),
            ],
        );
    }

    #[test]
    fn loads_every_proxy_of_the_development_environment() {
        let config = load(Some("development"), &[]).expect("the configuration should load");

        assert_proxies(
            &config,
            [
                ("auth", "http://app-auth", 1337),
                ("finance", "http://app-finance", 9703),
                ("sales", "http://app-sales", 9704),
                ("storage", "http://app-storage", 3000),
            ],
        );
    }

    #[test]
    fn environment_variables_override_the_files() {
        let config = load(
            Some("development"),
            &[
                ("APP__PROXIES__AUTH__TARGET_SERVICE", "https://auth.example"),
                ("APP__PROXIES__AUTH__TARGET_PORT", "443"),
                ("APP__SERVER__LISTEN", "127.0.0.1:8000"),
            ],
        )
        .expect("the configuration should load");

        assert_eq!(config.server.listen, "127.0.0.1:8000");
        assert_eq!(
            config.proxies["auth"].target_service,
            "https://auth.example"
        );
        assert_eq!(config.proxies["auth"].target_port, 443);
    }

    #[test]
    fn rejects_a_bad_upstream_and_names_the_proxy() {
        for (key, value) in [
            ("APP__PROXIES__AUTH__TARGET_SERVICE", "app-auth"),
            ("APP__PROXIES__AUTH__TARGET_SERVICE", "http://app-auth/api"),
            ("APP__PROXIES__AUTH__TARGET_SERVICE", "ftp://app-auth"),
            ("APP__PROXIES__AUTH__TARGET_PORT", "70000"),
        ] {
            let err = load(None, &[(key, value)]).expect_err(value);
            assert!(err.to_string().contains("auth"), "{value}: {err}");
        }
    }
}
