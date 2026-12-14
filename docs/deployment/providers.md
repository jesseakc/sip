# Provider selection (schema, parsing, overrides and dependency validation)

SIP is intended to run the same code whether a capability is hosted by you or by
someone else. Each capability — **AI**, **embeddings**, **search** and
**documents** — is configured independently, so local-only, cloud-only and mixed
("hybrid") deployments become configuration differences rather than code
differences.

> **Status of this document.** This page describes what is **implemented today**:
> the provider-mode schema in `sip-config`, its TOML parsing/defaults,
> per-capability **environment overrides**, typed **secret references**
> (`env:NAME` / `file:/path`) with redacted diagnostics — including an
> **effective, redacted report** of what this process resolved to, logged at
> start-up and served at `/api/v1/admin/config/status` — and **required-dependency
> validation** that fails the API closed at start-up, and start-up **secret
> resolution** of `env:`/`file:` references into redacted `SecretValue`s (a
> missing required secret fails the API closed). Remote provider clients are
> still not wired. The planning proposal is
> [`docs/proposals/deployment/provider-configuration.md`](../proposals/deployment/provider-configuration.md).
>
> The pre-`/api/v1` path `/admin/config/status` remains as a backward-compatible
> alias for existing clients.

## Modes

Every capability accepts one of three modes:

| Mode | Meaning |
|------|---------|
| `local` (default) | The capability runs inside this deployment. Nothing external is required. |
| `remote` | The capability is delegated to a hosted provider. A `remote_url` is expected, plus a `secret_ref` when the provider needs a credential. |
| `disabled` | The capability is switched off. |

The mode is modelled by `ProviderMode` in `crates/sip-config/src/lib.rs`. It is
`#[serde(rename_all = "snake_case")]`, so `local`, `remote` and `disabled` are
the only accepted spellings; anything else (`mode = "cloud"`) is a **load
error**. `Local` is the `#[derive(Default)]` variant, which is what keeps
existing single-node installs working unchanged.

## Dependency validation (fail closed)

A mode is a promise about **where a capability runs**, and each mode implies
dependencies. `sip_config::validate_providers()` checks those dependencies on
the fully resolved configuration (defaults → `Sip.toml` → `SIP_*` overrides), and
`crates/sip-api/src/main.rs` calls it during start-up and **refuses to start** on
any error — in *every* environment, not only staging/production. A process that
claims a capability is served, while configured so it cannot be, would fail every
request at runtime or silently serve nothing; failing at boot is the only
outcome that is not a fake success.

Per capability, on the resolved values:

| Mode | Requirements | Violation |
|------|--------------|-----------|
| `remote` | `remote_url` present and an absolute `http(s)` URL with a host (malformed URLs and other schemes are rejected); `https://` in staging/production; `secret_ref` when `required = true` | error |
| `local` | the local backend: `ai.ollama.url` for `ai`/`embeddings`, `database.url` for `search`/`documents`; `ai.enabled = true` for a required `ai` | error when `required = true`, **warning** otherwise |
| `disabled` | nothing — but `required = true` contradicts it, and `remote_url`/`secret_ref` would be ignored | error |

Two deliberate details:

- A missing local backend is a **warning** for an optional capability. An install
  that does not use AI must not be forced to configure an inference endpoint;
  marking the capability `required = true` is the operator saying it must work,
  and the same missing value then becomes fatal.
- Plaintext `http://` is accepted in `development`/`test`/`demo` (internal
  providers, localhost) but rejected in staging/production, where the credential
  travels with every request.

Messages are rendered as `providers.<capability>: <what is missing and how to
fix it>` and never contain secret material: the only credential-like value a
provider config holds is a `secret_ref`, which is a reference, and an unusable
one is reported by key name only.

