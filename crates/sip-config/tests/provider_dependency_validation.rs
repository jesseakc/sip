//! Required-dependency validation for per-capability provider selection.
//!
//! This is the fail-closed half of the provider configuration: parsing (see
//! `tests/provider_configuration.rs`) accepts a well-formed file, and
//! `validate_providers()` then decides whether each capability's *mode* has the
//! dependencies that mode implies. Every missing dependency is an error, so a
//! deployment that is routed somewhere it cannot reach never starts — see
//! `crates/sip-api/src/main.rs`.
//!
//! Coverage maps to the acceptance criteria in
//! `docs/proposals/deployment/provider-configuration.md`:
//!
//! * local-only, cloud-only and hybrid fixtures all resolve without errors;
//! * a capability that is `disabled` adds no dependency requirements, but may
//!   not be `required`;
//! * each missing-dependency shape has its own fixture under
//!   `tests/fixtures/invalid/` and fails closed with an actionable message;
//! * nothing printed by validation or diagnostics contains secret material —
//!   `secret_ref` is a reference, and the value behind it never enters the
//!   config structure.
//!
//! `tests/provider_dependency_env_overrides.rs` covers the same validation when
//! the resolved configuration comes partly from `SIP_PROVIDERS__*`
//! environment overrides.

mod support;

use sip_config::{
    load_config_from_file, redacted_config, validate_config, validate_providers, AppConfig,
    ProviderMode,
};

fn fixture_path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn load_fixture(name: &str) -> AppConfig {
    support::load_fixture(name)
}

/// Load a broken-deployment fixture: parsing must succeed (the failure we are
/// testing is a dependency failure, not a syntax failure) and validation must
/// then report the errors.
fn invalid_fixture_errors(name: &str) -> Vec<String> {
    let path = fixture_path(name);
    let config = support::load_fixture(name);
    let validation = validate_providers(&config);
    assert!(
        !validation.is_valid(),
        "{} should fail validation, it reported no errors",
        path.display()
    );
    validation.errors
}

fn assert_error_mentions(errors: &[String], capability: &str, needle: &str) {
    assert!(
        errors
            .iter()
            .any(|e| e.contains(capability) && e.contains(needle)),
        "expected an error about {} mentioning {:?}, got {:?}",
        capability,
        needle,
        errors
    );
}

// ─── The three deployment shapes must validate ──────────────────────────────

#[test]
fn local_only_fixture_satisfies_every_dependency() {
    let config = load_fixture("local-only.toml");
    let validation = validate_providers(&config);
    assert!(
        validation.is_valid(),
        "local-only deployment should have no missing dependencies: {:?}",
        validation.errors
    );
    assert!(
        !validation.has_warnings(),
        "local-only deployment should need no caveats: {:?}",
        validation.warnings
    );
    for (capability, provider) in config.providers.iter() {
        assert_eq!(provider.mode, ProviderMode::Local, "{}", capability);
    }
}

#[test]
fn cloud_only_fixture_satisfies_every_dependency() {
    let config = load_fixture("cloud-only.toml");
    let validation = validate_providers(&config);
    assert!(
        validation.is_valid(),
        "cloud-only deployment should have no missing dependencies: {:?}",
        validation.errors
    );
    // A hosted deployment needs no local database or local inference runtime,
    // so nothing about the local backends may be reported either.
    assert!(
        !validation
            .errors
            .iter()
            .chain(validation.warnings.iter())
            .any(|m| m.contains("ai.ollama.url") || m.contains("database.url")),
        "remote capabilities must not demand local backends: {:?}",
        validation
    );
}

#[test]
fn hybrid_fixture_satisfies_its_mixed_dependencies() {
    let config = load_fixture("hybrid.toml");
    let validation = validate_providers(&config);
    assert!(
        validation.is_valid(),
        "hybrid deployment should have no missing dependencies: {:?}",
        validation.errors
    );

    // `documents` is off: that is allowed (it is not required) and it adds no
    // dependency requirements — this fixture has no database and no object
    // storage at all, and still validates.
    assert_eq!(config.providers.documents.mode, ProviderMode::Disabled);
    assert!(!config.providers.documents.required);
    assert!(
        validation
            .warnings
            .iter()
            .any(|w| w.contains("documents") && w.contains("disabled")),
        "a disabled capability should be reported so it cannot be forgotten: {:?}",
        validation.warnings
    );
}

// ─── Missing dependencies fail closed ──────────────────────────────────────

#[test]
fn remote_capability_without_endpoint_fails_closed() {
    let errors = invalid_fixture_errors("invalid/missing-remote-url.toml");
    assert_error_mentions(&errors, "providers.search", "remote_url");
}

#[test]
fn required_capability_cannot_be_disabled() {
    let errors = invalid_fixture_errors("invalid/disabled-required.toml");
    assert_error_mentions(&errors, "providers.documents", "required = true");
    assert!(
        errors.iter().any(|e| e.contains("disabled")),
        "{:?}",
        errors
    );
}

