//! Dependency validation on the **resolved** configuration.
//!
//! `tests/provider_dependency_validation.rs` validates what a file declares; this
//! file validates what the process actually ends up with after
//! `SIP_PROVIDERS__*` environment overrides are merged (`load_config_from` merges
//! the environment after `Sip.toml`, so precedence is
//! defaults → file → environment).
//!
//! That distinction matters for fail-closed behaviour: an operator can break a
//! deployment *from the environment alone* — switch a capability to `remote`
//! with no endpoint, switch a required capability off, or point a production
//! deployment at a plaintext endpoint — and the file on disk will look fine.
//! Validation must see the merged result, not the file.
//!
//! This is its own integration-test binary because environment variables are
//! process-global; keeping them in a separate binary stops them leaking into the
//! other provider suites. `EnvOverride` also removes them on drop, so a failing
//! assertion cannot corrupt the next test.

mod support;

use sip_config::{
    load_config_from, validate_config, validate_providers, AppConfig, Environment, ProviderMode,
};

static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Sets `SIP_*` variables for the duration of a test and removes them on drop.
struct EnvOverride {
    _guard: std::sync::MutexGuard<'static, ()>,
    names: Vec<&'static str>,
}

impl EnvOverride {
    fn set(pairs: &[(&'static str, &'static str)]) -> Self {
        let guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        support::clear_ambient_sip_env();
        for (name, value) in pairs {
            std::env::set_var(name, value);
        }
        Self {
            _guard: guard,
            names: pairs.iter().map(|(name, _)| *name).collect(),
        }
    }
}

impl Drop for EnvOverride {
    fn drop(&mut self) {
        for name in &self.names {
            std::env::remove_var(name);
        }
    }
}