`validate_providers()` is exported separately from `validate_config()` because
start-up treats provider problems as fatal in every environment, while the rest
of the config keeps its "errors only abort in staging/production" behaviour. The
three shapes below are covered by fixtures and tests:
`tests/fixtures/local-only.toml`, `cloud-only.toml` and `hybrid.toml`.

## Configuration keys

```toml
[providers.search]
mode = "remote"                               # local | remote | disabled (default local)
remote_url = "https://search.example.com"     # endpoint of the remote provider
secret_ref = "<file:/run/secrets/search_token>" # reference, never the secret
required = true                               # capability cannot be switched off
```

- `mode` — one of the three modes above. Defaults to `local`.
- `remote_url` — base URL of the remote provider. Required in `remote` mode, and
  must be an absolute `https://` (or `http://`) URL — see
  [Dependency validation](#dependency-validation-fail-closed).
- `secret_ref` — a **reference** to the credential, for example `env:NAME` or
  `file:/path/to/secret`. The value is parsed into a validated
  `SecretReference` while the config loads and is never resolved into the config
  structure (see [Secret references](#secret-references)); a value that is not a
  well-formed reference is a load error.
- `required` — when `true`, the capability must work: switching it off
  (`mode = "disabled"`) or leaving its local backend unconfigured is a
  start-up **error** rather than a degraded service.

The tables are parsed strictly, and this part **is** implemented:

- an omitted `[providers.<capability>]` section defaults to `local`;
- a capability name that does not exist (`[providers.video_transcoding]`) is a
  load error;
- a key inside a section that is not in the list above (`modee = "remote"`) is a
  load error;
- a `mode` outside `local | remote | disabled` is a load error.

This strictness is deliberate: ignoring a typo would leave the capability at its
`local` default while the operator believes it is routed to a hosted provider —
precisely the silent downgrade this feature exists to prevent. Only whole
sections may be omitted, and omitting one means `local`.

## Secret references

`secret_ref` never holds a credential. It holds a **pointer** to where the
credential lives, in one of two schemes:

| Reference | Meaning |
|-----------|---------|
| `env:NAME` | The credential is the value of the environment variable `NAME`. |
| `file:/path/to/secret` | The credential is the contents of a mounted file. |

`NAME` must look like an environment variable name
(`[A-Za-z_][A-Za-z0-9_]*`). A `file:` path must be non-empty and free of control
characters; relative paths are resolved against the process working directory,
so container deployments should use absolute paths such as
`/run/secrets/search_token`. Anything else — including a bare token with no
scheme prefix, an unsupported scheme such as `vault:`, an empty locator, or
surrounding whitespace — is a **load error**, not a silently kept string.

The value is parsed into `SecretReference` in `crates/sip-config/src/lib.rs`
(`SecretReference::parse`), which is what the config field is typed as. Because
the type can only be built from a well-formed string, the rest of the codebase
never has to ask "is this reference valid?".

Redaction follows from that design:

- the **reference is visible** wherever configuration is printed — `Debug`, the
  `Debug`/`Display` of `SecretReference`, JSON serialization (the canonical
  spelling, `"env:SIP_SEARCH_PROVIDER_TOKEN"`), and the diagnostics returned by
  `redacted_config()` / `GET /api/v1/admin/config/status`, whose `providers`
  object carries `secret_ref` as that same canonical *string* per capability
  (see [Effective diagnostics](#effective-diagnostics));
- the **credential is not** — it is never stored in the config structure, so
  there is nothing to mask. A pasted credential fails the load and the error
  message points at the key (`providers.search.secret_ref`) without repeating
  the offending value, because in that failure mode the value *is* the secret;
- the **resolved credential** is carried in `SecretValue`, whose `Debug`,
  `Display` and serialization all render `[REDACTED]`; the only accessor is the
  explicitly named `SecretValue::expose()`. Resolved values are never placed in
  config, the diagnostics report, or logs.

### Resolution at start-up

`SecretReference::resolve()` reads the credential once at start-up: an `env:`
reference reads that environment variable, and a `file:` reference reads the
mounted file and strips trailing line endings (`\r`/`\n`). An unset or empty
environment variable, a missing/unreadable file, or an empty file is an error
whose message names the reference and reason and **never** the credential.
`resolve_provider_secrets(&config)` resolves every configured reference into a
`ProviderSecretResolution` (`secrets` map plus `errors`/`warnings`):

- a missing secret for a capability with `required = true` is an **error**: the
  API logs it and refuses to start, in every environment;
- the same failure for an optional capability is a **warning**, so the rest of
  the deployment still starts.

## Environment overrides

Every provider key can also be set from the environment, which is how container
deployments usually configure a capability without editing a file. The loader
merges the environment **after** the file, so:

> **precedence:** compiled-in defaults → `Sip.toml` → `SIP_*` environment
> variables. An environment override always wins over the same key in the file.

The mapping is `SIP_PROVIDERS__<CAPABILITY>__<KEY>`, where `<KEY>` is one of
`MODE`, `REMOTE_URL`, `SECRET_REF`, `REQUIRED`:

| Environment variable | Equivalent TOML |
|----------------------|-----------------|
| `SIP_PROVIDERS__AI__MODE` | `[providers.ai]` `mode` |
| `SIP_PROVIDERS__EMBEDDINGS__REMOTE_URL` | `[providers.embeddings]` `remote_url` |
| `SIP_PROVIDERS__SEARCH__SECRET_REF` | `[providers.search]` `secret_ref` |
| `SIP_PROVIDERS__DOCUMENTS__REQUIRED` | `[providers.documents]` `required` |

The double underscore is the path separator (the loader uses
`Env::prefixed("SIP_").split("__")`); single underscores inside a key name are
preserved, which is why `REMOTE_URL` becomes `remote_url`.

Because the environment is merged last, overrides can also *create* a section
that the file does not have — a `Sip.toml` with no `[providers]` table at all
still picks up `SIP_PROVIDERS__AI__MODE=remote`.

```bash
# Hybrid from the environment alone: local AI, hosted search, documents off.
export SIP_PROVIDERS__AI__MODE=local
export SIP_PROVIDERS__SEARCH__MODE=remote
export SIP_PROVIDERS__SEARCH__REMOTE_URL=https://search.example.com
export SIP_PROVIDERS__DOCUMENTS__MODE=disabled
```

Overrides are validated exactly like file values, and they **fail closed**:

- a mode outside `local | remote | disabled` (`SIP_PROVIDERS__AI__MODE=cloud`)
  is a **load error**, even when the file has a valid value — the override does
  not silently fall back to the file;
- a capability that does not exist
  (`SIP_PROVIDERS__VIDEO_TRANSCODING__MODE`) is a **load error**;
- a key that does not exist inside a section
  (`SIP_PROVIDERS__SEARCH__MODEE`) is a **load error**.

`true`/`false` values are parsed as booleans, so
`SIP_PROVIDERS__SEARCH__REQUIRED=true` sets `required`. A value that is not a
boolean (`SIP_PROVIDERS__SEARCH__REQUIRED=maybe`) is a **load error** as well:
silently reading it as `false` would turn a capability the operator marked
required into an optional one.

The names are also available programmatically:
`ProvidersConfig::ENV_PREFIX`, `ProvidersConfig::KEYS` and
`ProvidersConfig::env_var_name(capability, key)` in `crates/sip-config/src/lib.rs`.

This page and the `Sip.toml` template are checked against that implementation by
`documented_environment_variables_match_the_implementation` in
`crates/sip-config/tests/provider_environment_overrides.rs`. The guard runs in
both directions: every capability must appear here, and every
`SIP_PROVIDERS__<CAPABILITY>__<KEY>` spelling printed in this page or in
`Sip.toml` must be a name the loader accepts. A typo in either file therefore
fails the test suite instead of shipping an override that is rejected at
startup — only the two names quoted above as deliberate counter-examples
(`SIP_PROVIDERS__VIDEO_TRANSCODING__MODE` and `SIP_PROVIDERS__SEARCH__MODEE`)
are exempt, and they pass only while the loader still rejects them.

## Deployment shapes

Because the three shapes are pure configuration, they are covered by fixtures
under `crates/sip-config/tests/fixtures/` and by
`crates/sip-config/tests/provider_configuration.rs` (parsing) and
`crates/sip-config/tests/provider_environment_overrides.rs` (environment
overrides):

**Local-only** (`local-only.toml`) — everything runs in the stack, no secrets:

```toml
[providers.ai]
mode = "local"

[providers.embeddings]
mode = "local"

[providers.search]
mode = "local"

[providers.documents]
mode = "local"
```

**Cloud-only** (`cloud-only.toml`) — every capability delegated, credentials as
references only (`env:` for most, `file:` for a mounted secret):

```toml
[providers.ai]
mode = "remote"
remote_url = "https://ai.example.com/v1"
secret_ref = "<env:SIP_AI_PROVIDER_TOKEN>"
required = true

[providers.embeddings]
mode = "remote"
remote_url = "https://embeddings.example.com/v1"
secret_ref = "<env:SIP_EMBEDDINGS_PROVIDER_TOKEN>"

[providers.search]
mode = "remote"
remote_url = "https://search.example.com"
secret_ref = "<env:SIP_SEARCH_PROVIDER_TOKEN>"

[providers.documents]
mode = "remote"
remote_url = "https://documents.example.com"
secret_ref = "<file:tests/fixtures/secrets/cloud-provider-token>"
```

**Hybrid** (`hybrid.toml`) — local AI and embeddings, hosted search, documents
switched off:

```toml
[providers.ai]
mode = "local"
required = true

[providers.embeddings]
mode = "local"

[providers.search]
mode = "remote"
remote_url = "https://search.example.com"
secret_ref = "<env:SIP_SEARCH_PROVIDER_TOKEN>"
required = true

[providers.documents]
mode = "disabled"
```

## Effective diagnostics

"Which provider is this process actually using, and where did that value come
from?" is answered by one function, `sip_config::provider_diagnostics(&config)`,
which returns a `ProviderDiagnostics`. It is rendered in three places:

- once at start-up, as a single redacted log line — the API logs
  `provider configuration (effective, redacted): ai=local[required], …;
  validation=ok; hot_reload=false; restart required to change: …` immediately
  before the "Starting SIP in …" banner, so the first lines of a container log
  say what the deployment resolved to;
- in `GET /api/v1/admin/config/status`, under the `providers` key of the existing
  `ConfigStatus` payload (same redaction, machine-readable);
- through `ProviderDiagnostics::render()` for a multi-line human-readable report
  and `ProviderDiagnostics::to_json()` for structured output.

The report is **redacted by construction**, not by filtering a rendered string:
it is built from the already-parsed `ProvidersConfig`, and a credential is never
part of that structure (only a `secret_ref` reference is — see
[Secret references](#secret-references)). Two extra precautions:

- `remote_url` is passed through `redacted_remote_url()`, because a URL can carry
  a credential in its userinfo (`https://<userinfo>@host`), in a **path segment**
  (signed tokens, embedded API keys), or in a query string / fragment
  (`?<query>`, `#<fragment>`). Only the scheme and the authority survive:
  userinfo becomes `[REDACTED]@host` and everything after the authority becomes a
  single `[REDACTED]`, so `https://<user>:<pw>@search.example.com/v1/<token>?x=y`
  renders as `https://[REDACTED]@search.example.com[REDACTED]`. This is
  fail-closed on purpose — a path such as `/v1` is indistinguishable from a path
  such as `/<api-key>`, so nothing after the host is echoed. `redacted_config()`
  (and therefore `GET /api/v1/admin/config/status`) applies the same function to
  the per-capability `remote_url`, so the two views cannot disagree;
- validation messages were already written to name keys (`providers.search:
  …`) rather than values, and the report embeds them unchanged.

Per capability (`ProviderCapabilityDiagnostics`, in
`ProvidersConfig::CAPABILITIES` order) the report exposes:

| Field | Contents |
|-------|----------|
| `capability` | `ai`, `embeddings`, `search` or `documents` |
| `mode` | effective mode: `local`, `remote` or `disabled` |
| `required` | whether the capability must work for the process to serve traffic |
| `remote_url` | endpoint, **redacted** as described above; absent when unset |
| `secret_ref` | the reference (`env:NAME` / `file:/path`), never a value |
| `sources` | where each of `mode`, `remote_url`, `secret_ref`, `required` came from |
| `errors` / `warnings` | validation messages naming this capability |

`sources` uses `ProviderSettingSource`, which has exactly two values and is
deliberately honest about its limits:

- `environment` — a `SIP_PROVIDERS__<CAPABILITY>__<KEY>` variable is set for that
  key. The loader merges the environment last, so it wins, and the source is
  reported as the environment;
- `file-or-default` — everything else. After merging, an explicit
  `mode = "local"` in `Sip.toml` and an omitted `[providers.ai]` table are the
  same value, so the report does **not** claim to tell them apart.

"Set" is decided by probing the variable name (`ProvidersConfig::env_var_name`),
not by comparing values, so it stays correct when an override happens to repeat
the file value. The listener and TLS entries are probed the same way through
`SIP_SERVER__HOST`, `SIP_SERVER__PORT` and `SIP_SECURITY__REQUIRE_HTTPS`, so a
`server.host`, `server.port` or `security.require_https` requirement is
attributed to the environment when those variables are set. The probe is
injectable: `provider_diagnostics_with_source(config, is_env_set)` takes an
`is_env_set: impl Fn(&str) -> bool`, which is how the test suite proves source
attribution without mutating process-global environment.

The report also carries the aggregate `validation` (`is_valid`, `errors`,
`warnings` from `validate_providers()`), plus `hot_reload_supported` — which is
always `false` — and `restart_requirements`, the flat list of
`providers.<capability>.<key>` settings whose change needs a restart, each with
its effective value (redacted) and source. A key appears in that list when it is
set by the environment or is explicitly configured (a non-default `mode`, a
`remote_url`, a `secret_ref`, or `required = true`); defaults are left out so the
list stays actionable.

## Restart requirements

Provider configuration is read **once** at startup. Changing any of the
following requires a **restart** of the API process; there is no hot reload:

- any `[providers.*]` key in `Sip.toml` (`mode`, `remote_url`, `secret_ref`,
  `required`);
- any `SIP_PROVIDERS__*` environment override;
- `server.host`, `server.port` and `security.require_https` when changed from
  their defaults or set through `SIP_SERVER__HOST`, `SIP_SERVER__PORT` or
  `SIP_SECURITY__REQUIRE_HTTPS`;
- the `Sip.toml` file itself (or whatever path was loaded).

Secret values are resolved once at start-up as well, so rotating the value
behind an `env:`/`file:` reference also requires a restart; the report lists the
reference pointer, never the value.

### The report states this, per setting

The same page answers the question operationally instead of asking you to
remember the list above. Every report produced by
`sip_config::provider_diagnostics()` carries:

- `hot_reload_supported`, which is **always `false`** — the process holds no
  watcher and no reload path, so the value is a fact about the code, not a
  setting;
- `restart_requirements`, a flat list of `providers.<capability>.<key>` entries
  whose effective value would change only after a restart, each with its
  **redacted** effective value and its `source` (`environment` or
  `file-or-default`).

A key is listed when changing it could change behaviour: a non-default `mode`, a
`remote_url`, a `secret_ref`, `required = true`, or any key set by a
`SIP_PROVIDERS__*` variable. Keys left at their default are omitted, so an
all-default local deployment reports an empty list ("nothing configured" in the
log line) rather than 16 lines of noise.

The start-up log line therefore ends with the restart surface of *this* process:

```text
provider configuration (effective, redacted): ai=local[required], embeddings=local, search=remote(https://search.example.com)[required] secret_ref=env:SIP_SEARCH_PROVIDER_TOKEN, documents=disabled; validation=ok; hot_reload=false; restart required to change: providers.ai.required, providers.search.mode, providers.search.remote_url, providers.search.secret_ref, providers.search.required, providers.documents.mode
```

(That line is the `hybrid.toml` fixture verbatim; the test
`log_line_states_the_restart_surface_for_the_hybrid_fixture` asserts it character
for character, so this example cannot drift from the code.)

`GET /api/v1/admin/config/status` exposes the same two fields under `providers`,
so a deployment check can assert `hot_reload_supported == false` and read the
exact list without parsing logs, and `ProviderDiagnostics::render()` prints it as
a "Restart requirements" block.

### Applying a change

Because nothing reloads, a change is only live once a new process has started:

- under `docker compose`, the service is `sip-api`; recreate it
  (`docker compose up -d --build sip-api`) rather than relying on
  `docker compose restart sip-api` for an edited `.env` — a restart reuses the
  container's existing environment and mounts, while recreating re-reads both. If
  only a mounted `Sip.toml` changed, a restart is enough;
- under a process supervisor, restart the API service;
- verify with the first log lines (the report above is logged immediately before
  the "Starting SIP in …" banner) or with `/api/v1/admin/config/status`, and confirm the
  reported `mode`/`source`/`restart_requirements` match the intended change.

Fail-closed interaction: validation runs at load time, so a change that removes
a required dependency (for example `mode = "remote"` without `remote_url`, or
`required = true` with `mode = "disabled"`) aborts start-up instead of silently
degrading. A change that requires a restart cannot be "half applied": the
process either starts with the new configuration or refuses to start.

## Not yet implemented

Called out so this page cannot be read as a promise of behaviour that does not
exist:

1. **Remote provider clients.** The routing decision is validated, secret
   references are resolved at startup, and the resolved `SecretValue`s are
   available in `ProviderSecretResolution::secrets`, but requests are not yet
   dispatched to `remote_url`.

Implemented and covered by tests: mode schema/parsing, environment overrides,
typed secret references, startup secret resolution (fail-closed for required
capabilities), redacted diagnostics (including `remote_url` userinfo, path and
query/fragment redaction), and dependency validation.

## See also

- `Sip.toml` — commented template with the same keys.
- `docs/proposals/deployment/provider-configuration.md` — the planning proposal.
- `crates/sip-config/src/lib.rs` — `ProviderMode` and `ProvidersConfig`.
- `crates/sip-config/tests/provider_configuration.rs` — parsing tests for the
  three deployment shapes above.
- `crates/sip-config/tests/provider_environment_overrides.rs` — precedence and
  fail-closed tests for the `SIP_PROVIDERS__*` overrides.
- `crates/sip-config/tests/provider_dependency_validation.rs` — dependency rules
  for the three deployment shapes (fail-closed on errors, warn on optional
  capabilities, no secret material in diagnostics).
- `crates/sip-config/tests/provider_dependency_env_overrides.rs` — the same rules
  applied to environment-overridden values.
- `crates/sip-config/tests/provider_diagnostics.rs` — the effective, redacted
  report: modes and sources for the three deployment shapes, `remote_url`
  redaction, the restart-requirement list, the `/api/v1/admin/config/status` payload,
  and "no secret material anywhere" for every fixture.
- `crates/sip-config/tests/provider_diagnostics_env_overrides.rs` — source
  attribution and log-line redaction against the real process environment.
