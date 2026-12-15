# Provider selection, configuration resolution and dependency validation

**Priority:** P0
**Category:** Core
**Status:** Implemented (secret references resolve at start-up; remote provider
client dispatch remains a later slice)

> **Scope note.** "Configuration resolution" here means merging the three
> configuration sources — compiled defaults, `Sip.toml`, then `SIP_*`
> environment overrides — and deciding what each capability resolves to,
> including resolving each configured `env:`/`file:` secret reference into a
> redacted `SecretValue` at start-up. Dispatching requests to a remote provider
> is a separate slice and is not part of this proposal's implementation.

> Operator documentation for the implemented behaviour —
> [../../deployment/providers.md](../../deployment/providers.md) — is the
> reference; this page stays as the scope record.

## Scope and acceptance criteria
Extend sip-config and Sip.toml with per-capability local/remote/disabled provider choices, environment overrides, secret references, validation and redacted diagnostics. Support mixed deployments and fail closed on missing required dependencies. Acceptance: local-only, cloud-only and hybrid fixtures; no secrets in logs; restart requirements documented.

## Architectural principles
- SIP Core remains open-source and independently commercially deployable.
- Cloud capabilities are optional and provider-replaceable; local, hosted and hybrid configurations are first-class.
- Existing Rust crates and plugin contracts should be extended, not duplicated.
- Preserve tenant isolation, auditable permissions and migration compatibility.
- Document configuration, dependencies, tests and operator-facing setup.

## Implementation checklist
- [x] Inspect affected crates and identify integration points — `sip-config`
  (schema, loader, validation) and `sip-api` (start-up gate).
- [x] Define backwards-compatible interfaces and migrations — an omitted
  `[providers.*]` table still defaults to `local`, so existing installs load
  unchanged; no migration required.
- [x] Implement with tests and secure defaults —
  `ProviderMode`/`ProvidersConfig` parsing, `SIP_PROVIDERS__*` overrides, typed
  `SecretReference` (`env:`/`file:`), redacted diagnostics, and
  `validate_providers()` wired into `validate_config()` and into start-up, which
  fails closed on every provider error regardless of environment.
- [x] Document self-hosted and hosted configurations —
  `docs/deployment/providers.md` (modes, keys, overrides, dependency rules,
  restart requirements, redaction).
- [x] Validate local-only and relevant hybrid deployment modes — fixtures
  `tests/fixtures/local-only.toml`, `cloud-only.toml`, `hybrid.toml` exercised by
  `tests/provider_dependency_validation.rs` and
  `tests/provider_dependency_env_overrides.rs`.
- [x] Resolve `env:`/`file:` references at start-up into redacted
  `SecretValue`s — `SecretReference::resolve()` and
  `resolve_provider_secrets()` in `sip-config`, wired into `sip-api` start-up;
  required capabilities fail closed, optional ones warn; covered by
  `tests/secret_references.rs`.
- [x] Expose redacted effective diagnostics and restart requirements —
  `sip_config::provider_diagnostics()` reports the selected mode, the source of
  every provider key, validation status, `hot_reload_supported` and the flat
  `restart_requirements` list; it is logged redacted at start-up
  (`crates/sip-api/src/main.rs`) and exposed under `providers` by
  `GET /api/v1/admin/config/status`. `remote_url` is reduced to scheme and host,
  so a credential hiding in userinfo, a path segment or a query string is not
  printed. Covered by `tests/provider_diagnostics.rs` and
  `tests/provider_diagnostics_env_overrides.rs` (all fixtures, plus the real
  process environment); restart requirements are documented in
  `docs/deployment/providers.md#restart-requirements`.

Outstanding: dispatching requests to a configured `remote_url` (provider
clients). Secret references are validated, resolved into `SecretValue`s at
start-up (`resolve_provider_secrets`), and a missing credential for a `required`
capability fails start-up; an optional capability's unresolved reference is a
warning.

## Dependencies
Coordinate with P0 capability contracts, provider configuration, plugin dependency management, operator isolation and security work before implementation where applicable.
