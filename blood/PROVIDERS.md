# Provider configuration and readiness (Blood)

[Development log](DEVLOG.md) · [Architecture decision](SIPCORE.md) · [Roadmap](ROADMAP.md) · [Rust reference](../docs/deployment/providers.md)

The [providers package](providers/lib.blood) ports the provider-selection
behavior from PR #104 into the Blood host. The host owns typed settings,
precedence, secret references, validation, readiness gating and redacted
diagnostics. Provider clients and credential files stay behind replaceable
adapters: the package declares `caps: []` and depends only on the pinned TOML
reader. It performs no network, filesystem or environment I/O.

## Why this belongs in the host

A plugin cannot safely enforce the host-wide invariant that a capability marked
`required` cannot be silently disabled, redirected or started without passing
readiness. Every composition root (CLI, future API, background jobs) must apply
the same precedence and fail-closed gate; moving provider settings into a
single plugin would let another plugin bypass them or silently fall back to a
local destination. Storage, outbound clients and secret mounts remain
replaceable adapters supplied by the app.

## Modes and strict schema

Each capability (`ai`, `embeddings`, `search`, `documents`) has a typed
`CapabilityConfig`:

| Key | Type / default | Rules |
| --- | --- | --- |
| `mode` | `local` (default), `remote`, `disabled` | Any other value is a load error |
| `remote_url` | optional string | Required in `remote`; must be absolute `http(s)` with a host; `http://` is rejected in staging/production |
| `secret_ref` | optional typed reference | Must be `env:NAME` or `file:/path`; a pasted credential fails load without echo |
| `required` | boolean, default `false` | A required capability cannot be `disabled`; a required remote capability needs `secret_ref`; a required local `ai` needs `ai.enabled = true` |

Sections are strict: omitted capability tables default to `local`, but unknown
capability names (`[providers.video_transcoding]`), unknown keys
(`modee = "remote"`), wrong value types and unknown modes are load errors.
Ignoring a typo would silently downgrade a capability to `local`.

The loader also reads the local-backend settings needed for dependency
validation (`ai.enabled`, `ai.ollama.url`, `database.url`) and the listener/TLS
settings used in restart requirements (`server.host`, `server.port`,
`security.require_https`).

## Deterministic override precedence

Provider configuration is read once at start-up; `hot_reload_supported` is
always `false`. The precedence chain is:

**compiled defaults → deployment `Sip.toml` → `SIP_*` environment →
installation → tenant → request**

Within the deployment layer, the Rust reference semantics are preserved:
environment overrides are merged after the file, so an override always wins
over the same key. The documented mapping is
`SIP_PROVIDERS__<CAPABILITY>__<KEY>` (`MODE`, `REMOTE_URL`, `SECRET_REF`,
`REQUIRED`). An override can create a section the file omits. Overrides are
validated exactly like file values and fail closed:

- `SIP_PROVIDERS__AI__MODE=cloud` is a load error even when the file has a
  valid mode; it never falls back to the file value;
- `SIP_PROVIDERS__SEARCH__REQUIRED=maybe` is a load error, not `false`;
- an unknown capability or key is a load error naming the normalized path;
- a malformed `secret_ref` override is a load error that does not echo the
  value;
- unrelated `SIP_*` variables are ignored, and only documented provider
  settings are recognized.

`SIP_ENV` (`local`, `development`, `test`, `staging`, `production`),
`SIP_AI__ENABLED`, `SIP_AI__OLLAMA__URL`, `SIP_DATABASE__URL`,
`SIP_SERVER__HOST`, `SIP_SERVER__PORT` and `SIP_SECURITY__REQUIRE_HTTPS` are
also applied before validation. The source of every provider key is reported
as `file-or-default`, `environment`, `deployment`, `installation`, `tenant` or
`request`.

`apply_layers()` adds deterministic scoped overrides and processes layers in
fixed scope order regardless of input order:

- `deployment` and `installation` administrators may set every provider key;
- `tenant` and `request` layers may only narrow by setting
  `mode = "disabled"`. They cannot change `remote_url`, `secret_ref` or
  `required`, cannot select a new remote destination, and invalid attempts fail
  closed. This prevents a tenant or request from silently redirecting work or
  data to another provider.

## Secret references and replaceable secret provider

```toml
[providers.search]
mode = "remote"
remote_url = "https://search.example.com"
secret_ref = "<env:SIP_SEARCH_PROVIDER_TOKEN>" # or file:/run/secrets/token
required = true
```

`SecretReference` is a typed pointer, never the credential. `env:` names must
match `[A-Za-z_][A-Za-z0-9_]*`; `file:` paths must be non-empty and free of
control characters. Bare tokens, unsupported schemes, empty locators and
surrounding whitespace fail parsing. A rejected value is never repeated in an
error because it is usually the pasted credential itself.

Resolution happens once at start-up through a replaceable `SecretProvider`
containing lookup outcomes keyed by canonical reference. The app supplies a
host adapter that reads the environment or mounted file; tests supply synthetic
entries. A successfully resolved credential is wrapped in `SecretValue`, whose
only explicit accessor is `secret_value_expose` (or the runtime's
`expose_runtime_secret`) for an outbound adapter. No JSON, diagnostic, log or
error path renders the value. For `file:` references the resolver strips
trailing `\r`/`\n`, rejects empty content and reports static failure reasons.

`resolve_provider_secrets()` skips disabled capabilities. A missing, empty or
unreadable credential is:

