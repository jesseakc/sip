//! Environment overrides for per-capability provider selection.
//!
//! The documented mapping is `SIP_PROVIDERS__<CAPABILITY>__<KEY>`, for example
//! `SIP_PROVIDERS__SEARCH__MODE=remote`. Precedence is
//! compiled-in defaults → `Sip.toml` → environment, so an override always wins
//! over the file. Unknown capabilities, unknown keys, modes outside
//! `local | remote | disabled` and non-boolean values for `required` are load
//! errors rather than silent downgrades.
//!
//! This file is its own integration-test binary on purpose: environment
//! variables are process-global, so keeping these tests in a process of their
//! own stops them from leaking into the parsing suite. Within the binary the
//! [`EnvOverride`] guard serialises them anyway.

mod support;

use sip_config::{load_config_from, AppConfig, ProviderMode, ProvidersConfig};

static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Sets `SIP_*` variables for the duration of a test and removes them again on
/// drop, so a failing assertion cannot corrupt the next test.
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
/// second) and return either the config or the rendered error.
fn load(sip_toml: &str, tag: &str) -> Result<AppConfig, String> {
    let dir = std::env::temp_dir().join(format!("sip-provider-env-{}-{}", tag, std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("Sip.toml");
    std::fs::write(&path, sip_toml).expect("write fixture");

    let result = load_config_from(path.to_str().unwrap()).map_err(|e| e.to_string());

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);
    result
}

#[test]
fn environment_overrides_replace_toml_values() {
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
        ("SIP_PROVIDERS__DOCUMENTS__MODE", "disabled"),
    ]);

    // The file says "everything local"; the environment says otherwise.
    let config = load(
        r#"
        [providers.search]
        mode = "local"
        remote_url = "https://file-search.example.com"

        [providers.documents]
        mode = "local"
        "#,
        "replace",
    )
    .expect("environment overrides load");

    assert_eq!(config.providers.search.mode, ProviderMode::Remote);
    assert_eq!(
        config.providers.search.remote_url.as_deref(),
        Some("https://env-search.example.com"),
        "an override must replace the file value, not be ignored"
    );
    assert_eq!(
        config
            .providers
            .search
            .secret_ref
            .as_ref()
            .map(|r| r.to_reference_string()),
        Some("env:SIP_SEARCH_PROVIDER_TOKEN".to_string())
    );
    assert_eq!(config.providers.documents.mode, ProviderMode::Disabled);
    // Capabilities nobody overrode keep their file/default value.
    assert_eq!(config.providers.ai.mode, ProviderMode::Local);
    assert_eq!(config.providers.embeddings.mode, ProviderMode::Local);
}

#[test]
fn environment_overrides_supply_missing_provider_table() {
    let _env = EnvOverride::set(&[
        ("SIP_PROVIDERS__AI__MODE", "remote"),
        ("SIP_PROVIDERS__AI__REMOTE_URL", "https://ai.example.com/v1"),
    ]);

    // No [providers] table in the file at all: environment alone selects remote.
    let config = load("[server]\nport = 8000\n", "no-table").expect("env-only providers load");

    assert_eq!(config.providers.ai.mode, ProviderMode::Remote);
    assert_eq!(
        config.providers.ai.remote_url.as_deref(),
        Some("https://ai.example.com/v1")
    );
    assert_eq!(config.providers.search.mode, ProviderMode::Local);
}

#[test]
fn environment_overrides_may_mix_local_remote_and_disabled() {
    let _env = EnvOverride::set(&[
        ("SIP_PROVIDERS__AI__MODE", "local"),
        ("SIP_PROVIDERS__SEARCH__MODE", "remote"),
        (
            "SIP_PROVIDERS__SEARCH__REMOTE_URL",
            "https://search.example.com",
        ),
        ("SIP_PROVIDERS__SEARCH__REQUIRED", "true"),
        ("SIP_PROVIDERS__DOCUMENTS__MODE", "disabled"),
    ]);

    let config = load("", "mixed").expect("mixed selection loads");
    let providers = &config.providers;

    assert_eq!(providers.ai.mode, ProviderMode::Local);
    assert_eq!(providers.embeddings.mode, ProviderMode::Local);
    assert_eq!(providers.search.mode, ProviderMode::Remote);
    assert!(
        providers.search.required,
        "a boolean override must be parsed, not silently dropped"
    );
    assert_eq!(providers.documents.mode, ProviderMode::Disabled);
}