/// Load `sip_toml` through the production loader (TOML first, environment
/// second).
fn load(sip_toml: &str, tag: &str) -> AppConfig {
    let dir = std::env::temp_dir().join(format!(
        "sip-provider-dep-env-{}-{}",
        tag,
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("Sip.toml");
    std::fs::write(&path, sip_toml).expect("write fixture");

    let config = load_config_from(path.to_str().unwrap())
        .unwrap_or_else(|e| panic!("{} fixture should load: {}", tag, e));

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);
    config
}

#[test]
fn override_to_remote_without_endpoint_fails_closed() {
    let _env = EnvOverride::set(&[("SIP_PROVIDERS__SEARCH__MODE", "remote")]);

    // The file says `local` and is perfectly valid on its own; the environment
    // is what makes the deployment unable to serve search.
    let config = load(
        "[providers.search]\nmode = \"local\"\n",
        "override-missing-url",
    );
    assert_eq!(config.providers.search.mode, ProviderMode::Remote);

    let validation = validate_providers(&config);
    assert!(
        !validation.is_valid(),
        "an override that leaves a remote capability without an endpoint must fail"
    );
    assert!(
        validation
            .errors
            .iter()
            .any(|e| e.contains("providers.search") && e.contains("remote_url")),
        "{:?}",
        validation.errors
    );
}

#[test]
fn environment_can_supply_every_remote_dependency() {
    let _env = EnvOverride::set(&[
        ("SIP_PROVIDERS__SEARCH__MODE", "remote"),
        (
            "SIP_PROVIDERS__SEARCH__REMOTE_URL",
            "https://env-search.example.com",
        ),
        (
            "SIP_PROVIDERS__SEARCH__SECRET_REF",
            "env:SIP_SEARCH_PROVIDER_TOKEN",
        ),
        ("SIP_PROVIDERS__SEARCH__REQUIRED", "true"),
    ]);

    let config = load("[server]\nport = 8000\n", "env-supplies-all");
    let validation = validate_providers(&config);
    assert!(
        validation.is_valid(),
        "a fully specified override must validate: {:?}",
        validation.errors
    );
    // The credential stays a reference: the resolved config holds the pointer,
    // never a value, and validation does not report anything about it.
    assert_eq!(
        config
            .providers
            .search
            .secret_ref
            .as_ref()
            .map(|r| r.to_reference_string()),
        Some("env:SIP_SEARCH_PROVIDER_TOKEN".to_string())
    );
}

#[test]
fn override_that_disables_a_required_capability_fails_closed() {
    let _env = EnvOverride::set(&[("SIP_PROVIDERS__DOCUMENTS__MODE", "disabled")]);

    let config = load(
        "[providers.documents]\nmode = \"local\"\nrequired = true\n\n[database]\nurl = \"postgres://localhost/db\"\n",
        "override-disable-required",
    );
    assert_eq!(config.providers.documents.mode, ProviderMode::Disabled);
    assert!(config.providers.documents.required);

    let validation = validate_providers(&config);
    assert!(!validation.is_valid());
    assert!(
        validation
            .errors
            .iter()
            .any(|e| e.contains("providers.documents") && e.contains("required = true")),
        "{:?}",
        validation.errors
    );
}

#[test]
fn override_that_switches_ai_off_fails_a_required_local_ai_capability() {
    let _env = EnvOverride::set(&[("SIP_AI__ENABLED", "false")]);

    let config = load(
        "[ai]\nenabled = true\nprovider = \"ollama\"\n\n[ai.ollama]\nurl = \"http://localhost:11434\"\n\n[providers.ai]\nmode = \"local\"\nrequired = true\n",
        "override-ai-off",
    );
    assert!(!config.ai.enabled, "the override must win over the file");

    let validation = validate_providers(&config);
    assert!(!validation.is_valid());
    assert!(
        validation
            .errors
            .iter()
            .any(|e| e.contains("providers.ai") && e.contains("ai.enabled")),
        "{:?}",
        validation.errors
    );
}

#[test]
fn production_environment_rejects_plaintext_remote_endpoint_from_the_file() {
    // `invalid/remote-plaintext-http.toml` is accepted in `local` (see
    // tests/provider_dependency_validation.rs) and rejected once the resolved
    // environment is staging/production, because the credential travels with
    // every request.
    let _env = EnvOverride::set(&[("SIP_ENV", "production")]);

    let config = support::load_fixture_with_env("invalid/remote-plaintext-http.toml");
    assert_eq!(config.env, Environment::Production);

    let validation = validate_providers(&config);
    assert!(
        !validation.is_valid(),
        "plaintext provider endpoints must be fatal in production"
    );
    assert!(
        validation
            .errors
            .iter()
            .any(|e| e.contains("providers.search") && e.contains("http://")),
        "{:?}",
        validation.errors
    );
}

#[test]
fn production_environment_accepts_an_https_override_of_the_same_endpoint() {
    // Same file, same deployment: only the resolved endpoint changes. That is
    // the whole point of validating the resolved configuration.
    let _env = EnvOverride::set(&[
        ("SIP_ENV", "production"),
        (
            "SIP_PROVIDERS__SEARCH__REMOTE_URL",
            "https://search.example.com",
        ),
    ]);

    let config = support::load_fixture_with_env("invalid/remote-plaintext-http.toml");

    let validation = validate_providers(&config);
    assert!(
        validation.is_valid(),
        "an https endpoint must satisfy the strict-environment rule: {:?}",
        validation.errors
    );
}

#[test]
fn dependency_errors_reach_the_startup_validation_path() {
    // Startup logs and (in strict environments) aborts on `validate_config`
    // errors, so the dependency checks must be present there too — including
    // when the offending value came from the environment.
    let _env = EnvOverride::set(&[("SIP_PROVIDERS__AI__MODE", "remote")]);

    let config = load("[server]\nport = 8000\n", "startup-path");
    let overall = validate_config(&config);
    assert!(!overall.is_valid());
    assert!(
        overall
            .to_string()
            .contains("providers.ai: mode = \"remote\" requires remote_url"),
        "{}",
        overall
    );
}

#[test]
fn validation_of_overrides_never_echoes_secret_material() {
    // A credential pasted into `secret_ref` is rejected at load time (see
    // tests/secret_references.rs). Here the reference is well-formed but the
    // capability is misconfigured in another way; the error must still name
    // only keys, never the reference's value or any credential.
    let _env = EnvOverride::set(&[
        ("SIP_PROVIDERS__SEARCH__MODE", "remote"),
        (
            "SIP_PROVIDERS__SEARCH__SECRET_REF",
            "env:SIP_SEARCH_PROVIDER_TOKEN",
        ),
        ("SIP_PROVIDERS__SEARCH__REQUIRED", "true"),
    ]);

    let config = load("[server]\nport = 8000\n", "no-echo");
    let rendered = validate_providers(&config).to_string();
    assert!(
        rendered.contains("providers.search"),
        "the error should point at the capability: {}",
        rendered
    );
    assert!(
        !rendered.contains("SIP_SEARCH_PROVIDER_TOKEN"),
        "validation output must not repeat reference locators: {}",
        rendered
    );
}
