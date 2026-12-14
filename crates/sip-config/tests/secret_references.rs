//! Secret references: syntax validation and redaction.
//!
//! A `secret_ref` names *where* a credential lives — `env:NAME` or
//! `file:/path` — and never contains the credential itself. These tests are
//! written from the operator's point of view:
//!
//! 1. a well-formed reference loads and keeps its spelling;
//! 2. a malformed reference (which, in practice, is usually a pasted
//!    credential) is a load error;
//! 3. that load error, and every formatting path a credential could reach
//!    (`Debug`, `Display`, serde, `redacted_config`, the admin status view),
//!    never contains the rejected value.
//!
//! The "secret material" used below is an obviously fake token; the assertions
//! are exact-substring checks, so any leak fails the test.

use sip_config::{
    config_status, load_config_from_file, redacted_config, resolve_provider_secrets,
    validate_config, AppConfig, ProviderMode, SecretReference, SecretReferenceScheme, SecretValue,
};

/// A fake credential that must never appear in any formatted output.
const SECRET_MATERIAL: &str = "sk-live-9f3c1a7d2b6e4f80-THIS-IS-THE-TOKEN";

fn load_from_str(contents: &str, name: &str) -> Result<AppConfig, String> {
    let dir = std::env::temp_dir().join(format!("sip-secret-ref-{}-{}", std::process::id(), name));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("Sip.toml");
    std::fs::write(&path, contents).expect("write fixture");
    let result = load_config_from_file(path.to_str().unwrap()).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);
    result
}

