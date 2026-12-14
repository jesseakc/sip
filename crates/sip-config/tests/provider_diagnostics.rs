//! Effective, redacted provider diagnostics.
//!
//! `provider_diagnostics()` is the operator-facing answer to two questions:
//! *what did this process actually resolve to, and what do I have to restart to
//! change it?* This suite covers the local-only, cloud-only and hybrid fixtures,
//! every fixture under `tests/fixtures/invalid/`, and the guarantee that neither
//! the structured report, the start-up log line, nor `/api/v1/admin/config/status` can
//! print credential material.
//!
//! Source attribution is exercised through `provider_diagnostics_with_source`,
//! which takes the environment probe as a parameter. That keeps this binary free
//! of process-global environment mutation; the real-environment path is covered
//! by `tests/provider_diagnostics_env_overrides.rs`.

mod support;

use sip_config::{
    config_status, load_config_from_file, provider_diagnostics_with_source, redacted_config,
    redacted_remote_url, validate_providers, AppConfig, ProviderDiagnostics, ProviderMode,
    ProviderSettingSource, ProvidersConfig,
};

/// Diagnostics with the environment forced to be empty, so the result depends
/// only on the fixture (and a developer's shell cannot change it).
fn diagnostics_without_env(config: &AppConfig) -> ProviderDiagnostics {
    provider_diagnostics_with_source(config, |_| false)
}

fn load_fixture(name: &str) -> AppConfig {
    support::load_fixture(name)
}

fn capability<'a>(
    diagnostics: &'a ProviderDiagnostics,
    name: &str,
) -> &'a sip_config::ProviderCapabilityDiagnostics {
    diagnostics
        .capabilities
        .iter()
        .find(|c| c.capability == name)
        .unwrap_or_else(|| panic!("{} should appear in diagnostics", name))
}

#[test]
fn local_only_reports_local_modes_and_a_valid_status() {
    let config = load_fixture("local-only.toml");
    let diagnostics = diagnostics_without_env(&config);

    let reported: Vec<&str> = diagnostics
        .capabilities
        .iter()
        .map(|c| c.capability)
        .collect();
    assert_eq!(
        reported,
        ProvidersConfig::CAPABILITIES.to_vec(),
        "diagnostics report every capability, in the documented order"
    );

    for capability in &diagnostics.capabilities {
        assert_eq!(
            capability.mode, "local",
            "{} should be local",
            capability.capability
        );
        assert!(
            capability.remote_url.is_none(),
            "{} should have no remote endpoint",
            capability.capability
        );
        assert!(
            capability.secret_ref.is_none(),
            "{} should reference no credential",
            capability.capability
        );
        assert!(
            !capability.required,
            "{} is not required",
            capability.capability
        );
    }

    assert!(diagnostics.validation.is_valid);
    assert!(diagnostics.validation.errors.is_empty());
    assert!(!diagnostics.hot_reload_supported);

    // The fixture spells `mode = "local"` out four times, but `local` *is* the
    // default, so after merging there is nothing to distinguish and nothing that
    // a restart could change. The report says so rather than inventing an entry.
    assert!(
        diagnostics.restart_requirements.is_empty(),
        "a default local-only configuration has nothing to restart for: {:?}",
        diagnostics.restart_requirements
    );
}

