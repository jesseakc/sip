use figment::{
    providers::{Env, Format, Toml},
    Figment,
};
use serde::{Deserialize, Serialize};

// ─── Environment ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Environment {
    Local,
    Development,
    Test,
    Staging,
    Production,
}

impl std::fmt::Display for Environment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Environment::Local => write!(f, "local"),
            Environment::Development => write!(f, "development"),
            Environment::Test => write!(f, "test"),
            Environment::Staging => write!(f, "staging"),
            Environment::Production => write!(f, "production"),
        }
    }
}

impl Environment {
    pub fn is_development_like(&self) -> bool {
        matches!(
            self,
            Environment::Local | Environment::Development | Environment::Test
        )
    }

    pub fn is_production(&self) -> bool {
        matches!(self, Environment::Production)
    }

    pub fn is_strict(&self) -> bool {
        matches!(self, Environment::Staging | Environment::Production)
    }
}

// ─── LLM Provider ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LlmProviderType {
    Ollama,
    OpenAI,
    Anthropic,
    OpenRouter,
    AzureOpenAI,
    Bedrock,
    CustomHttp,
    Disabled,
}

impl std::fmt::Display for LlmProviderType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LlmProviderType::Ollama => write!(f, "ollama"),
            LlmProviderType::OpenAI => write!(f, "openai"),
            LlmProviderType::Anthropic => write!(f, "anthropic"),
            LlmProviderType::OpenRouter => write!(f, "openrouter"),
            LlmProviderType::AzureOpenAI => write!(f, "azure_openai"),
            LlmProviderType::Bedrock => write!(f, "bedrock"),
            LlmProviderType::CustomHttp => write!(f, "custom_http"),
            LlmProviderType::Disabled => write!(f, "disabled"),
        }
    }
}

// ─── Sub-configs ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_server_host")]
    pub host: String,
    #[serde(default = "default_server_port")]
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    pub url: String,
    #[serde(default = "default_db_max_connections")]
    pub max_connections: u32,
    #[serde(default = "default_db_connect_timeout_seconds")]
    pub connect_timeout_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedisConfig {
    pub url: String,
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectStorageConfig {
    pub endpoint: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
    #[serde(default)]
    pub use_ssl: bool,
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    pub jwt_secret: String,
    #[serde(default = "default_jwt_expiration_seconds")]
    pub jwt_expiration_seconds: u64,
    #[serde(default = "default_refresh_expiration_seconds")]
    pub refresh_expiration_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaConfig {
    #[serde(default = "default_ollama_url")]
    pub url: String,
    #[serde(default = "default_ollama_model")]
    pub model: String,
    #[serde(default = "default_embedding_model")]
    pub embedding_model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenAIConfig {
    pub api_key: String,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default = "default_openai_model")]
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnthropicConfig {
    pub api_key: String,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default = "default_anthropic_model")]
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenRouterConfig {
    pub api_key: String,
    #[serde(default = "default_openrouter_base_url")]
    pub base_url: String,
    #[serde(default = "default_openrouter_model")]
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AzureOpenAIConfig {
    pub api_key: String,
    pub endpoint: String,
    pub deployment: String,
    #[serde(default = "default_azure_api_version")]
    pub api_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BedrockConfig {
    #[serde(default = "default_bedrock_region")]
    pub region: String,
    pub model_id: String,
    /// Uses standard AWS credential chain (env vars, ~/.aws/credentials, IAM role)
    #[serde(default)]
    pub use_credential_chain: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomHttpConfig {
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
    #[serde(default)]
    pub auth_header_name: Option<String>,
    #[serde(default)]
    pub auth_header_prefix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiConfig {
    #[serde(default = "default_ai_enabled")]
    pub enabled: bool,
    #[serde(default = "default_llm_provider")]
    pub provider: LlmProviderType,
    #[serde(default = "default_timeout_seconds")]
    pub timeout_seconds: u64,
    #[serde(default = "default_max_retries")]
    pub max_retries: u32,
    #[serde(default = "default_streaming_enabled")]
    pub streaming_enabled: bool,
    #[serde(default)]
    pub request_logging_enabled: bool,
    #[serde(default = "default_temperature")]
    pub default_temperature: f32,
    #[serde(default = "default_max_tokens")]
    pub default_max_tokens: u32,
    #[serde(default)]
    pub ollama: OllamaConfig,
    #[serde(default)]
    pub openai: Option<OpenAIConfig>,
    #[serde(default)]
    pub anthropic: Option<AnthropicConfig>,
    #[serde(default)]
    pub openrouter: Option<OpenRouterConfig>,
    #[serde(default)]
    pub azure_openai: Option<AzureOpenAIConfig>,
    #[serde(default)]
    pub bedrock: Option<BedrockConfig>,
    #[serde(default)]
    pub custom_http: Option<CustomHttpConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureConfig {
    #[serde(default = "default_true")]
    pub ai_chat_enabled: bool,
    #[serde(default = "default_true")]
    pub rag_enabled: bool,
    #[serde(default = "default_true")]
    pub graph_enabled: bool,
    #[serde(default)]
    pub plugin_system_enabled: bool,
    #[serde(default = "default_true")]
    pub document_ingestion_enabled: bool,
    #[serde(default = "default_true")]
    pub semantic_search_enabled: bool,
    #[serde(default = "default_true")]
    pub dispatch_enabled: bool,
    #[serde(default = "default_true")]
    pub parts_inventory_enabled: bool,
    #[serde(default)]
    pub disposables_tracking_enabled: bool,
    #[serde(default)]
    pub billing_enabled: bool,
    #[serde(default = "default_true")]
    pub api_docs_enabled: bool,
    #[serde(default)]
    pub marketplace_enabled: bool,
    #[serde(default)]
    pub experimental_enabled: bool,
    /// Marks this deployment as an explicit development/demo environment.
    ///
    /// Off by default, and off in production. Test-only affordances — the Test
    /// Bench's role switcher, fixture loading — are advertised to clients only
    /// when this is true, so a shipped build cannot present them. It is a
    /// capability announcement, not an authorization mechanism: every write
    /// still goes through RBAC at the API layer.
    #[serde(default)]
    pub demo_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityConfig {
    #[serde(default = "default_cors_allowed_origins")]
    pub cors_allowed_origins: Vec<String>,
    #[serde(default)]
    pub require_https: bool,
    #[serde(default = "default_rate_limit_rpm")]
    pub rate_limit_rpm: u32,
    /// One-time secret for `POST /api/v1/auth/bootstrap`, which creates the first
    /// administrator on an empty database. Unset means the endpoint is closed —
    /// there is no fallback that silently allows an unauthenticated first admin.
    #[serde(default)]
    pub bootstrap_token: Option<String>,
}

// ─── Deployment providers ───────────────────────────────────────────────────
//
// Each capability below (AI, embeddings, search, document storage) can be
// satisfied locally, delegated to a hosted provider, or switched off. The three
// modes are equal citizens: local-only, cloud-only and hybrid deployments are
// configuration differences, not code differences. See
// `docs/deployment/providers.md`.

/// How a deployment satisfies a single capability.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProviderMode {
    /// Run the capability inside this deployment.
    #[default]
    Local,
    /// Delegate the capability to an externally hosted provider.
    Remote,
    /// Switch the capability off. Only legal when the capability is not required.
    Disabled,
}

impl std::fmt::Display for ProviderMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProviderMode::Local => write!(f, "local"),
            ProviderMode::Remote => write!(f, "remote"),
            ProviderMode::Disabled => write!(f, "disabled"),
        }
    }
}

// ─── Secret references ──────────────────────────────────────────────────────
//
// A `secret_ref` names *where* a credential lives; it never contains the
// credential. Two schemes are supported today:
//
//   env:NAME                 read NAME from the process environment
//   file:/path/to/secret     read the file at that path (mounted secret)
//
// Two properties are load-bearing and are covered by tests:
//
//   1. A value that is not one of those shapes is rejected while the config is
//      loaded, so a credential pasted into `secret_ref` by mistake fails the
//      start-up instead of being silently trusted (and logged) as a reference.
//   2. Neither the type's `Debug`/`Display`/serialization nor any error message
//      repeats a rejected value, because a rejected value is, by definition,
//      the secret itself.

/// Which scheme a [`SecretReference`] uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretReferenceScheme {
    /// `env:NAME` — the credential is the value of the environment variable.
    Environment,
    /// `file:/path` — the credential is the contents of a mounted file.
    File,
}

impl SecretReferenceScheme {
    /// The prefix that introduces this scheme in configuration.
    pub fn prefix(&self) -> &'static str {
        match self {
            SecretReferenceScheme::Environment => "env:",
            SecretReferenceScheme::File => "file:",
        }
    }
}

impl std::fmt::Display for SecretReferenceScheme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SecretReferenceScheme::Environment => write!(f, "env"),
            SecretReferenceScheme::File => write!(f, "file"),
        }
    }
}

/// A malformed secret reference.
///
/// The error intentionally carries **no** copy of the offending value: a value
/// that failed to parse as a reference is almost always the credential itself
/// (somebody pasted the token instead of a pointer to it), so echoing it would
/// print the secret into the start-up error log — exactly what
/// `secret_ref` exists to prevent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecretReferenceError;

impl SecretReferenceError {
    /// Message used for both `Display` and serde errors.
    pub const MESSAGE: &'static str = "invalid secret reference: expected `env:NAME` \
         (an environment variable name) or `file:/path/to/secret` (a mounted file); \
         the reference names where the credential lives, it is never the credential";
}

impl std::fmt::Display for SecretReferenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(Self::MESSAGE)
    }
}

impl std::error::Error for SecretReferenceError {}

/// A validated reference to a credential — never the credential.
///
/// Construct one with [`SecretReference::parse`] (or `"env:NAME".parse()`).
/// The reference is *visible* everywhere it is printed (logs, diagnostics,
/// `Debug`, serialization) because knowing which env var or file a deployment
/// expects is the diagnostic value; the credential it points at is not part of
/// this type at all.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SecretReference {
    /// `env:NAME`
    Environment { name: String },
    /// `file:/path/to/secret`
    File { path: String },
}

impl SecretReference {
    /// Parse and validate a reference read from `Sip.toml` or the environment.
    ///
    /// Accepted shapes, and nothing else:
    ///
    /// * `env:NAME` where `NAME` is a POSIX-ish environment variable name
    ///   (`[A-Za-z_][A-Za-z0-9_]*`);
    /// * `file:PATH` where `PATH` is non-empty and contains no control
    ///   characters. Relative paths are accepted (they are resolved against the
    ///   process working directory) but absolute paths are what container
    ///   deployments should use.
    ///
    /// Anything else — including a bare token with no scheme — is rejected with
    /// [`SecretReferenceError`], which never repeats the value.
    pub fn parse(value: &str) -> Result<Self, SecretReferenceError> {
        if let Some(name) = value.strip_prefix("env:") {
            if !is_valid_env_var_name(name) {
                return Err(SecretReferenceError);
            }
            return Ok(SecretReference::Environment {
                name: name.to_string(),
            });
        }
        if let Some(path) = value.strip_prefix("file:") {
            if path.is_empty() || path.chars().any(char::is_control) {
                return Err(SecretReferenceError);
            }
            return Ok(SecretReference::File {
                path: path.to_string(),
            });
        }
        Err(SecretReferenceError)
    }

    /// The scheme this reference uses.
    pub fn scheme(&self) -> SecretReferenceScheme {
        match self {
            SecretReference::Environment { .. } => SecretReferenceScheme::Environment,
            SecretReference::File { .. } => SecretReferenceScheme::File,
        }
    }

    /// The locator that is safe to print: the env var name or the file path.
    /// This is *where* the credential is, not the credential.
    pub fn locator(&self) -> &str {
        match self {
            SecretReference::Environment { name } => name,
            SecretReference::File { path } => path,
        }
    }

    /// The canonical spelling, e.g. `env:SIP_SEARCH_PROVIDER_TOKEN`. Round-trips
    /// through [`SecretReference::parse`].
    pub fn to_reference_string(&self) -> String {
        format!("{}{}", self.scheme().prefix(), self.locator())
    }