#[test]
fn invalid_override_mode_fails_closed() {
    let _env = EnvOverride::set(&[("SIP_PROVIDERS__AI__MODE", "cloud")]);

    let err = load("[providers.ai]\nmode = \"local\"\n", "bad-mode").expect_err(
        "an override with an unknown mode must be rejected, not ignored in favour of the file",
    );
    assert!(
        err.contains("cloud"),
        "the error should name the rejected value, got: {}",
        err
    );
}

#[test]
fn invalid_override_boolean_fails_closed() {
    let _env = EnvOverride::set(&[("SIP_PROVIDERS__SEARCH__REQUIRED", "maybe")]);

    // `required` is a boolean. Coercing "maybe" to false would quietly turn a
    // required capability into an optional one, so it must be a load error.
    let err =
        load("", "bad-bool").expect_err("a non-boolean override of `required` must be rejected");
    assert!(
        err.to_lowercase().contains("required"),
        "the error should name the rejected key, got: {}",
        err
    );
}

#[test]
fn unknown_capability_override_fails_closed() {
    let _env = EnvOverride::set(&[("SIP_PROVIDERS__VIDEO_TRANSCODING__MODE", "local")]);

    let err = load("", "unknown-capability")
        .expect_err("an override naming an unknown capability must be rejected");
    assert!(
        err.contains("video_transcoding"),
        "the error should name the unknown capability, got: {}",
        err
    );
}

/// The documented mapping and the implemented mapping must be the same thing.
///
/// `docs/deployment/providers.md` and `Sip.toml` are what operators read, and
/// they are hand-written, so they can drift from [`ProvidersConfig`]. This test
/// pins both directions: every capability has a documented override name, and
/// every `SIP_PROVIDERS__*` variable named in the docs or the shipped config
/// template is one the loader actually accepts. Advertising an override that
/// fails closed at startup is the exact failure mode this feature exists to
/// prevent, so it should not be possible to introduce it through a typo in the
/// docs.
#[test]
fn documented_environment_variables_match_the_implementation() {
    // `SIP_PROVIDERS__<CAPABILITY>__<KEY>` families the docs mention on purpose,
    // in the paragraphs explaining that they are load errors.
    const DOCUMENTED_COUNTER_EXAMPLES: [(&str, &str); 2] =
        [("video_transcoding", "mode"), ("search", "modee")];

    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let sources = ["docs/deployment/providers.md", "Sip.toml"].map(|relative| {
        let path = format!("{}/{}", root, relative);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{} must be readable: {}", path, e));
        (relative, text)
    });

    for (relative, text) in &sources {
        // The reference page must cover every capability; `Sip.toml` is a
        // template and only needs the examples it does show to be correct.
        if relative.ends_with(".md") {
            for capability in ProvidersConfig::CAPABILITIES {
                let prefix = format!(
                    "{}__{}__",
                    ProvidersConfig::ENV_PREFIX,
                    capability.to_uppercase()
                );
                assert!(
                    text.contains(&prefix),
                    "{} never mentions the `{}` capability (expected a `{}…` override)",
                    relative,
                    capability,
                    prefix
                );
            }
        }

        for token in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            let Some(rest) = token.strip_prefix("SIP_PROVIDERS__") else {
                continue;
            };
            let parts: Vec<&str> = rest.split("__").filter(|p| !p.is_empty()).collect();
            // Placeholders such as `SIP_PROVIDERS__*` and the
            // `SIP_PROVIDERS__<CAPABILITY>__<KEY>` template carry no capability
            // and key, so there is nothing to validate.
            if parts.len() < 2 {
                continue;
            }
            let (capability, key) = (parts[0].to_lowercase(), parts[1].to_lowercase());
            let documented = DOCUMENTED_COUNTER_EXAMPLES
                .iter()
                .any(|(c, k)| *c == capability && *k == key);
            if documented {
                // The doc calls these invalid; the loader agrees, which is why
                // they are the counter-examples.
                assert!(
                    ProvidersConfig::env_var_name(&capability, &key).is_none(),
                    "{}: {} is used as a rejected example but the loader accepts it",
                    relative,
                    token
                );
                continue;
            }
            assert!(
                ProvidersConfig::env_var_name(&capability, &key).is_some(),
                "{} documents {}, which the loader rejects as an unknown field",
                relative,
                token
            );
        }
    }
}

#[test]
fn unknown_key_override_fails_closed() {
    let _env = EnvOverride::set(&[("SIP_PROVIDERS__SEARCH__MODEE", "remote")]);

    // `modee` is not a provider key: accepting it would leave `mode` at
    // `local` while the operator believes search is hosted.
    let err = load("", "unknown-key")
        .expect_err("an unknown provider key coming from the environment must be rejected");
    assert!(
        err.contains("modee"),
        "the error should name the unknown key, got: {}",
        err
    );
}