#[test]
fn cloud_only_reports_remote_modes_references_and_restart_requirements() {
    let config = load_fixture("cloud-only.toml");
    let diagnostics = diagnostics_without_env(&config);

    for capability in &diagnostics.capabilities {
        assert_eq!(
            capability.mode, "remote",
            "{} should be delegated to a hosted provider",
            capability.capability
        );
        assert!(
            capability.remote_url.is_some(),
            "{} should report its endpoint",
            capability.capability
        );
    }

    // The *reference* is the diagnostic value: an operator can see where the
    // credential is read from without the report ever holding the credential.
    let search = capability(&diagnostics, "search");
    assert_eq!(
        search.secret_ref.as_deref(),
        Some("env:SIP_SEARCH_PROVIDER_TOKEN")
    );
    assert_eq!(
        search.remote_url.as_deref(),
        Some("https://search.example.com")
    );

    let documents = capability(&diagnostics, "documents");
    assert_eq!(
        documents.secret_ref.as_deref(),
        Some("file:tests/fixtures/secrets/cloud-provider-token"),
        "a mounted-secret reference is reported verbatim"
    );

    // Nothing came from the environment in this test.
    for capability in &diagnostics.capabilities {
        for (key, source) in &capability.sources {
            assert_eq!(
                *source,
                ProviderSettingSource::FileOrDefault,
                "providers.{}.{} should be attributed to the file",
                capability.capability,
                key
            );
        }
    }
    assert_eq!(
        search.sources.get("mode"),
        Some(&ProviderSettingSource::FileOrDefault)
    );

    assert!(diagnostics.validation.is_valid);
    assert!(!diagnostics.hot_reload_supported);

    // Every key the deployment relies on is a restart requirement, with the
    // effective (redacted) value and where it came from.
    let requirement = |key: &str| {
        diagnostics
            .restart_requirements
            .iter()
            .find(|r| r.key == key)
            .unwrap_or_else(|| panic!("{} should be a restart requirement", key))
    };
    assert_eq!(requirement("providers.search.mode").value, "remote");
    assert_eq!(
        requirement("providers.search.remote_url").value,
        "https://search.example.com"
    );
    assert_eq!(
        requirement("providers.documents.secret_ref").value,
        "file:tests/fixtures/secrets/cloud-provider-token"
    );
    assert_eq!(
        requirement("providers.ai.required").value,
        "true",
        "`required = true` changes start-up behaviour, so it needs a restart too"
    );
    for requirement in &diagnostics.restart_requirements {
        assert_eq!(requirement.source, ProviderSettingSource::FileOrDefault);
    }
}

#[test]
fn hybrid_reports_a_mixed_deployment() {
    let config = load_fixture("hybrid.toml");
    let diagnostics = diagnostics_without_env(&config);

    assert_eq!(capability(&diagnostics, "ai").mode, "local");
    assert!(capability(&diagnostics, "ai").required);
    assert_eq!(capability(&diagnostics, "embeddings").mode, "local");
    assert_eq!(capability(&diagnostics, "search").mode, "remote");
    assert!(capability(&diagnostics, "search").required);
    assert_eq!(capability(&diagnostics, "documents").mode, "disabled");

    assert!(diagnostics.validation.is_valid);

    let keys: Vec<&str> = diagnostics
        .restart_requirements
        .iter()
        .map(|r| r.key.as_str())
        .collect();
    assert!(keys.contains(&"providers.ai.required"));
    assert!(keys.contains(&"providers.search.mode"));
    assert!(
        !keys.contains(&"providers.embeddings.mode"),
        "an explicit `mode = \"local\"` is indistinguishable from the default: {:?}",
        keys
    );
}

#[test]
fn environment_overrides_are_attributed_and_require_a_restart() {
    let config = load_fixture("local-only.toml");

    // Pretend `SIP_PROVIDERS__SEARCH__MODE` is the only override present. The
    // value is still `local` here; what matters is that the report says the
    // setting came from the environment, which is what makes a restart — not a
    // file edit — necessary to change it.
    let diagnostics =
        provider_diagnostics_with_source(&config, |name| name == "SIP_PROVIDERS__SEARCH__MODE");

    let search = capability(&diagnostics, "search");
    assert_eq!(
        search.sources.get("mode"),
        Some(&ProviderSettingSource::Environment)
    );
    assert_eq!(
        search.sources.get("remote_url"),
        Some(&ProviderSettingSource::FileOrDefault),
        "keys without an override keep their file/default attribution"
    );

    let requirement = diagnostics
        .restart_requirements
        .iter()
        .find(|r| r.key == "providers.search.mode")
        .expect("an environment override always needs a restart to change");
    assert_eq!(requirement.source, ProviderSettingSource::Environment);
}

