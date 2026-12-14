//! Fixture-driven coverage for per-capability provider selection.
//!
//! The three fixtures are the acceptance cases from
//! `docs/proposals/deployment/provider-configuration.md`: local-only, cloud-only
//! and hybrid. This suite covers *parsing* — the shape of the config that comes
//! out of each deployment style. `secret_ref` values load as validated
//! [`sip_config::SecretReference`]s (see `tests/secret_references.rs` for syntax
//! and redaction); dependency validation and secret resolution are later slices
//! (see `docs/deployment/providers.md`).

mod support;

use sip_config::{load_config_from_file, AppConfig, ProviderMode, SecretReferenceScheme};

fn fixture(name: &str) -> AppConfig {
    support::load_fixture(name)
}

#[test]
fn local_only_fixture_parses_every_capability_as_local() {
    let config = fixture("local-only.toml");
    for (capability, provider) in config.providers.iter() {
        assert_eq!(
            provider.mode,
            ProviderMode::Local,
            "{} should be local",
            capability
        );
        assert!(
            provider.remote_url.is_none(),
            "{} should declare no remote endpoint",
            capability
        );
        assert!(
            provider.secret_ref.is_none(),
            "{} should declare no secret reference",
            capability
        );
        assert!(!provider.required, "{} should not be required", capability);
    }
}

#[test]
fn cloud_only_fixture_parses_every_capability_as_remote() {
    let config = fixture("cloud-only.toml");
    for (capability, provider) in config.providers.iter() {
        assert_eq!(
            provider.mode,
            ProviderMode::Remote,
            "{} should be remote",
            capability
        );
        assert!(
            provider
                .remote_url
                .as_deref()
                .is_some_and(|url| url.starts_with("https://")),
            "{} should declare an https endpoint, got {:?}",
            capability,
            provider.remote_url
        );
        // Only references are ever written to a TOML file, never values.
        assert!(
            provider.secret_ref.as_ref().is_some_and(|r| {
                matches!(
                    r.scheme(),
                    SecretReferenceScheme::Environment | SecretReferenceScheme::File
                )
            }),
            "{} should declare an env:/file: reference, got {:?}",
            capability,
            provider.secret_ref
        );
    }
    assert!(
        config.providers.ai.required,
        "ai is required in this fixture"
    );
    assert_eq!(
        config
            .providers
            .documents
            .secret_ref
            .as_ref()
            .map(|r| r.to_reference_string()),
        Some("file:tests/fixtures/secrets/cloud-provider-token".to_string()),
        "a mounted secret is referenced by path, not inlined"
    );
}

#[test]
fn hybrid_fixture_mixes_local_remote_and_disabled() {
    let config = fixture("hybrid.toml");
    let providers = &config.providers;

    assert_eq!(providers.ai.mode, ProviderMode::Local);
    assert!(providers.ai.required);

    assert_eq!(providers.embeddings.mode, ProviderMode::Local);
    assert!(providers.embeddings.remote_url.is_none());

    assert_eq!(providers.search.mode, ProviderMode::Remote);
    assert_eq!(
        providers.search.remote_url.as_deref(),
        Some("https://search.example.com")
    );
    assert_eq!(
        providers
            .search
            .secret_ref
            .as_ref()
            .map(|r| r.to_reference_string()),
        Some("env:SIP_SEARCH_PROVIDER_TOKEN".to_string())
    );
    assert!(providers.search.required);

    assert_eq!(providers.documents.mode, ProviderMode::Disabled);
    assert!(!providers.documents.required);
}

#[test]
fn missing_providers_table_defaults_to_local() {
    // `[providers]` is optional: an existing single-node `Sip.toml` predating
    // this feature must keep loading and keep every capability local.
    let dir = std::env::temp_dir().join(format!("sip-provider-default-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("no-providers.toml");
    std::fs::write(&path, "[server]\nport = 8000\n").expect("write fixture");

    let config =
        load_config_from_file(path.to_str().unwrap()).expect("config without providers loads");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);

    for (capability, provider) in config.providers.iter() {
        assert_eq!(
            provider.mode,
            ProviderMode::Local,
            "{} should default to local",
            capability
        );
        assert!(!provider.required, "{} should not be required", capability);
    }
    assert_eq!(config.providers.iter().count(), 4);
}

#[test]
fn misspelled_provider_key_is_a_load_error_not_a_silent_local_default() {
    // A typo must not silently downgrade a capability to `local`: in a
    // fail-closed design that would start a deployment that believes it is
    // talking to a hosted provider.
    let dir = std::env::temp_dir().join(format!("sip-provider-typo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("typo.toml");
    std::fs::write(
        &path,
        "[providers.search]\nmodee = \"remote\"\nremote_url = \"https://search.example.com\"\n",
    )
    .expect("write fixture");

    let result = load_config_from_file(path.to_str().unwrap());
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);

    let err = result.expect_err("unknown provider key must be rejected");
    let message = err.to_string();
    assert!(message.contains("modee"), "{}", message);
}

#[test]
fn unknown_capability_and_bad_mode_are_load_errors() {
    let dir = std::env::temp_dir().join(format!("sip-provider-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");

    // Unknown capability table.
    let unknown = dir.join("unknown-capability.toml");
    std::fs::write(
        &unknown,
        "[providers.video_transcoding]\nmode = \"local\"\n",
    )
    .expect("write fixture");
    let err = load_config_from_file(unknown.to_str().unwrap())
        .expect_err("unknown capability must be rejected");
    let _ = std::fs::remove_file(&unknown);
    assert!(err.to_string().contains("video_transcoding"), "{}", err);

    // Mode outside local/remote/disabled.
    let bad_mode = dir.join("bad-mode.toml");
    std::fs::write(&bad_mode, "[providers.ai]\nmode = \"cloud\"\n").expect("write fixture");
    let err = load_config_from_file(bad_mode.to_str().unwrap())
        .expect_err("unknown mode must be rejected");
    let _ = std::fs::remove_file(&bad_mode);
    let _ = std::fs::remove_dir(&dir);
    assert!(err.to_string().contains("cloud"), "{}", err);
}

#[test]
fn shipped_sip_toml_still_loads() {
    // The repository's own Sip.toml must stay compatible: it declares no
    // active [providers] table, only commented examples.
    let repo_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf();
    let sip_toml = repo_root.join("Sip.toml");
    if !sip_toml.exists() {
        return;
    }
    let config = load_config_from_file(sip_toml.to_str().unwrap()).expect("Sip.toml loads");
    for (capability, provider) in config.providers.iter() {
        assert_eq!(
            provider.mode,
            ProviderMode::Local,
            "{} should default to local when unspecified",
            capability
        );
    }
}