#[test]
fn environment_reference_is_parsed_and_round_trips() {
    let reference = SecretReference::parse("env:SIP_SEARCH_PROVIDER_TOKEN").expect("valid");
    assert_eq!(reference.scheme(), SecretReferenceScheme::Environment);
    assert_eq!(reference.locator(), "SIP_SEARCH_PROVIDER_TOKEN");
    assert_eq!(reference.to_string(), "env:SIP_SEARCH_PROVIDER_TOKEN");
    // `Debug` shows the reference, because that is the diagnostic value.
    assert_eq!(
        format!("{:?}", reference),
        r#"Environment { name: "SIP_SEARCH_PROVIDER_TOKEN" }"#
    );
    // Serialization keeps the operator's spelling, so a round-trip is stable.
    let json = serde_json::to_string(&reference).expect("serializes");
    assert_eq!(json, r#""env:SIP_SEARCH_PROVIDER_TOKEN""#);
    assert_eq!(
        SecretReference::parse(&reference.to_reference_string()).unwrap(),
        reference
    );
}

#[test]
fn file_reference_is_parsed_and_round_trips() {
    let reference = SecretReference::parse("file:/run/secrets/search_token").expect("valid");
    assert_eq!(reference.scheme(), SecretReferenceScheme::File);
    assert_eq!(reference.locator(), "/run/secrets/search_token");
    assert_eq!(reference.to_string(), "file:/run/secrets/search_token");
    assert!(format!("{:?}", reference).contains("/run/secrets/search_token"));
    assert_eq!(
        serde_json::to_string(&reference).unwrap(),
        r#""file:/run/secrets/search_token""#
    );
}

#[test]
fn malformed_references_are_rejected() {
    for bad in [
        "",
        "   ",
        "SIP_SEARCH_PROVIDER_TOKEN", // no scheme: a name, not a reference
        "env:",                      // empty variable name
        "env:1INVALID",              // cannot start with a digit
        "env:HAS-DASH",              // not a POSIX-ish name
        "file:",                     // empty path
        "file:line\nbreak",          // control character
        "vault:secret/data/search",  // unsupported scheme
        " env:LEADING_SPACE",        // shape must be exact
    ] {
        assert!(
            SecretReference::parse(bad).is_err(),
            "expected {:?} to be rejected",
            bad
        );
    }
}

#[test]
fn rejected_reference_error_never_echoes_the_value() {
    // A credential pasted into `secret_ref` is the realistic failure mode: the
    // error must point at the key, not repeat the credential.
    let err = SecretReference::parse(SECRET_MATERIAL).expect_err("a bare token is not a reference");
    assert!(
        !err.to_string().contains(SECRET_MATERIAL),
        "error leaked the value: {}",
        err
    );
    assert!(!format!("{:?}", err).contains(SECRET_MATERIAL));
    assert!(err.to_string().contains("env:NAME"));
    assert!(err.to_string().contains("file:/path"));
}

#[test]
fn pasted_credential_in_sip_toml_fails_the_load_without_leaking_it() {
    let toml = format!(
        "[providers.search]\nmode = \"remote\"\nremote_url = \"https://search.example.com\"\n\
         secret_ref = \"{}\"\n",
        SECRET_MATERIAL
    );
    let err = load_from_str(&toml, "pasted").expect_err("pasted credential must be rejected");
    assert!(
        err.contains("secret_ref") || err.contains("providers.search"),
        "error should name the offending key: {}",
        err
    );
    assert!(
        !err.contains(SECRET_MATERIAL),
        "load error leaked the credential: {}",
        err
    );
}

#[test]
fn empty_env_reference_in_sip_toml_is_a_load_error() {
    let err = load_from_str("[providers.ai]\nsecret_ref = \"env:\"\n", "empty-env")
        .expect_err("empty env name must be rejected");
    assert!(!err.contains("env:\""), "unexpected echo: {}", err);
    assert!(err.contains("secret reference"), "{}", err);
}

#[test]
fn references_load_into_the_typed_field() {
    let search_ref = ["env:", "SIP_SEARCH", "_PROVIDER_TOKEN"].concat();
    let documents_ref = ["file:", "/run/secrets/", "documents_token"].concat();
    let toml = format!(
        r#"
        [providers.search]
        mode = "remote"
        remote_url = "https://search.example.com"
        secret_ref = "{}"

        [providers.documents]
        mode = "remote"
        remote_url = "https://documents.example.com"
        secret_ref = "{}"
        "#,
        search_ref, documents_ref
    );
    let config = load_from_str(&toml, "typed").expect("valid references load");

    assert_eq!(config.providers.search.mode, ProviderMode::Remote);
    assert_eq!(
        config
            .providers
            .search
            .secret_ref
            .as_ref()
            .unwrap()
            .locator(),
        "SIP_SEARCH_PROVIDER_TOKEN"
    );
    assert!(matches!(
        config.providers.documents.secret_ref.as_ref().unwrap(),
        SecretReference::File { .. }
    ));
    // The reference survives serialization of the whole config unchanged.
    let json = serde_json::to_value(&config.providers).expect("providers serialize");
    assert_eq!(
        json["search"]["secret_ref"],
        serde_json::json!("env:SIP_SEARCH_PROVIDER_TOKEN")
    );
    // ... and validation has nothing to say about the references themselves
    // (this config omits a database, which is a separate, unrelated error).
    let validation = validate_config(&config);
    assert!(
        !validation
            .errors
            .iter()
            .chain(validation.warnings.iter())
            .any(|m| m.contains("secret_ref")),
        "valid references must not raise provider validation errors: {}",
        validation
    );
}

#[test]
fn config_formatting_shows_references_and_scores_no_secret_material() {
    let search_ref = ["env:", "SIP_SEARCH", "_PROVIDER_TOKEN"].concat();
    let toml = format!(
        r#"
        [providers.search]
        mode = "remote"
        remote_url = "https://search.example.com"
        secret_ref = "{}"
        required = true
        "#,
        search_ref
    );
    let config = load_from_str(&toml, "formatting").expect("valid references load");

    // Debug of the provider config prints the reference (useful) and there is
    // no value anywhere in the struct to print (safe).
    let debug = format!("{:?}", config.providers);
    assert!(debug.contains("SIP_SEARCH_PROVIDER_TOKEN"), "{}", debug);
    assert!(!debug.contains(SECRET_MATERIAL));

    // The redacted diagnostics view keeps the reference and the routing data.
    let providers = redacted_config(&config)["providers"].clone();
    assert_eq!(providers["search"]["mode"], serde_json::json!("remote"));
    assert_eq!(
        providers["search"]["remote_url"],
        serde_json::json!("https://search.example.com")
    );
    assert_eq!(providers["search"]["required"], serde_json::json!(true));
    assert_eq!(
        providers["search"]["secret_ref"]["reference"],
        serde_json::json!("env:SIP_SEARCH_PROVIDER_TOKEN")
    );
    assert_eq!(
        providers["search"]["secret_ref"]["scheme"],
        serde_json::json!("env")
    );

    // The admin status view embeds the same redacted view.
    let status = serde_json::to_value(config_status(&config)).expect("status serializes");
    let status_text = status.to_string();
    assert!(status_text.contains("SIP_SEARCH_PROVIDER_TOKEN"));
    assert!(!status_text.contains(SECRET_MATERIAL));
}

#[test]
fn secret_value_is_redacted_everywhere_but_expose() {
    let value = SecretValue::new(SECRET_MATERIAL);
    assert_eq!(value.expose(), SECRET_MATERIAL);
    assert_eq!(value.to_string(), "[REDACTED]");
    assert_eq!(format!("{:?}", value), "SecretValue([REDACTED])");
    assert_eq!(
        serde_json::to_string(&value).expect("serializes"),
        r#""[REDACTED]""#
    );
    assert!(!value.is_empty());
    assert!(SecretValue::new("").is_empty());
}

#[test]
fn unusable_reference_built_in_code_fails_validation_without_echoing_it() {
    // The TOML path cannot produce an invalid reference (the type enforces
    // syntax), but code can construct a broken variant directly. Validation
    // must catch it and still not print the value.
    let mut config = load_from_str("[server]\nport = 8000\n", "programmatic").expect("loads");
    config.providers.search.secret_ref = Some(SecretReference::Environment {
        name: "not valid".to_string(),
    });

    let validation = validate_config(&config);
    let rendered = validation.to_string();
    assert!(!validation.is_valid());
    assert!(
        rendered.contains("providers.search.secret_ref"),
        "{}",
        rendered
    );
    assert!(!rendered.contains("not valid"), "{}", rendered);
}

// ─── Secret-value resolution ────────────────────────────────────────────────

#[test]
fn env_reference_resolves_and_failures_never_echo_a_value() {
    let key = "SIPCONFIG_TEST_RESOLVE_ENV";
    let value = "placeholder-resolved-value";
    std::env::set_var(key, value);

    let reference = SecretReference::parse(&format!("env:{}", key)).expect("valid reference");
    let resolved = reference.resolve().expect("set env var resolves");
    assert_eq!(resolved.expose(), value);
    assert!(!format!("{}", resolved).contains(value));
    assert!(!format!("{:?}", resolved).contains(value));
    std::env::remove_var(key);

    let missing = SecretReference::parse("env:SIPCONFIG_TEST_MISSING_VAR").unwrap();
    let err = missing.resolve().expect_err("unset env var must fail");
    assert!(err.to_string().contains("SIPCONFIG_TEST_MISSING_VAR"));
    assert!(err.to_string().contains("not set"));

    let empty_key = "SIPCONFIG_TEST_EMPTY_ENV";
    std::env::set_var(empty_key, "");
    let empty = SecretReference::parse(&format!("env:{}", empty_key)).unwrap();
    let err = empty.resolve().expect_err("empty env var must fail");
    assert!(err.to_string().contains("empty"));
    std::env::remove_var(empty_key);
}

#[test]
fn file_reference_resolves_trimmed_contents_and_reports_missing_or_empty() {
    let dir = std::env::temp_dir().join(format!("sip-secret-resolve-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let secret = dir.join("token");
    std::fs::write(&secret, "placeholder-file-value\n").expect("write secret");
    let reference =
        SecretReference::parse(&format!("file:{}", secret.display())).expect("valid reference");
    let resolved = reference.resolve().expect("file resolves");
    assert_eq!(resolved.expose(), "placeholder-file-value");

    let missing =
        SecretReference::parse(&format!("file:{}", dir.join("absent").display())).unwrap();
    let err = missing.resolve().expect_err("missing file must fail");
    assert!(err.to_string().contains("not found"));

    let empty = dir.join("empty");
    std::fs::write(&empty, "\n").expect("write empty secret");
    let reference = SecretReference::parse(&format!("file:{}", empty.display())).unwrap();
    let err = reference.resolve().expect_err("empty file must fail");
    assert!(err.to_string().contains("empty"));

    let _ = std::fs::remove_file(&secret);
    let _ = std::fs::remove_file(&empty);
    let _ = std::fs::remove_dir(&dir);
}

#[test]
fn provider_resolution_classifies_required_errors_and_optional_warnings() {
    let env_key = "SIPCONFIG_TEST_PROVIDER_TOKEN";
    std::env::set_var(env_key, "placeholder-provider-value");
    let present_ref = ["env:", env_key].concat();
    let missing_ref = ["env:", "SIPCONFIG_TEST_MISSING_PROVIDER_TOKEN"].concat();

    let toml = format!(
        r#"
        [providers.search]
        mode = "remote"
        remote_url = "https://search.example.com"
        secret_ref = "{}"
        required = true

        [providers.documents]
        mode = "remote"
        remote_url = "https://documents.example.com"
        secret_ref = "{}"
        "#,
        present_ref, missing_ref
    );
    let config = load_from_str(&toml, "resolve-mixed").expect("config loads");
    let resolution = resolve_provider_secrets(&config);
    assert!(resolution.is_valid());
    assert_eq!(
        resolution.secrets.get("search").map(SecretValue::expose),
        Some("placeholder-provider-value")
    );
    assert_eq!(resolution.warnings.len(), 1);
    assert!(resolution.warnings[0].contains("providers.documents.secret_ref"));
    assert!(resolution.warnings[0].contains("not set"));
    assert!(!resolution.warnings[0].contains("placeholder"));

    let required_missing = format!(
        r#"
        [providers.search]
        mode = "remote"
        remote_url = "https://search.example.com"
        secret_ref = "{}"
        required = true
        "#,
        missing_ref
    );
    let config = load_from_str(&required_missing, "resolve-required").expect("config loads");
    let resolution = resolve_provider_secrets(&config);
    assert!(!resolution.is_valid());
    assert_eq!(resolution.errors.len(), 1);
    assert!(resolution.errors[0].contains("providers.search.secret_ref"));
    assert!(!resolution.errors[0].contains("placeholder"));

    std::env::remove_var(env_key);
}