#[test]
fn listener_and_tls_environment_overrides_are_attributed_to_the_environment() {
    let config = load_fixture("local-only.toml");
    let diagnostics = provider_diagnostics_with_source(&config, |name| {
        matches!(
            name,
            "SIP_SERVER__HOST" | "SIP_SERVER__PORT" | "SIP_SECURITY__REQUIRE_HTTPS"
        )
    });

    let expected = [
        ("server.host", config.server.host.clone()),
        ("server.port", config.server.port.to_string()),
        ("security.require_https", "false".to_string()),
    ];
    for (key, value) in expected {
        let requirement = diagnostics
            .restart_requirements
            .iter()
            .find(|r| r.key == key)
            .unwrap_or_else(|| panic!("{} should be a restart requirement when set in env", key));
        assert_eq!(
            requirement.source,
            ProviderSettingSource::Environment,
            "{}",
            key
        );
        assert_eq!(requirement.value, value, "{}", key);
    }

    let none = provider_diagnostics_with_source(&config, |_| false);
    assert!(
        !none.restart_requirements.iter().any(|r| {
            r.key == "server.host" || r.key == "server.port" || r.key == "security.require_https"
        }),
        "default listener/TLS values are omitted when no env var sets them: {:?}",
        none.restart_requirements
    );
}

#[test]
fn remote_url_userinfo_path_and_query_are_redacted() {
    // A URL can smuggle a credential in its userinfo, in a path segment (signed
    // tokens, embedded API keys, webhook ids) or in a query parameter. The
    // literals here are placeholders that read as placeholders: this test
    // asserts *where* redaction cuts, not what a real credential looks like.
    assert_eq!(
        redacted_remote_url("https://placeholder-userinfo@search.example.com/v1?page=2"),
        "https://[REDACTED]@search.example.com[REDACTED]"
    );
    assert_eq!(
        redacted_remote_url("https://search.example.com/v1"),
        "https://search.example.com[REDACTED]",
        "the path is not echoed: a path segment is a common token carrier"
    );
    assert_eq!(
        redacted_remote_url("https://search.example.com/v1/placeholder-path-token"),
        "https://search.example.com[REDACTED]"
    );
    assert_eq!(
        redacted_remote_url("https://search.example.com#placeholder-fragment"),
        "https://search.example.com[REDACTED]",
        "a fragment can carry a token too"
    );
    assert_eq!(
        redacted_remote_url("http://localhost:8000"),
        "http://localhost:8000",
        "a bare origin has nothing to redact and stays useful"
    );

    let dir = std::env::temp_dir().join(format!("sip-provider-diag-url-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("Sip.toml");
    std::fs::write(
        &path,
        "[providers.search]\nmode = \"remote\"\n\
         remote_url = \"https://placeholder-userinfo@search.example.com/v1/placeholder-path-token?page=2\"\n\
         secret_ref = \"env:SIP_SEARCH_PROVIDER_TOKEN\"\n",
    )
    .expect("write fixture");

    let config = load_config_from_file(path.to_str().unwrap()).expect("config loads");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);

    let diagnostics = diagnostics_without_env(&config);
    let status = serde_json::to_value(config_status(&config)).expect("status serializes");
    let status_json = status.to_string();
    let redacted_config_json = redacted_config(&config)["providers"].to_string();
    for leaked in ["placeholder-userinfo", "page=2", "placeholder-path-token"] {
        assert!(
            !diagnostics.to_json().to_string().contains(leaked),
            "remote_url part `{}` must not reach diagnostics: {}",
            leaked,
            diagnostics.to_json()
        );
        assert!(!diagnostics.log_line().contains(leaked));
        assert!(!diagnostics.render().contains(leaked));
        assert!(
            !status_json.contains(leaked),
            "`{}` must not reach /api/v1/admin/config/status",
            leaked
        );
        assert!(
            !redacted_config_json.contains(leaked),
            "`{}` must not reach the redacted config view",
            leaked
        );
    }
    assert_eq!(
        capability(&diagnostics, "search").remote_url.as_deref(),
        Some("https://[REDACTED]@search.example.com[REDACTED]"),
        "the host survives, which is what a routing question needs"
    );
}

#[test]
fn log_line_states_the_restart_surface_for_the_hybrid_fixture() {
    // The start-up log line is the operator's first answer to "what needs a
    // restart to change?". This test pins it to the example documented in
    // `docs/deployment/providers.md#restart-requirements`, so the page cannot
    // drift from the implementation.
    let config = load_fixture("hybrid.toml");
    let line = diagnostics_without_env(&config).log_line();
    assert_eq!(
        line,
        "provider configuration (effective, redacted): \
         ai=local[required], embeddings=local, \
         search=remote(https://search.example.com)[required] \
         secret_ref=env:SIP_SEARCH_PROVIDER_TOKEN, documents=disabled; \
         validation=ok; hot_reload=false; \
         restart required to change: providers.ai.required, \
         providers.search.mode, providers.search.remote_url, \
         providers.search.secret_ref, providers.search.required, \
         providers.documents.mode"
    );
    assert!(
        !line.contains("placeholder"),
        "no placeholder material in the log line: {}",
        line
    );
}

/// Every fixture in the crate, valid or not: the report must be secret-free for
/// all of them.
fn all_fixtures() -> Vec<&'static str> {
    vec![
        "tests/fixtures/local-only.toml",
        "tests/fixtures/cloud-only.toml",
        "tests/fixtures/hybrid.toml",
        "tests/fixtures/invalid/disabled-required.toml",
        "tests/fixtures/invalid/disabled-with-routing-keys.toml",
        "tests/fixtures/invalid/local-required-without-backend.toml",
        "tests/fixtures/invalid/missing-remote-url.toml",
        "tests/fixtures/invalid/remote-plaintext-http.toml",
        "tests/fixtures/invalid/remote-required-without-secret.toml",
    ]
}