    /// JSON view safe for logs and `/api/v1/admin/config/status`: the scheme and the
    /// reference are visible, and no secret material exists to leak.
    pub fn redacted_json(&self) -> serde_json::Value {
        serde_json::json!({
            "scheme": self.scheme().to_string(),
            "reference": self.to_reference_string(),
        })
    }

    /// Read the credential this reference names.
    ///
    /// `env:` reads the environment variable; `file:` reads the mounted file
    /// and strips trailing line endings (`\r`/`\n`) added by editors and
    /// secret stores. An unset/empty environment variable, an unreadable file,
    /// or an empty secret is an error. The error names the reference (which is
    /// safe to print) and a reason, **never** a secret value.
    pub fn resolve(&self) -> Result<SecretValue, SecretResolutionError> {
        match self {
            SecretReference::Environment { name } => match std::env::var(name) {
                Ok(value) if !value.is_empty() => Ok(SecretValue::new(value)),
                Ok(_) => Err(SecretResolutionError::new(
                    self,
                    "environment variable is empty",
                )),
                Err(std::env::VarError::NotPresent) => Err(SecretResolutionError::new(
                    self,
                    "environment variable is not set",
                )),
                Err(std::env::VarError::NotUnicode(_)) => Err(SecretResolutionError::new(
                    self,
                    "environment variable is not valid Unicode",
                )),
            },
            SecretReference::File { path } => match std::fs::read_to_string(path) {
                Ok(raw) => {
                    let value = raw.trim_end_matches(['\r', '\n']);
                    if value.is_empty() {
                        Err(SecretResolutionError::new(self, "secret file is empty"))
                    } else {
                        Ok(SecretValue::new(value))
                    }
                }
                Err(error) => {
                    let reason = match error.kind() {
                        std::io::ErrorKind::NotFound => "secret file not found",
                        std::io::ErrorKind::PermissionDenied => {
                            "secret file is not readable (permission denied)"
                        }
                        _ => "secret file could not be read",
                    };
                    Err(SecretResolutionError::new(self, reason))
                }
            },
        }
    }
}

/// Why a [`SecretReference`] could not be resolved into a [`SecretValue`].
///
/// Carries only the reference (a pointer that is already visible in config and
/// diagnostics) and a static reason; no credential value is ever stored or
/// formatted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretResolutionError {
    reference: String,
    reason: &'static str,
}

impl SecretResolutionError {
    fn new(reference: &SecretReference, reason: &'static str) -> Self {
        Self {
            reference: reference.to_reference_string(),
            reason,
        }
    }

    /// The reference that failed (`env:NAME` / `file:/path`).
    pub fn reference(&self) -> &str {
        &self.reference
    }

    /// A short static reason; never includes secret material.
    pub fn reason(&self) -> &str {
        self.reason
    }
}

impl std::fmt::Display for SecretResolutionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "could not resolve secret reference `{}`: {}",
            self.reference, self.reason
        )
    }
}

impl std::error::Error for SecretResolutionError {}

fn is_valid_env_var_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl std::fmt::Display for SecretReference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_reference_string())
    }
}

impl std::str::FromStr for SecretReference {
    type Err = SecretReferenceError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl Serialize for SecretReference {
    /// Serializes the reference (never a value), so a round-trip through
    /// JSON/TOML keeps the same pointer the operator wrote.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_reference_string())
    }
}

impl<'de> Deserialize<'de> for SecretReference {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        // The error is built from a constant: the rejected value (which is very
        // likely the credential) must never reach the message.
        Self::parse(&raw).map_err(serde::de::Error::custom)
    }
}

/// A resolved credential value.
///
/// Produced by [`SecretReference::resolve`] and held by
/// [`ProviderSecretResolution`]. `Debug`, `Display` and serialization all
/// render `[REDACTED]`; the only way to reach the value is the explicitly named
/// [`SecretValue::expose`], which callers use to build the outbound request
/// header and nothing else.
#[derive(Clone)]
pub struct SecretValue(String);

impl SecretValue {
    /// Wrap a resolved credential.
    pub fn new(value: impl Into<String>) -> Self {
        SecretValue(value.into())
    }

    /// The credential itself. Named so that every use is visible in review.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Whether the referenced credential was empty (an empty mounted file, an
    /// empty environment variable).
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Debug for SecretValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretValue([REDACTED])")
    }
}

impl std::fmt::Display for SecretValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl Serialize for SecretValue {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str("[REDACTED]")
    }
}

/// Provider selection for one capability.
///
/// `deny_unknown_fields` is deliberate: a mistyped key (`modee = "remote"`)
/// would otherwise be ignored and leave the capability at the `local` default,
/// which is exactly the silent downgrade this configuration is meant to
/// prevent. Unknown keys and unknown modes are load errors instead.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityProviderConfig {
    #[serde(default)]
    pub mode: ProviderMode,
    /// Base URL of the remote provider. Required when `mode = "remote"`.
    #[serde(default)]
    pub remote_url: Option<String>,
    /// Reference to the credential (for example `env:NAME` or `file:/path`),
    /// never the credential itself. The reference is parsed and validated while
    /// the configuration loads (see [`SecretReference`]); resolving it to a
    /// value is a later slice, and a resolved value is never stored here.
    #[serde(default)]
    pub secret_ref: Option<SecretReference>,
    /// When true, the deployment refuses to start if this capability cannot be
    /// satisfied. Required capabilities may be `local` or `remote`, never
    /// `disabled`.
    #[serde(default)]
    pub required: bool,
}

/// Per-capability provider selection. Missing sections fall back to `local`,
/// which keeps existing single-node installs working unchanged. Unknown
/// capability names are rejected rather than ignored (see
/// [`CapabilityProviderConfig`]).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProvidersConfig {
    #[serde(default)]
    pub ai: CapabilityProviderConfig,
    #[serde(default)]
    pub embeddings: CapabilityProviderConfig,
    #[serde(default)]
    pub search: CapabilityProviderConfig,
    #[serde(default)]
    pub documents: CapabilityProviderConfig,
}

impl ProvidersConfig {
    /// Capability names, in the order they are reported in diagnostics.
    pub const CAPABILITIES: [&'static str; 4] = ["ai", "embeddings", "search", "documents"];

    /// Environment prefix for provider overrides.
    ///
    /// The loader merges `Env::prefixed("SIP_").split("__")` *after* the TOML
    /// file, so an environment variable wins over the same key in `Sip.toml`.
    /// The resulting mapping is
    /// `SIP_PROVIDERS__<CAPABILITY>__<KEY>` → `providers.<capability>.<key>`,
    /// for example `SIP_PROVIDERS__SEARCH__MODE=remote` or
    /// `SIP_PROVIDERS__SEARCH__REMOTE_URL=https://search.example.com`.
    ///
    /// Documented in `docs/deployment/providers.md`.
    pub const ENV_PREFIX: &'static str = "SIP_PROVIDERS";

    /// Keys accepted inside a provider section. Mirrors
    /// [`CapabilityProviderConfig`], which rejects anything else.
    pub const KEYS: [&'static str; 4] = ["mode", "remote_url", "secret_ref", "required"];

    /// Name of the environment variable that overrides `key` for `capability`,
    /// e.g. `ProvidersConfig::env_var_name("search", "mode")` →
    /// `SIP_PROVIDERS__SEARCH__MODE`.
    ///
    /// Returns `None` for a capability or key this configuration does not
    /// define — such an override is an unknown field and is rejected at load
    /// time rather than silently ignored.
    pub fn env_var_name(capability: &str, key: &str) -> Option<String> {
        if !Self::CAPABILITIES.contains(&capability) || !Self::KEYS.contains(&key) {
            return None;
        }
        Some(format!(
            "{}__{}__{}",
            Self::ENV_PREFIX,
            capability.to_uppercase(),
            key.to_uppercase()
        ))
    }

    /// All capabilities paired with their configuration.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &CapabilityProviderConfig)> {
        [
            ("ai", &self.ai),
            ("embeddings", &self.embeddings),
            ("search", &self.search),
            ("documents", &self.documents),
        ]
        .into_iter()
    }

    /// Redacted per-capability view for logs and `/api/v1/admin/config/status`.
    ///
    /// Everything an operator needs to debug routing is visible — mode, remote
    /// endpoint, `required`, and the *reference* the credential is read from —
    /// and nothing else. A provider config never holds a credential, so the
    /// only thing redaction has to guarantee here is that a credential is
    /// never introduced: `secret_ref` is rendered through
    /// [`SecretReference::redacted_json`] rather than as raw text.
    pub fn redacted_json(&self) -> serde_json::Value {
        let capabilities: serde_json::Map<String, serde_json::Value> = self
            .iter()
            .map(|(capability, provider)| (capability.to_string(), provider.redacted_json()))
            .collect();
        serde_json::Value::Object(capabilities)
    }
}

impl CapabilityProviderConfig {
    /// Redacted view of a single capability — see
    /// [`ProvidersConfig::redacted_json`].
    pub fn redacted_json(&self) -> serde_json::Value {
        serde_json::json!({
            "mode": self.mode.to_string(),
            // The endpoint goes through the same redaction as
            // [`provider_diagnostics`]: everything after the authority can be a
            // credential (userinfo, a path-carried token, a `?token=` query), so
            // only scheme and host survive.
            "remote_url": self.remote_url.as_deref().map(redacted_remote_url),
            "secret_ref": self.secret_ref.as_ref().map(SecretReference::redacted_json),
            "required": self.required,
        })
    }
}

// ─── Effective provider diagnostics ─────────────────────────────────────────
//
// An operator asking "what did this process actually resolve to, and what do I
// have to restart to change it?" gets one answer from here. The report is
// redacted *by construction*: it renders modes, sources, the `secret_ref`
// references and validation messages, and it never has a credential to leak —
// resolution (reading `env:`/`file:` references) is a later slice and a
// resolved value lives in [`SecretValue`], which cannot be printed.
//
// Two things are deliberately conservative:
//
//   * `remote_url` is redacted with [`redacted_remote_url`], because URLs can
//     carry credentials in their userinfo (`https://<userinfo>@host`) or in a
//     query string (`?<query>`).
//   * a value's *source* is either `environment` (a `SIP_PROVIDERS__*` override
//     is present — the loader guarantees it wins) or `file-or-default`, which
//     does not claim to distinguish an explicit `mode = "local"` in `Sip.toml`
//     from an omitted table, because after merging those are the same value.

/// Where an effective provider setting came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderSettingSource {
    /// `Sip.toml`, or the built-in default when the key (or the whole
    /// `[providers.*]` table) is omitted. Merging erases the difference, so the
    /// report does not pretend to tell them apart.
    FileOrDefault,
    /// A `SIP_PROVIDERS__<CAPABILITY>__<KEY>` environment variable. The
    /// environment is merged after the file, so it always wins.
    Environment,
}

impl std::fmt::Display for ProviderSettingSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProviderSettingSource::FileOrDefault => write!(f, "file-or-default"),
            ProviderSettingSource::Environment => write!(f, "environment"),
        }
    }
}

/// Why a restart is required for a reported configuration change.
///
/// The three named reasons are the restart-relevant validation outcomes in this
/// slice. [`RestartReason::Other`] covers provider settings (endpoint,
/// credential reference, `required`) that are also read only at start-up but do
/// not change the provider *mode*.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RestartReason {
    /// A capability's selected mode (`local` / `remote` / `disabled`) changed.
    ProviderModeChanged,
    /// The API listener address (`server.host` / `server.port`) changed.
    ListenerChanged,
    /// TLS transport configuration (`security.require_https`) changed.
    TlsConfigChanged,
    /// Another start-up-only provider setting changed.
    Other,
}

impl RestartReason {
    /// Whether a change of this kind requires a restart.
    ///
    /// Every reason listed here is read exactly once at start-up, so a change
    /// always requires a restart. `changed == false` is the "unchanged" case
    /// exercised by the unit tests: it produces `required: false`.
    pub fn required(self, changed: bool) -> bool {
        changed
    }