- an **error** for `required = true`, which fails startup and blocks protected
  work;
- a **warning** for optional capabilities, leaving the rest of the deployment
  available while that capability is non-operational.

Error and warning messages name only the capability, the redacted reference and
the reason. For `file:` references the locator is redacted to
`file:[REDACTED]`; private filesystem paths never appear in reports. `env:NAME`
references remain visible because knowing which variable is expected is the
diagnostic value.

## Dependency validation

`validate_providers()` checks the resolved configuration in every environment:

| Mode | Requirements | Violation |
| --- | --- | --- |
| `remote` | absolute `http(s)` URL with host; `https://` in staging/production; `secret_ref` when required | error |
| `local` | `ai.ollama.url` for `ai`/`embeddings`; `database.url` for `search`/`documents`; `ai.enabled` for required `ai` | error when required, warning otherwise |
| `disabled` | none, but cannot be required and ignores leftover `remote_url`/`secret_ref` | error; optional disabled also warns |

Validation messages are rendered as `providers.<capability>: <what is missing>`
and never include secret material, endpoint paths or credentials.

## Readiness probe and no silent fallback

A configured provider is **not operational until its readiness probe passes**.
`start(config, secret_provider, probe)` performs validation, secret resolution
and then one probe call for each valid non-disabled capability. It produces a
`ProviderRuntime` with per-capability state (`operational`, `disabled`,
`failed`), stable reason (`ready`, `disabled`, `configuration_error`,
`missing_local_backend`, `secret_unresolved`, `probe_failed`), redacted route
and `probed` record. There is no fallback chain: if the selected remote route
fails its probe, the runtime never probes or switches to a local backend or
another destination.

- Any validation error or required probe/secret failure sets
  `startup_ok = false`; `protected_work_allowed()` is then false.
- An optional failure (including optional missing secret or failed probe)
  leaves `startup_ok` true and makes only that capability unavailable.
  `service_available()` / `service_statuses()` disable only services that
  declare a dependency on it; unrelated capabilities stay operational.
- Requests for an unavailable capability are refused by capability gates rather
  than routed elsewhere.

## Redacted diagnostics

`provider_diagnostics()` builds a report from already-parsed configuration,
never from credential values. It includes, in capability order:

- `mode`, `required`, redacted `remote_url`, redacted `secret_ref`;
- per-key `sources`;
- per-capability validation `errors`/`warnings`;
- aggregate `validation`, `hot_reload_supported: false` and the flat
  `restart_requirements` list (explicitly configured or environment-provided
  provider keys, plus listener/TLS settings when changed from defaults).

`redacted_remote_url()` keeps only scheme, host (with `userinfo` replaced by
`[REDACTED]@`) and one `[REDACTED]` marker when any path/query/fragment exists.
`diagnostics_log_line()` produces the one-line start-up summary and
`diagnostics_render()` the multi-line operator report. `runtime_view()` reports
states, reasons, probe names and capability names only, never secret values or
private paths.

## CLI demo

Run from `blood/` after `./verify.sh`:

```sh
./out/sip providers-demo
./out/sip providers-config path/to/Sip.toml
```

`providers-demo` runs a deterministic synthetic hybrid configuration (local AI
and embeddings, required remote search, disabled documents) with a synthetic
secret and ready probe, printing the redacted diagnostics, runtime and service
report.

`providers-config PATH` reads a real TOML file, merges the process environment
with the documented overrides, resolves `env:`/`file:` references through the
host adapter and probes through a synthetic selector. `SIP_PROVIDER_PROBE`
accepts `ready`/`ok` (default), `fail`, `fail:ai`, `fail:embeddings`,
`fail:search`, `fail:documents`, `fail:search,documents`; unknown selectors fail
closed. Exit codes: `0` startup ready, `1` validation/required/secret/probe
failure (JSON still printed), `2` malformed configuration or invalid override
(generic JSON error, no private path echoed).

Example with a synthetic env token:

```sh
SIP_PROVIDER_PROBE=ready \
SIP_PROVIDERS__SEARCH__MODE=remote \
SIP_PROVIDERS__SEARCH__REMOTE_URL=https://search.example.com \
SIP_PROVIDERS__SEARCH__SECRET_REF=env:SIP_SEARCH_PROVIDER_TOKEN \
SIP_SEARCH_PROVIDER_TOKEN=placeholder \
  ./out/sip providers-config Sip.toml
```

## Tests

[providers_tests.blood](providers/providers_tests.blood) covers every mode,
strict parsing, file/environment/scoped precedence and fail-closed invalid
overrides, secret reference syntax and replaceable-provider resolution, missing
secrets (required vs optional), validation failures, failed readiness probes,
no silent fallback, optional degradation of dependents only, redaction of URLs
and secret material, and absence of private paths in every report. The
[CLI contract tests](tests/contracts.py) exercise `providers-demo` and
`providers-config` end to end, including real environment and mounted-file
secrets, required failure exit codes, probe failures, environment source
attribution and leak checks.

## Limitations

- This slice validates configuration, resolves secrets and gates readiness; it
  does not implement outbound HTTP provider clients. Remote calls remain a
  later adapter slice.
- The readiness probe in the CLI is a deterministic synthetic selector; a
  production deployment must supply a real probe adapter per provider.
- Secrets are resolved once at start-up; rotation requires a restart.
- Listener/TLS settings are tracked only for restart reporting, not hot reload.