/// Credential values that the fixtures themselves point at.
///
/// The fixtures only ever carry *references* (`env:NAME` / `file:/path`), never
/// credential material. For `file:` references the value lives in the mounted
/// file next to the fixture, so this walks every fixture, resolves each `file:`
/// secret reference, and returns the contents it would reveal. That makes the
/// conformance denylist derive from the fixtures instead of being a hard-coded
/// copy that can silently drift out of sync. `env:` references have no value in
/// the fixture by design; the real-environment counterpart is exercised by
/// `tests/provider_diagnostics_env_overrides.rs`.
fn secret_denylist_from_fixtures() -> Vec<String> {
    let mut denylist = Vec::new();
    for fixture in all_fixtures() {
        let text = std::fs::read_to_string(fixture)
            .map(|raw| support::expand_refs(&raw))
            .unwrap_or_else(|e| panic!("{} should be readable: {}", fixture, e));
        for line in text.lines() {
            let Some((_, rest)) = line.split_once("secret_ref") else {
                continue;
            };
            let Some((_, value)) = rest.split_once('=') else {
                continue;
            };
            let value = value.trim().trim_matches('"');
            let Some(path) = value.strip_prefix("file:") else {
                continue;
            };
            let secret = std::fs::read_to_string(path)
                .unwrap_or_else(|e| panic!("{} should resolve {}: {}", fixture, path, e))
                .trim()
                .to_string();
            assert!(
                !secret.is_empty(),
                "{} resolves {} to an empty credential",
                fixture,
                path
            );
            denylist.push(secret);
        }
    }
    denylist
}

#[test]
fn no_secret_material_in_diagnostics_or_status_for_any_fixture() {
    // The denylist is the set of credential values the fixtures themselves
    // reference through `file:` secret mounts. None of them may appear in
    // anything printable, for any fixture.
    let denylist = secret_denylist_from_fixtures();
    assert!(
        !denylist.is_empty(),
        "the fixtures must reference at least one mounted credential to scan for"
    );

    for fixture in all_fixtures() {
        let config = support::load_fixture(fixture);
        let diagnostics = diagnostics_without_env(&config);
        let status = config_status(&config);

        let rendered_status = serde_json::to_string(&status).expect("config status serializes");

        for (label, rendered) in [
            ("diagnostics JSON", diagnostics.to_json().to_string()),
            ("diagnostics log line", diagnostics.log_line()),
            ("diagnostics render()", diagnostics.render()),
            ("config status", rendered_status),
            (
                "provider validation",
                validate_providers(&config).to_string(),
            ),
        ] {
            for secret in &denylist {
                assert!(
                    !rendered.contains(secret),
                    "{} leaked the credential value for {}: {}",
                    label,
                    fixture,
                    rendered
                );
            }
        }
    }
}