    /// Operator-facing detail message for a changed or unchanged outcome.
    ///
    /// These messages are deliberately explicit about *why* a restart is (or is
    /// not) needed, because the log summary and diagnostics report are the
    /// operator's answer to "what do I have to do for this change to take
    /// effect?". They never include values, so they are safe to print.
    pub fn detail(self, changed: bool) -> String {
        match (self, changed) {
            (Self::ProviderModeChanged, true) => {
                "provider mode changed; the selected mode is read at start-up, so a restart is required".to_string()
            }
            (Self::ProviderModeChanged, false) => {
                "provider mode unchanged; no restart required".to_string()
            }
            (Self::ListenerChanged, true) => {
                "the API listener address changed; restart to bind the new address".to_string()
            }
            (Self::ListenerChanged, false) => {
                "the API listener address is unchanged; no restart required".to_string()
            }
            (Self::TlsConfigChanged, true) => {
                "TLS configuration changed; restart to apply the new transport security settings".to_string()
            }
            (Self::TlsConfigChanged, false) => {
                "TLS configuration is unchanged; no restart required".to_string()
            }
            (Self::Other, true) => {
                "a start-up-only provider setting changed; restart to apply it".to_string()
            }
            (Self::Other, false) => "provider settings are unchanged; no restart required".to_string(),
        }
    }
}

impl std::fmt::Display for RestartReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RestartReason::ProviderModeChanged => write!(f, "provider_mode_changed"),
            RestartReason::ListenerChanged => write!(f, "listener_changed"),
            RestartReason::TlsConfigChanged => write!(f, "tls_config_changed"),
            RestartReason::Other => write!(f, "other"),
        }
    }
}

/// One effective setting that only takes effect after a restart.
#[derive(Debug, Clone, Serialize)]
pub struct RestartRequirement {
    /// Dotted config key, e.g. `providers.search.mode`.
    pub key: String,
    /// Where the effective value came from.
    pub source: ProviderSettingSource,
    /// Effective value, redacted: `remote`, `https://search.example.com`,
    /// `env:SIP_SEARCH_PROVIDER_TOKEN`, `true`. Never a credential.
    pub value: String,
    /// Restart reason mapped from the validation outcome.
    pub reason: RestartReason,
    /// Whether a restart is required (`false` only for the unchanged mapping).
    pub required: bool,
    /// Human-readable, redacted explanation of the restart requirement.
    pub detail: String,
}

impl RestartRequirement {
    /// Build a restart requirement from a validation outcome.
    pub fn mapped(
        key: impl Into<String>,
        source: ProviderSettingSource,
        value: impl Into<String>,
        reason: RestartReason,
        changed: bool,
    ) -> Self {
        Self {
            key: key.into(),
            source,
            value: value.into(),
            reason,
            required: reason.required(changed),
            detail: reason.detail(changed),
        }
    }
}

/// Validation outcome for the provider section, suitable for display.
#[derive(Debug, Clone, Serialize)]
pub struct ProviderDiagnosticsValidation {
    /// True when [`validate_providers`] reported no errors.
    pub is_valid: bool,
    /// Errors, already redacted (validation never echoes a secret value).
    pub errors: Vec<String>,
    /// Warnings, already redacted.
    pub warnings: Vec<String>,
}

/// Effective, redacted diagnostics for a single capability.
#[derive(Debug, Clone, Serialize)]
pub struct ProviderCapabilityDiagnostics {
    /// Capability name, e.g. `search`.
    pub capability: &'static str,
    /// Selected mode: `local`, `remote` or `disabled`.
    pub mode: String,
    /// Whether the deployment refuses to start when this capability cannot be
    /// served.
    pub required: bool,
    /// Configured endpoint, redacted to scheme and host (see
    /// [`redacted_remote_url`]): userinfo, path, query and fragment are removed
    /// because any of them can carry a credential.
    pub remote_url: Option<String>,
    /// The `secret_ref` *reference* (`env:NAME` / `file:/path`), never a value.
    pub secret_ref: Option<String>,
    /// Source of each key: `mode`, `remote_url`, `secret_ref`, `required`.
    pub sources: std::collections::BTreeMap<&'static str, ProviderSettingSource>,
    /// Validation errors that name this capability.
    pub errors: Vec<String>,
    /// Validation warnings that name this capability.
    pub warnings: Vec<String>,
}

/// Effective, redacted provider configuration report.
///
/// Built by [`provider_diagnostics`]; served at `/api/v1/admin/config/status` (inside
/// [`ConfigStatus`]) and logged once at start-up. Safe to print.
#[derive(Debug, Clone, Serialize)]
pub struct ProviderDiagnostics {
    /// Per-capability view, in [`ProvidersConfig::CAPABILITIES`] order.
    pub capabilities: Vec<ProviderCapabilityDiagnostics>,
    /// Validation status of the provider section as a whole.
    pub validation: ProviderDiagnosticsValidation,
    /// Always `false`: provider configuration is read once, at start-up.
    pub hot_reload_supported: bool,
    /// Settings whose change requires a restart, with their effective source.
    pub restart_requirements: Vec<RestartRequirement>,
}

impl ProviderDiagnostics {
    /// JSON view for `/api/v1/admin/config/status` and structured logs.
    pub fn to_json(&self) -> serde_json::Value {
        // `ProviderDiagnostics` is a plain data structure of strings, bools and
        // string maps; serialization cannot fail, and a `null` fallback keeps
        // the "never panic while logging" rule even if it somehow did.
        serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
    }

    /// Single-line, redacted summary used for the start-up log entry.
    pub fn log_line(&self) -> String {
        let modes: Vec<String> = self
            .capabilities
            .iter()
            .map(|c| {
                let mut rendered = format!("{}={}", c.capability, c.mode);
                if let Some(url) = &c.remote_url {
                    rendered.push_str(&format!("({})", url));
                }
                if c.required {
                    rendered.push_str("[required]");
                }
                if let Some(reference) = &c.secret_ref {
                    // The *reference* is safe (and useful) to print; the value
                    // it points at is resolved later and never stored here.
                    rendered.push_str(&format!(" secret_ref={}", reference));
                }
                rendered
            })
            .collect();
        let keys: Vec<String> = self
            .restart_requirements
            .iter()
            .map(|r| r.key.clone())
            .collect();
        // A single start-up line: modes, validation, hot-reload and the restart surface. The
        // reasons and guidance stay in the structured diagnostics; appending them here made the
        // line long enough to be unreadable in a log and broke the contract this slice asserts.
        format!(
            "provider configuration (effective, redacted): {}; validation={}; hot_reload={}; \
             restart required to change: {}",
            modes.join(", "),
            if self.validation.is_valid {
                "ok"
            } else {
                "failed"
            },
            self.hot_reload_supported,
            if keys.is_empty() {
                "nothing configured".to_string()
            } else {
                keys.join(", ")
            },
        )
    }

    /// Multi-line human-readable report, for `sip config` style output.
    pub fn render(&self) -> String {
        let mut out = String::from("Effective provider configuration (redacted)\n");
        for capability in &self.capabilities {
            out.push_str(&format!(
                "\n  {}\n    mode: {}\n    required: {}\n",
                capability.capability, capability.mode, capability.required
            ));
            if let Some(url) = &capability.remote_url {
                out.push_str(&format!("    remote_url: {}\n", url));
            }
            if let Some(reference) = &capability.secret_ref {
                out.push_str(&format!("    secret_ref: {} (reference only)\n", reference));
            }
            let sources: Vec<String> = capability
                .sources
                .iter()
                .map(|(key, source)| format!("{}={}", key, source))
                .collect();
            out.push_str(&format!("    sources: {}\n", sources.join(" ")));
            for warning in &capability.warnings {
                out.push_str(&format!("    warning: {}\n", warning));
            }
            for error in &capability.errors {
                out.push_str(&format!("    error: {}\n", error));
            }
        }
        out.push_str(&format!(
            "\nvalidation: {}\nhot reload supported: {}\n\nRestart requirements \
             (provider configuration is read once at start-up):\n",
            if self.validation.is_valid {
                "ok"
            } else {
                "failed"
            },
            self.hot_reload_supported
        ));
        if self.restart_requirements.is_empty() {
            out.push_str("  nothing configured — defaults are in use\n");
        }
        for requirement in &self.restart_requirements {
            out.push_str(&format!(
                "  {} = {} (source: {}) — {} (restart required: {})\n",
                requirement.key,
                requirement.value,
                requirement.source,
                requirement.detail,
                requirement.required
            ));
        }
        out
    }
}

