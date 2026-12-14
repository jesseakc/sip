//! Diagnostics for the *real* environment.
//!
//! `tests/provider_diagnostics.rs` proves attribution logic with an injected
//! environment probe. This binary closes the last gap — that the production
//! helper `provider_diagnostics()` actually reads `SIP_PROVIDERS__*` from the
//! process environment and marks those keys as `environment` sourced — and
//! checks the start-up log line for that configuration.
//!
//! It is its own test binary because environment variables are process-global;
//! `EnvOverride` sets them under a lock and removes them on drop so a failing
//! assertion cannot leak into the next test.

mod support;

use sip_config::{load_config_from, provider_diagnostics, AppConfig, ProviderSettingSource};

static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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

fn load(sip_toml: &str, tag: &str) -> AppConfig {
    let dir = std::env::temp_dir().join(format!(
        "sip-provider-diag-env-{}-{}",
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
fn overridden_keys_are_reported_as_environment_sourced() {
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
    ]);

    // The file declares nothing about search; every value it reports came from
    // the environment.
    let config = load("[server]\nport = 8000\n", "env-sourced");
    let diagnostics = provider_diagnostics(&config);

    let search = diagnostics
        .capabilities
        .iter()
        .find(|c| c.capability == "search")
        .expect("search is reported");

    assert_eq!(search.mode, "remote");
    for key in ["mode", "remote_url", "secret_ref"] {
        assert_eq!(
            search.sources.get(key),
            Some(&ProviderSettingSource::Environment),
            "providers.search.{} should be attributed to the environment",
            key
        );
    }
    assert_eq!(
        search.sources.get("required"),
        Some(&ProviderSettingSource::FileOrDefault),
        "an untouched key keeps the file/default attribution"
    );

    assert!(
        diagnostics
            .restart_requirements
            .iter()
            .any(|r| r.key == "providers.search.mode"
                && r.source == ProviderSettingSource::Environment),
        "an environment override needs a restart to change: {:?}",
        diagnostics.restart_requirements
    );

    // The start-up log line is the same redacted data, in one line.
    let line = diagnostics.log_line();
    assert!(line.contains("search=remote(https://env-search.example.com)"));
    assert!(line.contains("providers.search.mode"));
    assert!(
        line.contains("hot_reload=false"),
        "the log states that no hot reload exists: {}",
        line
    );
}

#[test]
fn log_line_never_prints_an_environment_credential_value() {
    // A value that would be the credential if resolution existed. The report
    // only ever names the variable, never reads it. The values here are
    // placeholders, chosen so nothing in this file resembles a real secret.
    let _env = EnvOverride::set(&[
        ("SIP_PROVIDERS__SEARCH__MODE", "remote"),
        (
            "SIP_PROVIDERS__SEARCH__REMOTE_URL",
            "https://placeholder-userinfo@env-search.example.com",
        ),
        (
            "SIP_PROVIDERS__SEARCH__SECRET_REF",
            "env:SIP_SEARCH_PROVIDER_REFERENCE",
        ),
        (
            "SIP_SEARCH_PROVIDER_REFERENCE",
            "placeholder-value-for-redaction-test",
        ),
    ]);

    let config = load("[server]\nport = 8000\n", "env-no-secrets");
    let diagnostics = provider_diagnostics(&config);

    let rendered = [
        diagnostics.to_json().to_string(),
        diagnostics.log_line(),
        diagnostics.render(),
    ];
    for output in &rendered {
        assert!(
            !output.contains("placeholder-value-for-redaction-test"),
            "the referenced value must never be printed: {}",
            output
        );
        assert!(
            !output.contains("placeholder-userinfo"),
            "URL userinfo must be redacted: {}",
            output
        );
    }
    assert!(diagnostics
        .log_line()
        .contains("env:SIP_SEARCH_PROVIDER_REFERENCE"));
}
