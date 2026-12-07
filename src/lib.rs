//! Zapier client for Laravel for Rust: send data to named Catch Hooks, and manage zaps, tasks
//! and the profile through the API.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::Value;

/// Package config, read from `ZAPIER_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZapierConfig {
    /// `ZAPIER_API_KEY`, sent as `X-API-Key` (API calls only; hooks need none).
    pub api_key: String,
    /// `ZAPIER_BASE_URL`, default `https://api.zapier.com/v1`.
    pub base_url: String,
    /// `ZAPIER_TIMEOUT` (seconds), default 10.
    pub timeout: Duration,
    /// Named Catch Hook URLs: `ZAPIER_HOOKS` (`name=url;name=url`) plus `ZAPIER_HOOK_NEW_LEAD`
    /// as `new-lead`.
    pub hooks: BTreeMap<String, String>,
}

impl Default for ZapierConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: "https://api.zapier.com/v1".into(),
            timeout: Duration::from_secs(10),
            hooks: BTreeMap::new(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum ZapierError {
    /// No API key, or a hook name that isn't configured; nothing was sent.
    Missing(String),
    /// Zapier answered with an error status: the status and the body.
    Api {
        status: u16,
        body: String,
    },
    Http(client::Error),
}

impl fmt::Display for ZapierError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(message) => f.write_str(message),
            Self::Api { status, body } => write!(f, "Zapier answered HTTP {status}: {body}"),
            Self::Http(error) => write!(f, "Zapier request failed: {error}"),
        }
    }
}

impl std::error::Error for ZapierError {}

pub type Result<T> = std::result::Result<T, ZapierError>;

/// Zapier client.
#[derive(Debug, Clone, Default)]
pub struct Zapier {
    config: ZapierConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Zapier {
    #[must_use]
    pub fn new(config: ZapierConfig) -> Self {
        Self { config }
    }

    async fn run(&self, request: PendingRequest) -> Result<Value> {
        let response = request.send().await.map_err(ZapierError::Http)?;
        let text = response.text().into_owned();
        if response.failed() {
            return Err(ZapierError::Api {
                status: response.status().as_u16(),
                body: text,
            });
        }
        Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    /// The URL of a named hook, or `hook` itself when it is a URL.
    pub fn hook_url(&self, hook: &str) -> Result<String> {
        if hook.starts_with("http://") || hook.starts_with("https://") {
            return Ok(hook.to_owned());
        }
        self.config
            .hooks
            .get(hook)
            .filter(|url| !url.is_empty())
            .cloned()
            .ok_or_else(|| ZapierError::Missing(format!("Zapier hook [{hook}] is not configured.")))
    }

    /// POSTs `data` as JSON to a Catch Hook (name or URL).
    pub async fn send(&self, hook: &str, data: &Value) -> Result<Value> {
        let url = self.hook_url(hook)?;
        let request = PendingRequest::new()
            .timeout(self.config.timeout)
            .accept_json()
            .post(url)
            .json(data);
        self.run(request).await
    }

    fn api(&self) -> Result<PendingRequest> {
        if self.config.api_key.is_empty() {
            return Err(ZapierError::Missing(
                "Zapier API key is missing. Set ZAPIER_API_KEY.".into(),
            ));
        }
        Ok(PendingRequest::new()
            .base_url(self.config.base_url.trim_end_matches('/'))
            .header("X-API-Key", &self.config.api_key)
            .timeout(self.config.timeout)
            .accept_json())
    }

    pub async fn get(&self, path: &str) -> Result<Value> {
        let request = self.api()?.get(path);
        self.run(request).await
    }

    pub async fn post(&self, path: &str) -> Result<Value> {
        let request = self.api()?.post(path);
        self.run(request).await
    }

    pub async fn zaps(&self) -> Result<Value> {
        self.get("/zaps").await
    }

    pub async fn zap(&self, id: &str) -> Result<Value> {
        self.get(&format!("/zaps/{id}")).await
    }

    pub async fn enable_zap(&self, id: &str) -> Result<Value> {
        self.post(&format!("/zaps/{id}/on")).await
    }

    pub async fn disable_zap(&self, id: &str) -> Result<Value> {
        self.post(&format!("/zaps/{id}/off")).await
    }

    pub async fn tasks(&self, zap_id: &str) -> Result<Value> {
        self.get(&format!("/zaps/{zap_id}/tasks")).await
    }

    pub async fn profile(&self) -> Result<Value> {
        self.get("/profiles/me").await
    }
}

/// `name=url;name=url` into a map; blank or malformed entries are skipped.
#[must_use]
pub fn parse_hooks(value: &str) -> BTreeMap<String, String> {
    value
        .split(';')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, url)| (name.trim().to_owned(), url.trim().to_owned()))
        .filter(|(name, url)| !name.is_empty() && !url.is_empty())
        .collect()
}

/// Reads `ZAPIER_*` and registers a shared [`Zapier`] (`Inject<Zapier>`).
pub struct ZapierServiceProvider;

impl ServiceProvider for ZapierServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = ZapierConfig::default();
        let mut hooks = BTreeMap::new();
        if let Some(url) = env
            .get::<String>("ZAPIER_HOOK_NEW_LEAD")
            .filter(|v| !v.is_empty())
        {
            hooks.insert("new-lead".to_owned(), url);
        }
        hooks.extend(parse_hooks(
            &env.get::<String>("ZAPIER_HOOKS").unwrap_or_default(),
        ));
        config.set(ZapierConfig {
            api_key: env.get("ZAPIER_API_KEY").unwrap_or_default(),
            base_url: env
                .get::<String>("ZAPIER_BASE_URL")
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.base_url),
            timeout: env
                .get::<u64>("ZAPIER_TIMEOUT")
                .map_or(defaults.timeout, Duration::from_secs),
            hooks,
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<ZapierConfig>().clone();
        app.instance(Zapier::new(config));
    }
}