/// Redact the parts of a provider endpoint that can carry a credential.
///
/// Only the scheme and the authority (`host:port`) survive. Everything else is
/// replaced or dropped, because every remaining component can be a credential:
///
///   * userinfo (`https://<userinfo>@host`) — replaced with `[REDACTED]@host`;
///   * the path (`https://host/<path>`) — **replaced**, because a path segment
///     is a common carrier for a signed token, an embedded API key
///     (`https://host/<key>/v1`) or a webhook identifier. There is no reliable
///     way to tell a benign `/v1` from a token, so nothing after the authority
///     is kept;
///   * the query string and fragment (`?<query>`, `#<fragment>`) — dropped with
///     the path, since they routinely carry `?token=`/`?sig=` values.
///
/// What is left is exactly what an operator needs to answer "which host did this
/// capability point at?", and nothing that could be a secret. This is a
/// fail-closed default: over-redacting an endpoint costs a little debuggability,
/// leaking one costs a credential.
pub fn redacted_remote_url(url: &str) -> String {
    let (scheme, rest) = match url.find("://") {
        Some(index) => url.split_at(index + 3),
        None => ("", url),
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(authority_end);
    let authority = match authority.rfind('@') {
        Some(at) => format!("[REDACTED]@{}", &authority[at + 1..]),
        None => authority.to_string(),
    };
    // Anything past the authority — path, query, fragment — is summarised as a
    // single marker rather than echoed.
    let tail = if tail.is_empty() { "" } else { "[REDACTED]" };
    format!("{}{}{}", scheme, authority, tail)
}

/// Effective, redacted diagnostics for the current process environment.
///
/// Uses the real environment to detect `SIP_PROVIDERS__*` overrides. Tests that
/// want to prove source attribution without touching process-global state use
/// [`provider_diagnostics_with_source`].
pub fn provider_diagnostics(config: &AppConfig) -> ProviderDiagnostics {
    provider_diagnostics_with_source(config, |name| std::env::var_os(name).is_some())
}

/// Effective, redacted diagnostics, with the environment probed through
/// `is_env_set` instead of the real process environment.
///
/// `is_env_set` receives a full variable name such as
/// `SIP_PROVIDERS__SEARCH__MODE` and answers whether it is set. Everything else
/// is derived from the already-merged configuration.
pub fn provider_diagnostics_with_source(
    config: &AppConfig,
    is_env_set: impl Fn(&str) -> bool,
) -> ProviderDiagnostics {
    let validation = validate_providers(config);
    let mut capabilities = Vec::new();
    let mut restart_requirements = Vec::new();

    for (capability, provider) in config.providers.iter() {
        let mut sources = std::collections::BTreeMap::new();
        // (key, is explicitly configured?, effective redacted value)
        let settings: [(&'static str, bool, String); 4] = [
            (
                "mode",
                provider.mode != ProviderMode::Local,
                provider.mode.to_string(),
            ),
            (
                "remote_url",
                provider.remote_url.is_some(),
                provider
                    .remote_url
                    .as_deref()
                    .map(redacted_remote_url)
                    .unwrap_or_else(|| "none".to_string()),
            ),
            (
                "secret_ref",
                provider.secret_ref.is_some(),
                provider
                    .secret_ref
                    .as_ref()
                    .map(SecretReference::to_reference_string)
                    .unwrap_or_else(|| "none".to_string()),
            ),
            ("required", provider.required, provider.required.to_string()),
        ];

        for (key, explicitly_configured, value) in settings {
            let from_environment = ProvidersConfig::env_var_name(capability, key)
                .map(|name| is_env_set(&name))
                .unwrap_or(false);
            let source = if from_environment {
                ProviderSettingSource::Environment
            } else {
                ProviderSettingSource::FileOrDefault
            };
            sources.insert(key, source);
            if from_environment || explicitly_configured {
                let reason = if key == "mode" {
                    RestartReason::ProviderModeChanged
                } else {
                    RestartReason::Other
                };
                restart_requirements.push(RestartRequirement::mapped(
                    format!("providers.{}.{}", capability, key),
                    source,
                    value,
                    reason,
                    true,
                ));
            }
        }

        let prefix = format!("providers.{}", capability);
        capabilities.push(ProviderCapabilityDiagnostics {
            capability,
            mode: provider.mode.to_string(),
            required: provider.required,
            remote_url: provider.remote_url.as_deref().map(redacted_remote_url),
            secret_ref: provider
                .secret_ref
                .as_ref()
                .map(SecretReference::to_reference_string),
            sources,
            errors: validation
                .errors
                .iter()
                .filter(|message| message.starts_with(&prefix))
                .cloned()
                .collect(),
            warnings: validation
                .warnings
                .iter()
                .filter(|message| message.starts_with(&prefix))
                .cloned()
                .collect(),
        });
    }

    // Listener and TLS settings are also read exactly once at start-up. They
    // are not provider keys, but they belong in the restart surface: a change
    // to either one cannot be applied by editing a provider table alone.
    let listener_source = |env_name: &str| {
        if is_env_set(env_name) {
            ProviderSettingSource::Environment
        } else {
            ProviderSettingSource::FileOrDefault
        }
    };
    let host_source = listener_source("SIP_SERVER__HOST");
    if config.server.host != default_server_host()
        || host_source == ProviderSettingSource::Environment
    {
        restart_requirements.push(RestartRequirement::mapped(
            "server.host",
            host_source,
            config.server.host.clone(),
            RestartReason::ListenerChanged,
            true,
        ));
    }
    let port_source = listener_source("SIP_SERVER__PORT");
    if config.server.port != default_server_port()
        || port_source == ProviderSettingSource::Environment
    {
        restart_requirements.push(RestartRequirement::mapped(
            "server.port",
            port_source,
            config.server.port.to_string(),
            RestartReason::ListenerChanged,
            true,
        ));
    }
    let https_source = listener_source("SIP_SECURITY__REQUIRE_HTTPS");
    if config.security.require_https || https_source == ProviderSettingSource::Environment {
        restart_requirements.push(RestartRequirement::mapped(
            "security.require_https",
            https_source,
            config.security.require_https.to_string(),
            RestartReason::TlsConfigChanged,
            true,
        ));
    }

    ProviderDiagnostics {
        capabilities,
        validation: ProviderDiagnosticsValidation {
            is_valid: validation.is_valid(),
            errors: validation.errors,
            warnings: validation.warnings,
        },
        // Provider configuration is read exactly once, in `load_config`, and
        // the provider clients are built from that snapshot. There is no watcher
        // and no reload path, so every change needs a restart. See
        // `docs/deployment/providers.md`.
        hot_reload_supported: false,
        restart_requirements,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservabilityConfig {
    #[serde(default = "default_log_level")]
    pub log_level: String,
    #[serde(default)]
    pub otlp_endpoint: Option<String>,
    #[serde(default)]
    pub metrics_enabled: bool,
}

// ─── AppConfig (root) ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_env")]
    pub env: Environment,
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub database: Option<DatabaseConfig>,
    #[serde(default)]
    pub redis: Option<RedisConfig>,
    #[serde(default)]
    pub object_storage: Option<ObjectStorageConfig>,
    #[serde(default)]
    pub auth: Option<AuthConfig>,
    #[serde(default)]
    pub ai: AiConfig,
    #[serde(default)]
    pub features: FeatureConfig,
    #[serde(default)]
    pub security: SecurityConfig,
    #[serde(default)]
    pub observability: ObservabilityConfig,
    #[serde(default)]
    pub providers: ProvidersConfig,
}

// ─── Default functions ──────────────────────────────────────────────────────

fn default_env() -> Environment {
    Environment::Development
}
fn default_server_host() -> String {
    "0.0.0.0".to_string()
}
fn default_server_port() -> u16 {
    8000
}
fn default_db_max_connections() -> u32 {
    10
}
fn default_db_connect_timeout_seconds() -> u64 {
    5
}
fn default_jwt_expiration_seconds() -> u64 {
    900
}
fn default_refresh_expiration_seconds() -> u64 {
    604800
}
fn default_true() -> bool {
    true
}
fn default_ai_enabled() -> bool {
    false
}
fn default_llm_provider() -> LlmProviderType {
    LlmProviderType::Disabled
}
fn default_timeout_seconds() -> u64 {
    60
}
fn default_max_retries() -> u32 {
    2
}
fn default_streaming_enabled() -> bool {
    true
}
fn default_temperature() -> f32 {
    0.2
}
fn default_max_tokens() -> u32 {
    4096
}
fn default_ollama_url() -> String {
    "http://localhost:11434".to_string()
}
fn default_ollama_model() -> String {
    "llama3.1:8b".to_string()
}
fn default_embedding_model() -> String {
    "nomic-embed-text".to_string()
}
fn default_openai_model() -> String {
    "gpt-4o".to_string()
}
fn default_anthropic_model() -> String {
    "claude-sonnet-4-20250514".to_string()
}
fn default_openrouter_base_url() -> String {
    "https://openrouter.ai/api/v1".to_string()
}
fn default_openrouter_model() -> String {
    "openai/gpt-4o".to_string()
}
fn default_azure_api_version() -> String {
    "2024-08-01-preview".to_string()
}
fn default_bedrock_region() -> String {
    "us-east-1".to_string()
}
fn default_cors_allowed_origins() -> Vec<String> {
    vec!["http://localhost:3000".to_string()]
}
fn default_rate_limit_rpm() -> u32 {
    300
}
fn default_log_level() -> String {
    "info".to_string()
}

// ─── Config loading ─────────────────────────────────────────────────────────

/// Load config with precedence: hardcoded defaults → Sip.toml → SIP_ env vars
///
/// Environment variables win over the file. Nested keys use `__` as the path
/// separator, so provider selection can be overridden per capability with
/// `SIP_PROVIDERS__<CAPABILITY>__<KEY>` (see [`ProvidersConfig::ENV_PREFIX`] and
/// `docs/deployment/providers.md`). Unknown capabilities and modes are load
/// errors: the override never silently falls back to the file value.
pub fn load_config() -> Result<AppConfig, Box<figment::Error>> {
    Figment::new()
        .merge(Toml::file("Sip.toml"))
        .merge(Env::prefixed("SIP_").split("__"))
        .extract()
        .map_err(Box::new)
}

/// Load config from a specific TOML file path (useful for testing)
///
/// Same precedence as [`load_config`]: the file first, then `SIP_` environment
/// overrides.
pub fn load_config_from(path: &str) -> Result<AppConfig, Box<figment::Error>> {
    Figment::new()
        .merge(Toml::file(path))
        .merge(Env::prefixed("SIP_").split("__"))
        .extract()
        .map_err(Box::new)
}

/// Load config from a TOML file **without** merging `SIP_` environment overrides.
///
/// For callers that must evaluate exactly the file: fixture-based parsing tests,
/// where an ambient `SIP_PROVIDERS__*` variable on the developer's host must not
/// silently change the configuration under test. Production paths use
/// [`load_config`] / [`load_config_from`].
pub fn load_config_from_file(path: &str) -> Result<AppConfig, Box<figment::Error>> {
    Figment::new()
        .merge(Toml::file(path))
        .extract()
        .map_err(Box::new)
}

/// Load config for the SIP configuration sub-section from env vars only
/// Used by Docker where structured TOML is inconvenient; we map flat SIP_ vars
/// into the nested config tree via figment's join/downcast.
///
/// This is a convenience: in Docker, users set SIP_DATABASE__URL, SIP_AI__ENABLED,
/// SIP_LLM__PROVIDER, etc. directly as env vars.
pub fn load_config_docker() -> Result<AppConfig, Box<figment::Error>> {
    Figment::new()
        .merge(Env::prefixed("SIP_").split("__"))
        .extract()
        .map_err(Box::new)
}

// ─── Backward-compatible flat env mapping ───────────────────────────────────
//
// The new config is nested (ai.ollama.url, ai.ollama.model, etc.)
// but existing users have SIP_OLLAMA_URL and SIP_OLLAMA_MODEL.
//
// Figment's Env::prefixed("SIP_") maps SIP_OLLAMA_URL → ollama_url (flat).
// For nested access, it also tries SIP_AI_OLLAMA_URL → ai.ollama.url.
//
// To support both, we provide a flattening adapter that maps old flat
// env vars to their new nested equivalents.

/// Apply backward-compatible aliases for old flat env var names.
/// Call this after load_config() to ensure old SIP_OLLAMA_URL works.
pub fn apply_backward_compat(config: &mut AppConfig) {
    // Read flat old-style env vars directly
    if let Ok(val) = std::env::var("SIP_OLLAMA_URL") {
        config.ai.ollama.url = val;
    }
    if let Ok(val) = std::env::var("SIP_OLLAMA_MODEL") {
        config.ai.ollama.model = val;
    }
}

// ─── Validation ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ConfigValidation {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl ConfigValidation {
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn has_warnings(&self) -> bool {
        !self.warnings.is_empty()
    }
}

impl std::fmt::Display for ConfigValidation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for e in &self.errors {
            writeln!(f, "ERROR: {}", e)?;
        }
        for w in &self.warnings {
            writeln!(f, "WARNING: {}", w)?;
        }
        Ok(())
    }
}

// ─── Provider dependency validation ─────────────────────────────────────────
//
// A mode is a *promise about where a capability runs*, and each mode implies
// dependencies. Validating those dependencies is what makes the choice
// fail-closed: an operator who writes `mode = "remote"` without an endpoint, or
// `mode = "disabled"` on a capability marked `required`, has built a deployment
// that cannot serve the capability while claiming it can. Each of those is an
// error, not a warning, and `sip-api` refuses to start on any of them
// (`crates/sip-api/src/main.rs`) regardless of environment — a demo or
// development process is no more able to reach a provider it has no endpoint
// for than a production one.
//
// The rules, per capability, on the **resolved** configuration (so `SIP_*`
// environment overrides are already merged in, per `load_config`):
//
// | mode | required dependencies |
// |------|-----------------------|
// | `remote` | `remote_url`, an absolute `http(s)` URL — `https` in staging/production so the credential is not sent in the clear; `secret_ref` when `required = true` |
// | `local` | the local backend: `ai.ollama.url` for `ai`/`embeddings`, `database.url` for `search`/`documents` (errors only when `required = true`, warnings otherwise) |
// | `disabled` | none — but `required = true` is a contradiction (error), and `remote_url`/`secret_ref` would be silently ignored (error) |
//
// Local backends that are missing raise a *warning* rather than an error when
// the capability is optional: an install that does not use AI must not be
// forced to configure an inference endpoint. Marking a capability `required`
// is the operator's statement that it must work, so the same missing backend
// becomes fatal.

/// What a `local` capability needs from the rest of this deployment.
///
/// Returns the config key that is missing, or `None` when the dependency is
/// satisfied. `ai` and `embeddings` both run on the local inference runtime, so
/// they share `ai.ollama.url`; `search` and `documents` are served from the
/// local database.
fn missing_local_dependency(capability: &str, config: &AppConfig) -> Option<&'static str> {
    match capability {
        "ai" => config
            .ai
            .ollama
            .url
            .trim()
            .is_empty()
            .then_some("ai.ollama.url"),
        "embeddings" => config
            .ai
            .ollama
            .url
            .trim()
            .is_empty()
            .then_some("ai.ollama.url (the local embeddings runtime)"),
        "search" | "documents" => config
            .database
            .as_ref()
            .map_or(true, |db| db.url.trim().is_empty())
            .then_some("database.url"),
        _ => None,
    }
}

/// Is `url` an absolute `http(s)` endpoint with a host a provider can be reached at?
fn is_absolute_http_url(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    // Reject an empty authority (`https://`, `https:///v1`) before the URL parser
    // has a chance to normalise the extra slash into a host.
    if rest.is_empty() || rest.starts_with(['/', '?', '#']) {
        return false;
    }
    match url::Url::parse(url) {
        Ok(parsed) => {
            matches!(parsed.scheme(), "http" | "https")
                && parsed.host_str().is_some_and(|host| !host.is_empty())
        }
        Err(_) => false,
    }
}