#[test]
fn required_remote_capability_needs_a_secret_reference() {
    let errors = invalid_fixture_errors("invalid/remote-required-without-secret.toml");
    assert_error_mentions(&errors, "providers.ai", "secret_ref");
}

#[test]
fn required_local_capability_needs_its_local_backend() {
    let errors = invalid_fixture_errors("invalid/local-required-without-backend.toml");
    assert_error_mentions(&errors, "providers.embeddings", "ai.ollama.url");
}

#[test]
fn disabled_capability_with_leftover_routing_keys_fails_closed() {
    let errors = invalid_fixture_errors("invalid/disabled-with-routing-keys.toml");
    assert_error_mentions(&errors, "providers.documents", "ignores remote_url");
    assert_error_mentions(&errors, "providers.documents", "ignores secret_ref");
}

#[test]
fn optional_local_capability_without_backend_warns_instead_of_failing() {
    // An install that does not use local inference must not be forced to
    // configure an inference endpoint; it only becomes fatal once the operator
    // declares the capability `required`.
    let dir = std::env::temp_dir().join(format!("sip-provider-optional-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("Sip.toml");
    std::fs::write(&path, "[ai.ollama]\nurl = \"\"\n").expect("write fixture");

    let config = load_config_from_file(path.to_str().unwrap()).expect("fixture loads");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);

    let validation = validate_providers(&config);
    assert!(
        validation.is_valid(),
        "an optional local capability must not fail validation: {:?}",
        validation.errors
    );
    assert!(
        validation
            .warnings
            .iter()
            .any(|w| w.contains("providers.embeddings")),
        "{:?}",
        validation.warnings
    );
}

#[test]
fn remote_endpoint_must_have_a_scheme() {
    let dir = std::env::temp_dir().join(format!("sip-provider-scheme-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("Sip.toml");
    std::fs::write(
        &path,
        "[providers.search]\nmode = \"remote\"\nremote_url = \"search.example.com\"\n",
    )
    .expect("write fixture");

    let config = load_config_from_file(path.to_str().unwrap()).expect("fixture loads");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);

    let validation = validate_providers(&config);
    assert!(!validation.is_valid(), "a schemeless endpoint is unusable");
    assert_error_mentions(&validation.errors, "providers.search", "remote_url");
}

#[test]
fn dev_environment_accepts_plaintext_endpoint() {
    // The strict-environment half of this check is covered in
    // `tests/provider_dependency_env_overrides.rs`, which can set `SIP_ENV`
    // safely; here we pin the local/dev behaviour from the shipped fixture
    // (which has no `env` key, i.e. `local`).
    let config = load_fixture("invalid/remote-plaintext-http.toml");
    assert!(
        !config.env.is_strict(),
        "this fixture has no `env` key, so it resolves to a non-strict default"
    );
    let validation = validate_providers(&config);
    assert!(
        validation.is_valid(),
        "a local/dev deployment may talk plaintext to an internal provider: {:?}",
        validation.errors
    );
}

// ─── Fail-closed is wired into the whole config validation ─────────────────

#[test]
fn provider_dependency_errors_are_part_of_configured_validation() {
    // Startup calls `validate_config`, not `validate_providers`, so the
    // dependency errors must be part of it — otherwise a missing endpoint would
    // be silently dropped.
    let config = load_fixture("invalid/missing-remote-url.toml");
    let overall = validate_config(&config);
    assert!(!overall.is_valid());
    assert_error_mentions(&overall.errors, "providers.search", "remote_url");
    assert!(
        overall
            .to_string()
            .contains("providers.search: mode = \"remote\" requires remote_url"),
        "{}",
        overall
    );
}

// ─── No secret material in validation or diagnostics ──────────────────────

#[test]
fn validation_and_diagnostics_never_echo_secret_material() {
    // The cloud fixture points `providers.documents.secret_ref` at this file,
    // exactly as a Docker/Kubernetes secret mount would. Nothing in the
    // resolved configuration, the validation output or the diagnostics may ever
    // contain the file's *contents* — only the path it was read from.
    let secret_material = std::fs::read_to_string(fixture_path("secrets/cloud-provider-token"))
        .expect("fixture secret file")
        .trim()
        .to_string();
    assert!(
        !secret_material.is_empty(),
        "the fixture secret must be non-empty for this test to mean anything"
    );

    let config = load_fixture("cloud-only.toml");
    let validation = validate_providers(&config);
    let overall = validate_config(&config);
    let diagnostics = redacted_config(&config).to_string();

    for (label, rendered) in [
        ("provider validation", validation.to_string()),
        ("config validation", overall.to_string()),
        ("redacted diagnostics", diagnostics.clone()),
        ("provider Debug", format!("{:?}", config.providers)),
    ] {
        assert!(
            !rendered.contains(&secret_material),
            "{} leaked the secret value",
            label
        );
    }

    // ... while the reference itself stays visible, because knowing which file
    // a deployment reads its credential from is the diagnostic value.
    assert!(
        diagnostics.contains("tests/fixtures/secrets/cloud-provider-token"),
        "{}",
        diagnostics
    );
}