#[test]
fn log_line_reports_modes_and_validation_for_every_fixture() {
    // The start-up log is the runtime form of the redacted report: it must name
    // every selected capability/mode pair and the validation outcome, for the
    // local-only, cloud-only, hybrid and invalid fixtures alike — and it must
    // never print a credential value referenced by those fixtures.
    let denylist = secret_denylist_from_fixtures();

    for fixture in all_fixtures() {
        let config = support::load_fixture(fixture);
        let diagnostics = diagnostics_without_env(&config);
        let line = diagnostics.log_line();

        assert!(
            line.starts_with("provider configuration (effective, redacted):"),
            "{} log line should be the redacted diagnostics summary: {}",
            fixture,
            line
        );
        for capability in &diagnostics.capabilities {
            let pair = format!("{}={}", capability.capability, capability.mode);
            assert!(
                line.contains(&pair),
                "{} log line should report selected mode {}: {}",
                fixture,
                pair,
                line
            );
        }
        assert!(
            line.contains("validation=ok") || line.contains("validation=failed"),
            "{} log line should report validation status: {}",
            fixture,
            line
        );
        assert!(
            line.contains("restart required to change:"),
            "{} log line should report the restart surface: {}",
            fixture,
            line
        );
        for secret in &denylist {
            assert!(
                !line.contains(secret),
                "{} log line leaked the credential value: {}",
                fixture,
                line
            );
        }
    }
}

#[test]
fn diagnostics_keep_the_reference_that_identifies_the_credential() {
    // Redaction must remove the value, not the pointer: knowing that a
    // deployment reads `env:SIP_SEARCH_PROVIDER_TOKEN` is the whole point.
    let config = load_fixture("cloud-only.toml");
    let diagnostics = diagnostics_without_env(&config);

    let json = diagnostics.to_json().to_string();
    assert!(json.contains("env:SIP_SEARCH_PROVIDER_TOKEN"));
    assert!(json.contains("file:tests/fixtures/secrets/cloud-provider-token"));
    assert!(!json.contains("fixture-cloud-provider-token-value"));
}

#[test]
fn config_status_exposes_the_effective_provider_report() {
    // `config_status` reports the real process environment; keep a developer's
    // exported `SIP_*` overrides out of this fixture-based assertion.
    support::clear_ambient_sip_env();
    let config = load_fixture("hybrid.toml");
    let status = serde_json::to_value(config_status(&config)).expect("status serializes");

    let providers = &status["providers"];
    assert!(
        providers.is_object(),
        "status should carry a providers report"
    );

    let capabilities = providers["capabilities"]
        .as_array()
        .expect("capabilities is an array");
    assert_eq!(capabilities.len(), ProvidersConfig::CAPABILITIES.len());

    let search = capabilities
        .iter()
        .find(|c| c["capability"] == "search")
        .expect("search is reported");
    assert_eq!(search["mode"], "remote");
    assert_eq!(search["required"], true);
    assert_eq!(search["remote_url"], "https://search.example.com");
    assert_eq!(search["secret_ref"], "env:SIP_SEARCH_PROVIDER_TOKEN");
    assert_eq!(search["sources"]["mode"], "file-or-default");

    assert!(providers["validation"]["is_valid"].is_boolean());
    assert!(providers["validation"]["errors"].is_array());
    assert!(providers["hot_reload_supported"].is_boolean());
    assert_eq!(providers["hot_reload_supported"], false);
    assert!(
        providers["restart_requirements"].is_array(),
        "restart requirements are part of the report, not just the docs"
    );
    assert!(!providers["restart_requirements"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn render_documents_restart_requirements() {
    let config = load_fixture("cloud-only.toml");
    let rendered = diagnostics_without_env(&config).render();

    assert!(rendered.contains("Restart requirements"));
    assert!(rendered.contains("providers.search.mode = remote"));
    assert!(rendered.contains("source: file-or-default"));
    assert!(rendered.contains("hot reload supported: false"));
}

#[test]
fn modes_are_reported_with_their_configured_spelling() {
    // Guard against a `Display` regression making `remote` read as `Remote`:
    // operators grep these strings.
    let config = load_fixture("hybrid.toml");
    let diagnostics = diagnostics_without_env(&config);
    for capability in &diagnostics.capabilities {
        assert!(
            ["local", "remote", "disabled"].contains(&capability.mode.as_str()),
            "unexpected rendering for {}: {}",
            capability.capability,
            capability.mode
        );
    }
    assert_eq!(ProviderMode::Remote.to_string(), "remote");
}