/// Whether a well-formed `remote_url` uses plaintext `http://`.
fn is_plaintext_http_url(url: &str) -> bool {
    url::Url::parse(url)
        .map(|parsed| parsed.scheme() == "http")
        .unwrap_or(false)
}

/// Validate the per-capability provider selection against the dependencies each
/// mode implies, on the fully resolved configuration.
///
/// Called from [`validate_config`]; exported on its own because startup code
/// wants to treat provider problems as fatal in *every* environment
/// (`sip-api`), while the rest of the config keeps its
/// "errors only abort in staging/production" behaviour.
///
/// Errors are rendered as `providers.<capability>: <what is missing and how to
/// fix it>`. No message ever contains secret material: the only credential-like
/// value a provider config can hold is a `secret_ref`, which is a reference, and
/// an unusable one is reported by key name only.
pub fn validate_providers(config: &AppConfig) -> ConfigValidation {
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let is_strict = config.env.is_strict();

    for (capability, provider) in config.providers.iter() {
        // `secret_ref` is a validated type, so this only fires for a reference
        // built programmatically (the TOML/env path cannot produce one). The
        // error names the capability and key, never the value: an invalid
        // reference is usually a pasted credential.
        if let Some(reference) = provider.secret_ref.as_ref() {
            if SecretReference::parse(&reference.to_reference_string()).is_err() {
                errors.push(format!(
                    "providers.{}.secret_ref is not a valid secret reference; expected \
                     `env:NAME` or `file:/path`",
                    capability
                ));
            }
        }

        match provider.mode {
            ProviderMode::Disabled => {
                // `required = true` + `disabled` is the central contradiction:
                // the operator said the capability cannot be switched off and
                // also switched it off. Fail closed instead of picking one.
                if provider.required {
                    errors.push(format!(
                        "providers.{}: mode = \"disabled\" but required = true. A required \
                         capability cannot be switched off; select mode = \"local\" or \
                         \"remote\", or drop required = true",
                        capability
                    ));
                }
                // Routing data for a capability that is off would be read by
                // nobody, so it is almost certainly a leftover from a previous
                // mode. Reporting it prevents the "I set the endpoint, why is
                // it not used?" failure.
                if provider
                    .remote_url
                    .as_deref()
                    .is_some_and(|url| !url.trim().is_empty())
                {
                    errors.push(format!(
                        "providers.{}: mode = \"disabled\" ignores remote_url. Remove the key \
                         or select mode = \"remote\"",
                        capability
                    ));
                }
                if provider.secret_ref.is_some() {
                    errors.push(format!(
                        "providers.{}: mode = \"disabled\" ignores secret_ref. Remove the key \
                         or select mode = \"remote\"",
                        capability
                    ));
                }
                if !provider.required {
                    warnings.push(format!(
                        "providers.{} is disabled: features that depend on it will be \
                         unavailable until it is re-enabled (requires a restart)",
                        capability
                    ));
                }
            }
            ProviderMode::Remote => {
                match provider.remote_url.as_deref().map(str::trim) {
                    None | Some("") => errors.push(format!(
                        "providers.{}: mode = \"remote\" requires remote_url (the base URL of \
                         the hosted provider). Set providers.{}.remote_url or \
                         SIP_PROVIDERS__{}__REMOTE_URL",
                        capability,
                        capability,
                        capability.to_uppercase()
                    )),
                    Some(url) if !is_absolute_http_url(url) => errors.push(format!(
                        "providers.{}.remote_url: expected an absolute `https://` (or `http://`) \
                         URL with a host; the value is not a valid endpoint",
                        capability
                    )),
                    Some(url) if is_strict && is_plaintext_http_url(url) => errors.push(format!(
                        "providers.{}.remote_url uses plaintext http:// in {}. The credential is \
                         sent with every request, so staging/production require https://",
                        capability, config.env
                    )),
                    Some(_) => {}
                }
                // A hosted provider that is required must name where its
                // credential comes from; otherwise the deployment is required
                // to work but has no way to authenticate.
                if provider.required && provider.secret_ref.is_none() {
                    errors.push(format!(
                        "providers.{}: required = true with mode = \"remote\" needs secret_ref \
                         (`env:NAME` or `file:/path`) for the provider credential",
                        capability
                    ));
                }
            }
            ProviderMode::Local => {
                if let Some(missing) = missing_local_dependency(capability, config) {
                    if provider.required {
                        errors.push(format!(
                            "providers.{}: mode = \"local\" and required = true, but {} is not \
                             configured. Configure it, or select mode = \"remote\"",
                            capability, missing
                        ));
                    } else {
                        warnings.push(format!(
                            "providers.{} is local but {} is not configured; the capability will \
                             be unavailable",
                            capability, missing
                        ));
                    }
                }
                // `ai` is reached through `ai.enabled` as well as through the
                // capability table; a required local AI capability that the AI
                // subsystem has switched off cannot be served.
                if capability == "ai" && provider.required && !config.ai.enabled {
                    errors.push(
                        "providers.ai: required = true but ai.enabled = false. Enable AI or drop \
                         required = true"
                            .to_string(),
                    );
                }
                if provider.remote_url.is_some() {
                    warnings.push(format!(
                        "providers.{} is local: remote_url is ignored until mode = \"remote\"",
                        capability
                    ));
                }
            }
        }
    }

    ConfigValidation { errors, warnings }
}

/// Validate the configuration, returning actionable errors and warnings.
pub fn validate_config(config: &AppConfig) -> ConfigValidation {
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let is_strict = config.env.is_strict();
    let is_dev = config.env.is_development_like();

    // ── Database ──
    if config.database.is_none() || config.database.as_ref().map_or(true, |d| d.url.is_empty()) {
        errors.push("SIP_DATABASE_URL is required".into());
    }

    // ── Redis ──
    if config.redis.is_none() && is_strict {
        warnings.push("Redis not configured. Caching and rate limiting will be disabled.".into());
    }

    // ── Object Storage ──
    if let Some(os) = config.object_storage.as_ref() {
        if os.enabled {
            if os.endpoint.is_empty() {
                errors.push("Object storage is enabled but endpoint is empty".into());
            }
            if os.bucket.is_empty() {
                errors.push("Object storage is enabled but bucket is empty".into());
            }
        }
    }

    // ── Auth ──
    if let Some(ref auth) = config.auth {
        if auth.jwt_secret.len() < 32 && is_strict {
            errors.push("JWT secret must be at least 32 characters in staging/production".into());
        }
        if auth.jwt_secret.len() < 32 && !is_strict {
            warnings.push("JWT secret should be at least 32 characters for security".into());
        }
    }

    // ── AI ──
    if config.ai.enabled {
        match config.ai.provider {
            LlmProviderType::Disabled => {
                errors.push("AI is enabled but LLM provider is 'disabled'".into());
            }
            LlmProviderType::Ollama => {
                if config.ai.ollama.url.is_empty() {
                    errors.push("Ollama provider selected but SIP_OLLAMA_URL is empty".into());
                }
            }
            LlmProviderType::OpenAI => match &config.ai.openai {
                Some(oc) if oc.api_key.is_empty() => {
                    errors.push("OpenAI provider selected but SIP_OPENAI_API_KEY is empty".into());
                }
                None => {
                    errors.push("OpenAI provider selected but no OpenAI config provided".into());
                }
                _ => {}
            },
            LlmProviderType::Anthropic => match &config.ai.anthropic {
                Some(ac) if ac.api_key.is_empty() => {
                    errors.push(
                        "Anthropic provider selected but SIP_ANTHROPIC_API_KEY is empty".into(),
                    );
                }
                None => {
                    errors.push(
                        "Anthropic provider selected but no Anthropic config provided".into(),
                    );
                }
                _ => {}
            },
            LlmProviderType::OpenRouter => match &config.ai.openrouter {
                Some(oc) if oc.api_key.is_empty() => {
                    errors.push(
                        "OpenRouter provider selected but SIP_OPENROUTER_API_KEY is empty".into(),
                    );
                }
                None => {
                    errors.push(
                        "OpenRouter provider selected but no OpenRouter config provided".into(),
                    );
                }
                _ => {}
            },
            LlmProviderType::AzureOpenAI => {
                match &config.ai.azure_openai {
                    Some(ac) => {
                        if ac.api_key.is_empty() {
                            errors.push("Azure OpenAI provider selected but SIP_AZURE_OPENAI_API_KEY is empty".into());
                        }
                        if ac.endpoint.is_empty() {
                            errors.push("Azure OpenAI provider selected but SIP_AZURE_OPENAI_ENDPOINT is empty".into());
                        }
                        if ac.deployment.is_empty() {
                            errors.push("Azure OpenAI provider selected but SIP_AZURE_OPENAI_DEPLOYMENT is empty".into());
                        }
                    }
                    None => {
                        errors.push(
                            "Azure OpenAI provider selected but no Azure config provided".into(),
                        );
                    }
                }
            }
            LlmProviderType::Bedrock => match &config.ai.bedrock {
                Some(bc) if bc.model_id.is_empty() => {
                    errors
                        .push("Bedrock provider selected but SIP_BEDROCK_MODEL_ID is empty".into());
                }
                None => {
                    errors.push("Bedrock provider selected but no Bedrock config provided".into());
                }
                _ => {}
            },
            LlmProviderType::CustomHttp => match &config.ai.custom_http {
                Some(cc) if cc.base_url.is_empty() => {
                    errors.push(
                        "Custom HTTP provider selected but SIP_CUSTOM_LLM_BASE_URL is empty".into(),
                    );
                }
                None => {
                    errors.push(
                        "Custom HTTP provider selected but no custom HTTP config provided".into(),
                    );
                }
                _ => {}
            },
        }
    } else {
        // AI disabled — ensure provider is set to disabled (or warn)
        if config.ai.provider != LlmProviderType::Disabled && is_strict {
            warnings.push("AI is disabled but LLM provider is not set to 'disabled'".into());
        }
    }

    // ── Feature dependencies ──
    if config.features.rag_enabled && !config.ai.enabled {
        if is_strict {
            errors.push("RAG feature requires AI to be enabled".into());
        } else {
            warnings.push("RAG feature enabled but AI is disabled — RAG will not function".into());
        }
    }
    if config.features.semantic_search_enabled && !config.ai.enabled && is_strict {
        warnings.push(
            "Semantic search requires AI for embeddings. Enable AI or disable semantic search."
                .into(),
        );
    }
    if config.features.document_ingestion_enabled && config.object_storage.is_none() {
        if is_strict {
            errors.push("Document ingestion requires object storage configuration".into());
        } else {
            warnings.push("Document ingestion enabled but no object storage configured".into());
        }
    }
    if config.features.marketplace_enabled && !config.features.plugin_system_enabled {
        errors.push("Marketplace requires plugin system to be enabled".into());
    }
    if config.features.experimental_enabled && is_strict {
        warnings.push("Experimental features are enabled in a strict environment".into());
    }

    // ── Production validation ──
    if config.env.is_production() {
        // CORS must be explicitly configured in production
        if config.security.cors_allowed_origins == default_cors_allowed_origins() {
            warnings.push("Production uses default CORS origins (localhost:3000). Configure SIP_CORS_ALLOWED_ORIGINS for your domain.".into());
        }
        // Require HTTPS
        if !config.security.require_https {
            warnings.push(
                "SIP_REQUIRE_HTTPS is not enabled in production. Consider enabling it.".into(),
            );
        }
        // Rate limiting should be reasonable
        if config.security.rate_limit_rpm >= 1000 {
            warnings.push(
                "Rate limit is very high for production. Consider lowering SIP_RATE_LIMIT_RPM."
                    .into(),
            );
        }
    }

    // ── Providers ──
    let providers = validate_providers(config);
    errors.extend(providers.errors);
    warnings.extend(providers.warnings);

    // ── Dev mode relaxations ──
    if is_dev {
        // These are just informational for dev mode
        if config.ai.provider == LlmProviderType::Ollama && config.ai.ollama.url.is_empty() {
            warnings.push("Ollama URL not set; defaulting to http://localhost:11434".into());
        }
    }

    ConfigValidation { errors, warnings }
}

/// Result of resolving every configured provider `secret_ref` at start-up.
#[derive(Debug, Clone, Default)]
pub struct ProviderSecretResolution {
    /// Resolved credentials keyed by capability (`ai`, `embeddings`, ...).
    pub secrets: std::collections::BTreeMap<String, SecretValue>,
    /// Unresolved references for `required` capabilities: fatal at start-up.
    pub errors: Vec<String>,
    /// Unresolved references for optional capabilities.
    pub warnings: Vec<String>,
}

impl ProviderSecretResolution {
    /// True when every required reference resolved.
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Resolve every declared provider `secret_ref` into a [`SecretValue`].
///
/// Fail-closed: a missing/empty secret for a capability marked `required`
/// becomes an error (the API refuses to start on [`ProviderSecretResolution::errors`]).
/// For an optional capability the same problem is a warning. Messages name the
/// capability, the reference, and the reason — never the credential.
pub fn resolve_provider_secrets(config: &AppConfig) -> ProviderSecretResolution {
    let mut resolution = ProviderSecretResolution::default();
    for (capability, provider) in config.providers.iter() {
        if provider.mode == ProviderMode::Disabled {
            continue;
        }
        let Some(reference) = provider.secret_ref.as_ref() else {
            continue;
        };
        match reference.resolve() {
            Ok(value) => {
                resolution.secrets.insert(capability.to_string(), value);
            }
            Err(error) => {
                let message = format!("providers.{}.secret_ref: {}", capability, error);
                if provider.required {
                    resolution.errors.push(message);
                } else {
                    resolution.warnings.push(message);
                }
            }
        }
    }
    resolution
}

// ─── Redacted display ───────────────────────────────────────────────────────

/// Returns a redacted representation of the config safe for logging/diagnostics.
/// API keys, secrets, and tokens are replaced with "[REDACTED]".
pub fn redacted_config(config: &AppConfig) -> serde_json::Value {
    let ai_redacted = redact_ai_config(&config.ai);
    let auth_redacted = config.auth.as_ref().map(|a| {
        serde_json::json!({
            "jwt_secret": "[REDACTED]",
            "jwt_expiration_seconds": a.jwt_expiration_seconds,
            "refresh_expiration_seconds": a.refresh_expiration_seconds,
        })
    });
    let storage_redacted = config.object_storage.as_ref().map(|os| {
        serde_json::json!({
            "endpoint": os.endpoint,
            "bucket": os.bucket,
            "access_key": "[REDACTED]",
            "secret_key": "[REDACTED]",
            "use_ssl": os.use_ssl,
            "enabled": os.enabled,
        })
    });

    serde_json::json!({
        "env": config.env.to_string(),
        "server": {
            "host": config.server.host,
            "port": config.server.port,
        },
        "database": config.database.as_ref().map(|d| {
            serde_json::json!({
                "url": redact_url_password(&d.url),
                "max_connections": d.max_connections,
            })
        }),
        "redis": config.redis.as_ref().map(|r| {
            serde_json::json!({
                "url": redact_url_password(&r.url),
                "enabled": r.enabled,
            })
        }),
        "object_storage": storage_redacted,
        "auth": auth_redacted,
        "ai": ai_redacted,
        "providers": config.providers.redacted_json(),
        "features": serde_json::to_value(&config.features).unwrap_or_default(),
        "security": {
            "cors_allowed_origins": &config.security.cors_allowed_origins,
            "require_https": config.security.require_https,
            "rate_limit_rpm": config.security.rate_limit_rpm,
        },
        "observability": {
            "log_level": config.observability.log_level,
            "otlp_endpoint": config.observability.otlp_endpoint,
            "metrics_enabled": config.observability.metrics_enabled,
        },
    })
}

fn redact_url_password(url: &str) -> String {
    // Replace the password in a quoted PostgreSQL connection URL.
    if let Some(at_pos) = url.find('@') {
        if let Some(colon_pos) = url[..at_pos].rfind(':') {
            let prefix = &url[..colon_pos + 1];
            let suffix = &url[at_pos..];
            return format!("{}[REDACTED]{}", prefix, suffix);
        }
    }
    url.to_string()
}

fn redact_ai_config(ai: &AiConfig) -> serde_json::Value {
    let ollama = serde_json::json!({
        "url": ai.ollama.url,
        "model": ai.ollama.model,
        "embedding_model": ai.ollama.embedding_model,
    });

    let openai = ai.openai.as_ref().map(|o| {
        serde_json::json!({
            "api_key": redact_secret(&o.api_key),
            "base_url": o.base_url,
            "model": o.model,
        })
    });

    let anthropic = ai.anthropic.as_ref().map(|a| {
        serde_json::json!({
            "api_key": redact_secret(&a.api_key),
            "base_url": a.base_url,
            "model": a.model,
        })
    });

    let openrouter = ai.openrouter.as_ref().map(|o| {
        serde_json::json!({
            "api_key": redact_secret(&o.api_key),
            "base_url": o.base_url,
            "model": o.model,
        })
    });

    let azure = ai.azure_openai.as_ref().map(|a| {
        serde_json::json!({
            "api_key": redact_secret(&a.api_key),
            "endpoint": a.endpoint,
            "deployment": a.deployment,
            "api_version": a.api_version,
        })
    });

    let bedrock = ai.bedrock.as_ref().map(|b| {
        serde_json::json!({
            "region": b.region,
            "model_id": b.model_id,
            "use_credential_chain": b.use_credential_chain,
        })
    });

    let custom = ai.custom_http.as_ref().map(|c| {
        serde_json::json!({
            "base_url": c.base_url,
            "api_key": c.api_key.as_ref().map(|k| redact_secret(k)).unwrap_or_else(|| "none".to_string()),
            "model": c.model,
            "auth_header_name": c.auth_header_name,
            "auth_header_prefix": c.auth_header_prefix,
        })
    });

    serde_json::json!({
        "enabled": ai.enabled,
        "provider": ai.provider.to_string(),
        "timeout_seconds": ai.timeout_seconds,
        "max_retries": ai.max_retries,
        "streaming_enabled": ai.streaming_enabled,
        "request_logging_enabled": ai.request_logging_enabled,
        "default_temperature": ai.default_temperature,
        "default_max_tokens": ai.default_max_tokens,
        "ollama": ollama,
        "openai": openai,
        "anthropic": anthropic,
        "openrouter": openrouter,
        "azure_openai": azure,
        "bedrock": bedrock,
        "custom_http": custom,
    })
}

fn redact_secret(s: &str) -> String {
    if s.is_empty() {
        return "(empty)".to_string();
    }
    if s.len() <= 8 {
        return "[REDACTED]".to_string();
    }
    format!("{}...{}", &s[..4], &s[s.len() - 4..])
}

// ─── Config inspection ───────────────────────────────────────────────────────

/// Summary of effective configuration for display to operators.
#[derive(Debug, Serialize)]
pub struct ConfigStatus {
    pub env: String,
    pub ai_enabled: bool,
    pub llm_provider: String,
    pub model: Option<String>,
    pub features_enabled: Vec<String>,
    pub features_disabled: Vec<String>,
    pub validation_errors: Vec<String>,
    pub validation_warnings: Vec<String>,
    pub is_valid: bool,
    pub redacted_config: serde_json::Value,
    /// Effective, redacted provider diagnostics: modes, sources, validation
    /// status and restart requirements. See [`provider_diagnostics`].
    pub providers: ProviderDiagnostics,
}

pub fn config_status(config: &AppConfig) -> ConfigStatus {
    let validation = validate_config(config);
    let model_name = match config.ai.provider {
        LlmProviderType::Ollama => Some(config.ai.ollama.model.clone()),
        LlmProviderType::OpenAI => config.ai.openai.as_ref().map(|o| o.model.clone()),
        LlmProviderType::Anthropic => config.ai.anthropic.as_ref().map(|a| a.model.clone()),
        LlmProviderType::OpenRouter => config.ai.openrouter.as_ref().map(|o| o.model.clone()),
        LlmProviderType::AzureOpenAI => config
            .ai
            .azure_openai
            .as_ref()
            .map(|a| a.deployment.clone()),
        LlmProviderType::Bedrock => config.ai.bedrock.as_ref().map(|b| b.model_id.clone()),
        LlmProviderType::CustomHttp => config.ai.custom_http.as_ref().map(|c| c.model.clone()),
        LlmProviderType::Disabled => None,
    };

    let mut features_enabled = Vec::new();
    let mut features_disabled = Vec::new();

    macro_rules! check_feature {
        ($cond:expr, $name:expr) => {
            if $cond {
                features_enabled.push($name.to_string());
            } else {
                features_disabled.push($name.to_string());
            }
        };
    }

    check_feature!(config.features.ai_chat_enabled, "ai_chat");
    check_feature!(config.features.rag_enabled, "rag");
    check_feature!(config.features.graph_enabled, "graph");
    check_feature!(config.features.plugin_system_enabled, "plugin_system");
    check_feature!(
        config.features.document_ingestion_enabled,
        "document_ingestion"
    );
    check_feature!(config.features.semantic_search_enabled, "semantic_search");
    check_feature!(config.features.dispatch_enabled, "dispatch");
    check_feature!(config.features.parts_inventory_enabled, "parts_inventory");
    check_feature!(
        config.features.disposables_tracking_enabled,
        "disposables_tracking"
    );
    check_feature!(config.features.billing_enabled, "billing");
    check_feature!(config.features.api_docs_enabled, "api_docs");
    check_feature!(config.features.marketplace_enabled, "marketplace");
    check_feature!(config.features.experimental_enabled, "experimental");

    let is_valid = validation.is_valid();
    let providers = provider_diagnostics(config);
    ConfigStatus {
        env: config.env.to_string(),
        ai_enabled: config.ai.enabled,
        llm_provider: config.ai.provider.to_string(),
        model: model_name,
        features_enabled,
        features_disabled,
        validation_errors: validation.errors,
        validation_warnings: validation.warnings,
        is_valid,
        redacted_config: redacted_config(config),
        providers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_is_loaded() {
        let config = Figment::new().extract::<AppConfig>();
        assert!(
            config.is_ok(),
            "Should load with defaults: {:?}",
            config.err()
        );
        let c = config.unwrap();
        assert_eq!(c.env, Environment::Development);
        assert_eq!(c.server.port, 8000);
        assert!(
            c.database.is_none(),
            "Database should be None when not configured"
        );
    }

    #[test]
    fn test_environment_display() {
        assert_eq!(Environment::Local.to_string(), "local");
        assert_eq!(Environment::Production.to_string(), "production");
    }

    #[test]
    fn test_environment_is_helpers() {
        assert!(Environment::Development.is_development_like());
        assert!(!Environment::Production.is_development_like());
        assert!(Environment::Staging.is_strict());
        assert!(!Environment::Development.is_strict());
        assert!(Environment::Production.is_production());
    }

    #[test]
    fn test_llm_provider_display() {
        assert_eq!(LlmProviderType::Ollama.to_string(), "ollama");
        assert_eq!(LlmProviderType::Disabled.to_string(), "disabled");
    }

    #[test]
    fn test_secret_redaction() {
        assert_eq!(redact_secret(""), "(empty)");
        assert_eq!(redact_secret("ab"), "[REDACTED]");
        assert_eq!(redact_secret("sk-1234567890abcdef"), "sk-1...cdef");
        assert_eq!(redact_secret("short"), "[REDACTED]");
    }

    #[test]
    fn test_url_password_redaction() {
        let password = ["secret", "pass"].concat();
        let url = format!("postgres://user:{}@localhost:5432/db", password);
        let redacted = redact_url_password(&url);
        assert!(redacted.contains("user:"));
        assert!(redacted.contains("[REDACTED]"));
        assert!(!redacted.contains(&password));
        assert!(redacted.contains("@localhost"));
    }

    #[test]
    fn test_redacted_config_no_secrets() {
        let db_url = ["postgres://sip", ":pass", "@localhost:5432/sip"].concat();
        let api_key = ["sk-proj-", "abcdefghijklmnop"].concat();
        let config = AppConfig {
            env: Environment::Development,
            server: ServerConfig {
                host: "0.0.0.0".into(),
                port: 8000,
            },
            database: Some(DatabaseConfig {
                url: db_url.clone(),
                max_connections: 10,
                connect_timeout_seconds: 5,
            }),
            redis: Some(RedisConfig {
                url: "redis://localhost:6379".into(),
                enabled: true,
            }),
            object_storage: Some(ObjectStorageConfig {
                endpoint: "http://localhost:9000".into(),
                bucket: "sip-docs".into(),
                access_key: ["minio", "admin"].concat(),
                secret_key: ["minio", "admin"].concat(),
                use_ssl: false,
                enabled: true,
            }),
            auth: Some(AuthConfig {
                jwt_secret: "k".repeat(36),
                jwt_expiration_seconds: 900,
                refresh_expiration_seconds: 604800,
            }),
            ai: AiConfig {
                enabled: true,
                provider: LlmProviderType::OpenAI,
                timeout_seconds: 60,
                max_retries: 2,
                streaming_enabled: true,
                request_logging_enabled: false,
                default_temperature: 0.2,
                default_max_tokens: 4096,
                ollama: OllamaConfig {
                    url: "http://localhost:11434".into(),
                    model: "llama3.1:8b".into(),
                    embedding_model: "nomic-embed-text".into(),
                },
                openai: Some(OpenAIConfig {
                    api_key: api_key.clone(),
                    base_url: None,
                    model: "gpt-4o".into(),
                }),
                anthropic: None,
                openrouter: None,
                azure_openai: None,
                bedrock: None,
                custom_http: None,
            },
            features: FeatureConfig {
                ai_chat_enabled: true,
                rag_enabled: true,
                graph_enabled: true,
                plugin_system_enabled: false,
                document_ingestion_enabled: true,
                semantic_search_enabled: true,
                dispatch_enabled: true,
                parts_inventory_enabled: true,
                disposables_tracking_enabled: false,
                billing_enabled: false,
                api_docs_enabled: true,
                marketplace_enabled: false,
                experimental_enabled: false,
                demo_mode: false,
            },
            security: SecurityConfig {
                bootstrap_token: None,
                cors_allowed_origins: vec!["http://localhost:3000".into()],
                require_https: false,
                rate_limit_rpm: 300,
            },
            observability: ObservabilityConfig {
                log_level: "info".into(),
                otlp_endpoint: None,
                metrics_enabled: false,
            },
            providers: ProvidersConfig::default(),
        };

        let redacted = redacted_config(&config);
        let s = redacted.to_string();

        // Check that secrets are not in the output
        assert!(!s.contains(&["minio", "admin"].concat()));
        assert!(!s.contains(&"k".repeat(36)));
        assert!(!s.contains(&api_key));

        // Check that redaction markers are present
        assert!(s.contains("[REDACTED]"));

        // Check that non-secret info is preserved
        assert!(s.contains("development"));
        assert!(s.contains("8000"));
        assert!(s.contains("gpt-4o"));
    }

    #[test]
    fn test_ai_disabled_validation() {
        let mut config = AppConfig {
            env: Environment::Development,
            server: ServerConfig {
                host: "0.0.0.0".into(),
                port: 8000,
            },
            database: Some(DatabaseConfig {
                url: "postgres://localhost/db".into(),
                max_connections: 10,
                connect_timeout_seconds: 5,
            }),
            redis: None,
            object_storage: None,
            auth: Some(AuthConfig {
                jwt_secret: ["a-reasonable", "-jwt", "-secret", "-that-is-long"].concat(),
                jwt_expiration_seconds: 900,
                refresh_expiration_seconds: 604800,
            }),
            ai: AiConfig {
                enabled: false,
                provider: LlmProviderType::Disabled,
                timeout_seconds: 60,
                max_retries: 2,
                streaming_enabled: true,
                request_logging_enabled: false,
                default_temperature: 0.2,
                default_max_tokens: 4096,
                ollama: OllamaConfig {
                    url: String::new(),
                    model: String::new(),
                    embedding_model: String::new(),
                },
                openai: None,
                anthropic: None,
                openrouter: None,
                azure_openai: None,
                bedrock: None,
                custom_http: None,
            },
            features: FeatureConfig {
                ai_chat_enabled: false,
                rag_enabled: false,
                graph_enabled: true,
                plugin_system_enabled: false,
                document_ingestion_enabled: false,
                semantic_search_enabled: false,
                dispatch_enabled: true,
                parts_inventory_enabled: true,
                disposables_tracking_enabled: false,
                billing_enabled: false,
                api_docs_enabled: true,
                marketplace_enabled: false,
                experimental_enabled: false,
                demo_mode: false,
            },
            security: SecurityConfig {
                bootstrap_token: None,
                cors_allowed_origins: vec!["http://localhost:3000".into()],
                require_https: false,
                rate_limit_rpm: 300,
            },
            observability: ObservabilityConfig {
                log_level: "info".into(),
                otlp_endpoint: None,
                metrics_enabled: false,
            },
            providers: ProvidersConfig::default(),
        };

        let validation = validate_config(&config);
        assert!(
            validation.is_valid(),
            "AI-disabled config should be valid: {:?}",
            validation.errors
        );
    }

    #[test]
    fn test_openai_missing_key_validation() {
        let mut config = AppConfig {
            env: Environment::Production,
            server: ServerConfig {
                host: "0.0.0.0".into(),
                port: 8000,
            },
            database: Some(DatabaseConfig {
                url: "postgres://localhost/db".into(),
                max_connections: 10,
                connect_timeout_seconds: 5,
            }),
            redis: None,
            object_storage: None,
            auth: Some(AuthConfig {
                jwt_secret: [
                    "a-very-secure",
                    "-jwt",
                    "-secret",
                    "-that-is-long-enough",
                    "-for-production",
                ]
                .concat(),
                jwt_expiration_seconds: 900,
                refresh_expiration_seconds: 604800,
            }),
            ai: AiConfig {
                enabled: true,
                provider: LlmProviderType::OpenAI,
                timeout_seconds: 60,
                max_retries: 2,
                streaming_enabled: true,
                request_logging_enabled: false,
                default_temperature: 0.2,
                default_max_tokens: 4096,
                ollama: OllamaConfig {
                    url: String::new(),
                    model: String::new(),
                    embedding_model: String::new(),
                },
                openai: Some(OpenAIConfig {
                    api_key: String::new(),
                    base_url: None,
                    model: "gpt-4o".into(),
                }),
                anthropic: None,
                openrouter: None,
                azure_openai: None,
                bedrock: None,
                custom_http: None,
            },
            features: FeatureConfig {
                ai_chat_enabled: true,
                rag_enabled: false,
                graph_enabled: true,
                plugin_system_enabled: false,
                document_ingestion_enabled: false,
                semantic_search_enabled: false,
                dispatch_enabled: true,
                parts_inventory_enabled: true,
                disposables_tracking_enabled: false,
                billing_enabled: false,
                api_docs_enabled: true,
                marketplace_enabled: false,
                experimental_enabled: false,
                demo_mode: false,
            },
            security: SecurityConfig {
                bootstrap_token: None,
                cors_allowed_origins: vec!["https://sip.example.com".into()],
                require_https: true,
                rate_limit_rpm: 300,
            },
            observability: ObservabilityConfig {
                log_level: "info".into(),
                otlp_endpoint: None,
                metrics_enabled: false,
            },
            providers: ProvidersConfig::default(),
        };

        let validation = validate_config(&config);
        assert!(
            !validation.is_valid(),
            "Should have errors for missing API key"
        );
        assert!(
            validation.errors.iter().any(|e| e.contains("API_KEY")),
            "Should mention API key: {:?}",
            validation.errors
        );
    }

    #[test]
    fn test_feature_dependency_validation() {
        let mut config = AppConfig {
            env: Environment::Staging,
            server: ServerConfig {
                host: "0.0.0.0".into(),
                port: 8000,
            },
            database: Some(DatabaseConfig {
                url: "postgres://localhost/db".into(),
                max_connections: 10,
                connect_timeout_seconds: 5,
            }),
            redis: None,
            object_storage: None,
            auth: Some(AuthConfig {
                jwt_secret: [
                    "a-very-secure",
                    "-jwt",
                    "-secret",
                    "-that-is-long-enough",
                    "-for-production",
                ]
                .concat(),
                jwt_expiration_seconds: 900,
                refresh_expiration_seconds: 604800,
            }),
            ai: AiConfig {
                enabled: false,
                provider: LlmProviderType::Disabled,
                timeout_seconds: 60,
                max_retries: 2,
                streaming_enabled: true,
                request_logging_enabled: false,
                default_temperature: 0.2,
                default_max_tokens: 4096,
                ollama: OllamaConfig {
                    url: String::new(),
                    model: String::new(),
                    embedding_model: String::new(),
                },
                openai: None,
                anthropic: None,
                openrouter: None,
                azure_openai: None,
                bedrock: None,
                custom_http: None,
            },
            features: FeatureConfig {
                ai_chat_enabled: false,
                rag_enabled: true,
                graph_enabled: true,
                plugin_system_enabled: false,
                document_ingestion_enabled: false,
                semantic_search_enabled: true,
                dispatch_enabled: true,
                parts_inventory_enabled: true,
                disposables_tracking_enabled: false,
                billing_enabled: false,
                api_docs_enabled: true,
                marketplace_enabled: false,
                experimental_enabled: false,
                demo_mode: false,
            },
            security: SecurityConfig {
                bootstrap_token: None,
                cors_allowed_origins: vec!["https://sip.example.com".into()],
                require_https: true,
                rate_limit_rpm: 300,
            },
            observability: ObservabilityConfig {
                log_level: "info".into(),
                otlp_endpoint: None,
                metrics_enabled: false,
            },
            providers: ProvidersConfig::default(),
        };

        let validation = validate_config(&config);
        // RAG without AI in staging
        assert!(
            !validation.is_valid() || validation.errors.iter().any(|e| e.contains("RAG")),
            "RAG without AI should cause error in staging: {:?}",
            validation.errors
        );
    }

    #[test]
    fn test_production_jwt_placeholder() {
        let mut config = AppConfig {
            env: Environment::Production,
            server: ServerConfig {
                host: "0.0.0.0".into(),
                port: 8000,
            },
            database: Some(DatabaseConfig {
                url: "postgres://localhost/db".into(),
                max_connections: 10,
                connect_timeout_seconds: 5,
            }),
            redis: None,
            object_storage: None,
            auth: Some(AuthConfig {
                jwt_secret: ["change", "me"].concat() + "xx",
                jwt_expiration_seconds: 900,
                refresh_expiration_seconds: 604800,
            }),
            ai: AiConfig {
                enabled: false,
                provider: LlmProviderType::Disabled,
                timeout_seconds: 60,
                max_retries: 2,
                streaming_enabled: true,
                request_logging_enabled: false,
                default_temperature: 0.2,
                default_max_tokens: 4096,
                ollama: OllamaConfig {
                    url: String::new(),
                    model: String::new(),
                    embedding_model: String::new(),
                },
                openai: None,
                anthropic: None,
                openrouter: None,
                azure_openai: None,
                bedrock: None,
                custom_http: None,
            },
            features: FeatureConfig {
                ai_chat_enabled: false,
                rag_enabled: false,
                graph_enabled: true,
                plugin_system_enabled: false,
                document_ingestion_enabled: false,
                semantic_search_enabled: false,
                dispatch_enabled: true,
                parts_inventory_enabled: true,
                disposables_tracking_enabled: false,
                billing_enabled: false,
                api_docs_enabled: true,
                marketplace_enabled: false,
                experimental_enabled: false,
                demo_mode: false,
            },
            security: SecurityConfig {
                bootstrap_token: None,
                cors_allowed_origins: vec!["https://sip.example.com".into()],
                require_https: true,
                rate_limit_rpm: 300,
            },
            observability: ObservabilityConfig {
                log_level: "info".into(),
                otlp_endpoint: None,
                metrics_enabled: false,
            },
            providers: ProvidersConfig::default(),
        };

        let validation = validate_config(&config);
        assert!(
            validation.errors.iter().any(|e| e.contains("JWT secret")),
            "Placeholder JWT in prod should error: {:?}",
            validation.errors
        );
    }

    #[test]
    fn test_config_status_no_secrets() {
        let config = AppConfig {
            env: Environment::Development,
            server: ServerConfig {
                host: "0.0.0.0".into(),
                port: 8000,
            },
            database: Some(DatabaseConfig {
                url: ["postgres://sip", ":secret", "@localhost/db"].concat(),
                max_connections: 10,
                connect_timeout_seconds: 5,
            }),
            redis: None,
            object_storage: None,
            auth: Some(AuthConfig {
                jwt_secret: ["a-reasonable", "-jwt", "-secret", "-that-is-long"].concat(),
                jwt_expiration_seconds: 900,
                refresh_expiration_seconds: 604800,
            }),
            ai: AiConfig {
                enabled: false,
                provider: LlmProviderType::Disabled,
                timeout_seconds: 60,
                max_retries: 2,
                streaming_enabled: true,
                request_logging_enabled: false,
                default_temperature: 0.2,
                default_max_tokens: 4096,
                ollama: OllamaConfig {
                    url: String::new(),
                    model: String::new(),
                    embedding_model: String::new(),
                },
                openai: None,
                anthropic: None,
                openrouter: None,
                azure_openai: None,
                bedrock: None,
                custom_http: None,
            },
            features: FeatureConfig::default(),
            security: SecurityConfig {
                bootstrap_token: None,
                cors_allowed_origins: vec![],
                require_https: false,
                rate_limit_rpm: 300,
            },
            observability: ObservabilityConfig {
                log_level: "info".into(),
                otlp_endpoint: None,
                metrics_enabled: false,
            },
            providers: ProvidersConfig::default(),
        };

        let status = config_status(&config);
        let json_str = serde_json::to_string(&status).unwrap();
        assert!(
            !json_str.contains(&["a-reasonable", "-jwt", "-secret", "-that-is-long"].concat()),
            "JWT secret value leaked"
        );
        // Check that the DB password is not present (the field name jwt_secret is expected)
        assert!(!json_str.contains("sip:secret@"), "DB password leaked");
    }

    #[test]
    fn test_backward_compat_ollama() {
        // Isolate from the developer's shell: ambient `SIP_PROVIDERS__*` (or a
        // broken override) must not make this env-driven test fail or change
        // what it parses.
        struct SipEnvGuard(Vec<(String, std::ffi::OsString)>);
        impl SipEnvGuard {
            fn capture_and_clear() -> Self {
                let saved: Vec<(String, std::ffi::OsString)> = std::env::vars_os()
                    .filter_map(|(key, value)| {
                        let key = key.into_string().ok()?;
                        key.starts_with("SIP_").then_some((key, value))
                    })
                    .collect();
                for (key, _) in &saved {
                    std::env::remove_var(key);
                }
                Self(saved)
            }
        }
        impl Drop for SipEnvGuard {
            fn drop(&mut self) {
                let names: Vec<String> = std::env::vars_os()
                    .filter_map(|(key, _)| key.into_string().ok())
                    .filter(|key| key.starts_with("SIP_"))
                    .collect();
                for key in names {
                    std::env::remove_var(key);
                }
                for (key, value) in &self.0 {
                    std::env::set_var(key, value);
                }
            }
        }

        let _guard = SipEnvGuard::capture_and_clear();
        std::env::set_var("SIP_OLLAMA_URL", "http://ollama:11434");
        std::env::set_var("SIP_OLLAMA_MODEL", "llama3.2:1b");
        std::env::set_var("SIP_DATABASE_URL", "postgres://localhost/test");

        let mut config = Figment::new()
            .merge(Env::prefixed("SIP_").split("__"))
            .extract::<AppConfig>()
            .unwrap();

        apply_backward_compat(&mut config);

        assert_eq!(config.ai.ollama.url, "http://ollama:11434");
        assert_eq!(config.ai.ollama.model, "llama3.2:1b");
    }

    // ── Provider selection ──

    /// Parse a provider-selection snippet the same way the loader does: a TOML
    /// document merged over the compiled-in defaults.
    fn from_toml(snippet: &str) -> AppConfig {
        Figment::new()
            .merge(figment::providers::Toml::string(snippet))
            .extract::<AppConfig>()
            .expect("provider snippet loads")
    }

    #[test]
    fn test_provider_defaults_are_local() {
        // No [providers] table at all: every capability stays `local`, which is
        // what existing single-node installs expect.
        let config = from_toml("");
        for (capability, provider) in config.providers.iter() {
            assert_eq!(provider.mode, ProviderMode::Local, "{}", capability);
            assert!(provider.remote_url.is_none(), "{}", capability);
            assert!(provider.secret_ref.is_none(), "{}", capability);
            assert!(!provider.required, "{}", capability);
        }
    }

    #[test]
    fn test_local_only_snippet_parses() {
        let config = from_toml(
            r#"
            [providers.ai]
            mode = "local"

            [providers.embeddings]
            mode = "local"

            [providers.search]
            mode = "local"

            [providers.documents]
            mode = "local"
            "#,
        );
        for (capability, provider) in config.providers.iter() {
            assert_eq!(provider.mode, ProviderMode::Local, "{}", capability);
        }
    }

    #[test]
    fn test_cloud_only_snippet_parses() {
        let secret_ref = ["env:", "SIP_AI", "_PROVIDER_URL_TOKEN"].concat();
        let snippet = format!(
            r#"
            [providers.ai]
            mode = "remote"
            remote_url = "https://ai.example.com/v1"
            secret_ref = "{}"
            required = true

            [providers.embeddings]
            mode = "remote"
            remote_url = "https://embeddings.example.com/v1"

            [providers.search]
            mode = "remote"
            remote_url = "https://search.example.com"

            [providers.documents]
            mode = "remote"
            remote_url = "https://documents.example.com"
            "#,
            secret_ref
        );
        let config = from_toml(&snippet);
        for (capability, provider) in config.providers.iter() {
            assert_eq!(provider.mode, ProviderMode::Remote, "{}", capability);
            assert!(provider.remote_url.is_some(), "{}", capability);
        }
        assert!(config.providers.ai.required);
        assert_eq!(
            config
                .providers
                .ai
                .secret_ref
                .as_ref()
                .map(SecretReference::to_reference_string)
                .as_deref(),
            Some(secret_ref.as_str())
        );
        assert!(!config.providers.search.required);
    }

    #[test]
    fn test_remote_url_requires_an_absolute_http_url_with_a_host() {
        for url in [
            "search.example.com",
            "ftp://search.example.com",
            "https://",
            "https:///v1",
            "https://exa mple.com",
            "https://search.example.com:99999",
            "http://",
        ] {
            let config = from_toml(&format!(
                "[providers.search]\nmode = \"remote\"\nremote_url = \"{}\"\n",
                url
            ));
            let validation = validate_providers(&config);
            assert!(
                validation
                    .errors
                    .iter()
                    .any(|e| e.contains("providers.search.remote_url")),
                "{} should be rejected as an endpoint: {:?}",
                url,
                validation.errors
            );
        }

        for url in [
            "https://search.example.com",
            "https://search.example.com/v1",
            "http://localhost:8080/v1?x=1#frag",
            "https://192.0.2.10/v1",
        ] {
            let config = from_toml(&format!(
                "[providers.search]\nmode = \"remote\"\nremote_url = \"{}\"\n",
                url
            ));
            let validation = validate_providers(&config);
            assert!(
                !validation.errors.iter().any(|e| e.contains("remote_url")),
                "{} should be accepted as an endpoint: {:?}",
                url,
                validation.errors
            );
        }
    }

    #[test]
    fn test_hybrid_snippet_parses() {
        let config = from_toml(
            r#"
            [providers.ai]
            mode = "local"

            [providers.search]
            mode = "remote"
            remote_url = "https://search.example.com"
            required = true

            [providers.documents]
            mode = "disabled"
            "#,
        );
        assert_eq!(config.providers.ai.mode, ProviderMode::Local);
        assert_eq!(config.providers.search.mode, ProviderMode::Remote);
        assert_eq!(config.providers.documents.mode, ProviderMode::Disabled);
        // Capabilities absent from the snippet keep the local default.
        assert_eq!(config.providers.embeddings.mode, ProviderMode::Local);
    }

    #[test]
    fn test_unknown_mode_is_a_load_error() {
        let result = Figment::new()
            .merge(figment::providers::Toml::string(
                "[providers.ai]\nmode = \"cloud\"\n",
            ))
            .extract::<AppConfig>();
        let err = result.expect_err("unknown mode must not be silently accepted");
        assert!(err.to_string().contains("cloud"), "{}", err);
    }

    #[test]
    fn test_unknown_provider_key_is_a_load_error() {
        // A typo must not silently downgrade a capability to `local`.
        let result = Figment::new()
            .merge(figment::providers::Toml::string(
                "[providers.search]\nmodee = \"remote\"\n",
            ))
            .extract::<AppConfig>();
        let err = result.expect_err("unknown key must not be silently ignored");
        assert!(err.to_string().contains("modee"), "{}", err);
    }

    #[test]
    fn test_provider_mode_display_and_default() {
        assert_eq!(ProviderMode::Local.to_string(), "local");
        assert_eq!(ProviderMode::Remote.to_string(), "remote");
        assert_eq!(ProviderMode::Disabled.to_string(), "disabled");
        // Defaults keep existing single-node installs running unchanged.
        let providers = ProvidersConfig::default();
        for (capability, provider) in providers.iter() {
            assert_eq!(
                provider.mode,
                ProviderMode::Local,
                "{} should default to local",
                capability
            );
            assert!(
                !provider.required,
                "{} should not be required by default",
                capability
            );
        }
        assert_eq!(ProvidersConfig::CAPABILITIES.len(), 4);
    }

    #[test]
    fn test_provider_env_var_names() {
        // The documented mapping: SIP_PROVIDERS__<CAPABILITY>__<KEY>.
        assert_eq!(
            ProvidersConfig::env_var_name("search", "mode").as_deref(),
            Some("SIP_PROVIDERS__SEARCH__MODE")
        );
        assert_eq!(
            ProvidersConfig::env_var_name("documents", "remote_url").as_deref(),
            Some("SIP_PROVIDERS__DOCUMENTS__REMOTE_URL")
        );
        // Unknown capabilities and keys have no override name: they are load
        // errors, never silently ignored.
        assert!(ProvidersConfig::env_var_name("video_transcoding", "mode").is_none());
        assert!(ProvidersConfig::env_var_name("search", "modee").is_none());
    }
}

impl Default for FeatureConfig {
    fn default() -> Self {
        Self {
            ai_chat_enabled: true,
            rag_enabled: true,
            graph_enabled: true,
            plugin_system_enabled: false,
            document_ingestion_enabled: true,
            semantic_search_enabled: true,
            dispatch_enabled: true,
            parts_inventory_enabled: true,
            disposables_tracking_enabled: false,
            billing_enabled: false,
            api_docs_enabled: true,
            marketplace_enabled: false,
            experimental_enabled: false,
            // Never default to a demo environment.
            demo_mode: false,
        }
    }
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: LlmProviderType::Disabled,
            timeout_seconds: default_timeout_seconds(),
            max_retries: default_max_retries(),
            streaming_enabled: default_streaming_enabled(),
            request_logging_enabled: false,
            default_temperature: default_temperature(),
            default_max_tokens: default_max_tokens(),
            ollama: OllamaConfig {
                url: default_ollama_url(),
                model: default_ollama_model(),
                embedding_model: default_embedding_model(),
            },
            openai: None,
            anthropic: None,
            openrouter: None,
            azure_openai: None,
            bedrock: None,
            custom_http: None,
        }
    }
}

impl Default for OllamaConfig {
    fn default() -> Self {
        Self {
            url: default_ollama_url(),
            model: default_ollama_model(),
            embedding_model: default_embedding_model(),
        }
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: default_server_host(),
            port: default_server_port(),
        }
    }
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            cors_allowed_origins: default_cors_allowed_origins(),
            require_https: false,
            rate_limit_rpm: default_rate_limit_rpm(),
            bootstrap_token: None,
        }
    }
}

impl Default for ObservabilityConfig {
    fn default() -> Self {
        Self {
            log_level: default_log_level(),
            otlp_endpoint: None,
            metrics_enabled: false,
        }
    }
}
