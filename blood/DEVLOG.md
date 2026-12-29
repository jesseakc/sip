# SIP Blood development log

[Run the prototype](README.md) · [Roadmap](ROADMAP.md) · [Current status](../docs/PROGRESS.md#blood-prototype)

## 28 December 2026 · API engine, AI, installer and second plugin wave

Added the unified `api_engine` (read/mutation discovery, AI/MCP tool metadata and
execute envelopes), the AI provider/router contract package (`ai`), and the
`installer` catalog/library and selection engine with plain-language trades-first
profiles and 22 plugin entries. Integrated 11 further plugin foundations:
field service, dispatch, knowledge/SIPmem, relationships/components, contracts/
coverage, billing/invoices, logistics/custody and service activity/history.
Installer catalog distinguishes mandatory core components, toggleable default
business plugins, optional plugins and planned/in-development items, with explicit
optional AI configuration and no preselected model.

Full verification passes with **395 native tests**, 34 contract tests, 17 shipped
Blood plugin manifests, three binaries, negative gates, build identity and recovery
rehearsal. All remain synthetic/domain foundations; app/UI wiring and production
providers are next.

## 28 December 2026 · Integrated core packages and plugin wave

Merged the core conversion packages (`storage`, `outbox`, `transport`, `mcp_gateway`,
host-enforced mutations, identity boundaries and provider configuration) with the first
removable plugin wave (`schedules`, `inspections`, `inventory`, `expenses`,
`notifications`) plus the existing service plugins. Manifest verification and recovery
rehearsal are selection-aware so optional plugins are validated without being forced into
the demo composition. Full verification passes with **262 native tests**, 34 contract
tests, three binaries, negative gates, build identity and recovery rehearsal.

Documentation now includes the expanded root README (features, audiences, complete PR
index), the conversion priority plan, trades-first plain-language UX principles and open
proposals for field-service scheduling/calendar (#109), dispatch board (#110) and plugin
catalog/marketplace + installer (#111).

## 28 December 2026 · Build verification and local-state recovery rehearsal

Implemented roadmap section 2 build verification ([#57](https://github.com/jesseakc/sip/pull/57)) and the feasible Blood/prototype pieces of the deployment/recovery proposals ([#29](https://github.com/jesseakc/sip/pull/29), [#40](https://github.com/jesseakc/sip/pull/40), [#41](https://github.com/jesseakc/sip/pull/41)). This is build and operational tooling around the existing prototype; no Blood host contract or stored audit format changed, so compatibility and rollback are the existing CLI/kernel behavior.

- [blood-verify.yml](../.github/workflows/blood-verify.yml) runs on a clean Linux runner with `permissions: contents: read`, no secrets and no service credentials, separate from [migration-integrity.yml](../.github/workflows/migration-integrity.yml). [install-blood.sh](scripts/install-blood.sh) downloads the pinned Blood 0.0.23 release and verifies its per-architecture SHA-256 before extraction and smoke-testing `blood --version`.
- [verify.sh](verify.sh) checks the workspace toolchain pin, verifies the lockfile with `pkg fetch`/`pkg update --dry-run`, guards its SHA-256 unchanged and runs `--frozen` lint/native tests/build. [build_checks.py](tests/build_checks.py) adds manifest verification, broken-manifest negative cases, a mutated-permission negative test that must fail the native permission test, and reproducible build identity/artifact verification via a byte-identical rebuild.
- [recovery_rehearsal.py](scripts/recovery_rehearsal.py) backs up synthetic audit, collector and selection fixtures into a deterministic checksummed archive, restores into a clean target after deleting the source, and repeats audit restart/tamper, collector invariant, tenant discovery/read and denied/partial/stale/inactive/foreign session tests. Restore rejects dirty targets, tampered archives and traversal entries.
- [VERIFICATION.md](VERIFICATION.md) documents pinned toolchain/lockfile, clean-runner steps, negative gates, build identity and the recovery rehearsal including its deployment limits.

### What we tested

Tested revision: working tree based on `79cefa6` on `blood/build-verification-ci`, using Blood 0.0.23 (`#304e45c1`), Clang 21.1.8 and Python 3.14.4 on Linux x86-64. From the repository root:

```sh
./blood/verify.sh
```

| Evidence | Result |
| --- | --- |
| Toolchain and lockfile | `blood 0.0.23` matches `workspace.blood`; 1 locked dependency verified; `pkg update --dry-run` unchanged; `package.lock` SHA-256 unchanged |
| Native tests | 53 passed (`--frozen`, verdict cache bypassed) |
| [Contract tests](tests/contracts.py) | 19 passed |
| Manifest gate | 2 shipped manifests verified; 6 broken-manifest cases rejected |
| Permission negative gate | Mutated kernel permission check failed targeted native test (`picked=1 passed=0 failed=1`) with non-zero exit |
| Build identity | Rebuilt `out/sip` byte-identical (`sha256=a29b8e8730000be85ee6ecb3f9e5e461af649e9f475b3653ca55911867a8b659`, 960,848 bytes); artifact verification passed; a full `./blood/verify.sh` with an isolated empty `BLOOD_CACHE_DIR` also passed (14 s) with the identical artifact hash |
| Recovery rehearsal | Deterministic 5-artifact backup; clean-room restore after source deletion; audit restart to 3 records, tamper rejection; collector fixture matched fresh bounds; restored selection kept tenant reads and all denied session checks; dirty/tampered/traversal restores rejected |

Limitations: the GitHub workflow itself has not been executed on github.com from this worktree yet; local verification exercised the same commands. The rehearsal covers only synthetic Blood prototype artifacts (in-memory collector fixture, compiled selection fixture, local single-tenant audit adapter), not PostgreSQL/object-storage backup or production staging isolation. SQL migration integrity and secret scanning remain separate checks.

## 28 December 2026 · Service-domain plugins (locations and parts)

Added removable [locations](plugins/locations/lib.blood) and
[parts](plugins/parts/lib.blood) plugins alongside the existing assets and
work-order packages, and wired all four into the demo composition, tenant
selection and fixture permissions. No kernel rule changed: tenant isolation,
permission checks, descriptor matching and dependency ordering remain host
policy, while only the plugins own response fields, tenant fixtures and domain
transitions.

Each new package depends only on `sdk`, declares `enabled_by_default = false`
and matches its compiled descriptor to its manifest. Locations use
`sip_locations_get` with `asset:read`, mirroring the Rust `LocationService`
grant, and return the Rust API `data` envelope with id, name, uppercase type,
parent, coordinates, metadata and timestamps. Parts use `sip_parts_get` with
`part:read` and return the Rust API `data` envelope with part fields and
decimal strings. Assets remain flat and work orders keep the `data` wrapper.
Synthetic north/south fixtures reuse the same local IDs with distinct values
and return `.None` for absent keys or unknown organizations.

Work-order parity now also exposes `is_terminal`, alongside the ten canonical
wire states and the 18 allowed transitions out of all 100 ordered pairs.

### What we tested

Tested revision: working tree based on `79cefa6` on
`blood/service-domain-conversion`, using Blood 0.0.23, Clang 21.1.8 and Python
3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| Native tests | 57 passed, including positive tenant-shaped reads for all four plugins, missing `.None` behavior, direct denial after discovery after grant or selection changes, dependency failure, conformance for both new bindings, and the 10-state/100-pair work-order matrix |
| [Contract tests](tests/contracts.py) | 22 passed, including location/part response shapes, manifest descriptor fields, partial installs, tampered manifests, absent keys, denied/partial sessions and four-plugin conformance output |
| `blood build app.main -o out/sip` | succeeded |

Limitations: the new plugins remain read-only synthetic single-record lookups.
They do not implement list, hierarchy traversal, pagination, writes, inventory
updates or database persistence, and part decimal values are fixed strings.
Locations reuse `asset:read` as the Rust service does; no separate
`location:read` grant is introduced.

## 27 December 2026 · OBS-006 diagnostic artifacts and support bundles

Added the replaceable [support-bundle package](bundle/lib.blood) and
[guide](BUNDLES.md), outside kernel startup and disabled by default. The
package provides host-owned artifact providers and structured diagnostic
records for crash reports, stack traces, service health, plugin diagnostics and
log summaries; raw log text, stack bodies, paths and payloads are not
representable. Validated operational events and artifact records are filtered
by tenant/schema **before** bundling or hashing. Other-tenant events and their
counts are omitted, and marker-bearing invalid records are dropped without
retaining bytes.

The kernel gained one shared policy helper,
`tenant_access_allowed(policy, session, permission, target, current)`, and
`audit_read_allowed` now delegates to it. Support bundles require role
`support` or `admin` plus `support:export` and the shared active/stale-session,
organization and same-tenant checks. Viewer/unknown roles, missing permission,
stale/inactive/foreign sessions and cross-tenant targets are denied with no
bundle written.

Bundles enforce explicit per-artifact/event/record/content/total byte limits
(fail closed with `.TooLarge`), a bounded TTL from 1 second through
`max_ttl_seconds` (default config disabled), canonical UTC created/expires
timestamps, deterministic sorted JSON, per-artifact SHA-256 checksums, a
content hash and a manifest hash. `verify`/`verify_encoded` check canonical
encoding, hashes, event allowlist/tenant/canonical form, artifact content,
counts, bundle ID derivation, TTL consistency and expiry (returning `.Expired`
at or after expiry and `.Tampered` before expiry when integrity fails).
`write`/`read_verify` provide a local bounded file adapter. Checksums detect
corruption and tampering of an existing bundle; they are not signatures.

The app wires `./out/sip bundle-demo DIR` with fixed synthetic time so its JSON
report, bundle file and audit record are deterministic. Bundle creation runs
inside `kernel.commit_with_audit` with the existing [durable audit
adapter](audit_store/lib.blood), so the file is written only after the
`support_bundle.create` audit record commits. Audit remains separate from
bundle contents. The CLI demo also demonstrates role denial, expiry,
tamper detection, tenant/marker isolation and bounded output, and supports
narrowing-only `SIP_DEMO_ROLE`/`SIP_DEMO_SESSION` controls.

### What we tested

Tested revision: working tree based on `79cefa6` on
`blood/obs-006-support-bundles`, using Blood 0.0.23, Clang 21.1.8 and Python
3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
./out/sip bundle-demo /tmp/sip-bundle-demo
SIP_DEMO_ROLE=viewer ./out/sip bundle-demo /tmp/sip-bundle-denied
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| Native tests | 59 passed (6 new bundle tests), covering disabled defaults/invalid bounds, deterministic filtered output and tenant/marker isolation, role/permission/stale/foreign/cross-tenant denial, expiry and manifest/event/artifact tamper detection, bounded event/artifact/record/byte failures, and MemFs file verify/tamper/expiry |
| [Contract tests](tests/contracts.py) | 20 passed, including deterministic CLI output/file bytes, manifest/artifact hashes, tenant isolation, audit record, denied role/session/no directory, unknown-role fail-closed and package dependency/capability isolation |
| `blood build app.main -o out/sip` | succeeded |

Limitations: local checksum bundles only (no signature, encryption or remote
upload), structured metadata-only records (no raw crash dumps or log bodies),
fixed synthetic demo time, single local file adapter and no background TTL
deletion sweep. No stored SQL migration is involved; rollback is removing the
optional package/composition/files.

## 26 December 2026 · OBS-007 scoped diagnostics and trace explorer

Added the explicit, opt-in [diagnostics package](diagnostics/lib.blood) and
[CLI demo](app/main.blood) for tenant-scoped timeline and trace queries over
local validated events and verified audit records. It is disabled by default
in `diagnostics.Config`, wired only to `./out/sip diagnostics-demo DIR`, and
not connected to core plugin dispatch or startup. The kernel does not depend
on it; storage remains the replaceable `audit_store` chain plus a bounded
per-tenant local event JSONL reader.

The package reuses `kernel.Event`, `kernel.validate`,
`kernel.audit_read_allowed`, the SDK traceparent contract and `audit_store`
tenant verification. Authorization requires an active non-stale session,
matching host policy organization, `diagnostics:read`, and a host-resolved
current tenant equal to the target; audit records require `audit:read`
separately. Timeline ordering is deterministic (UTC instant, kind, sequence,
event ID), trace trees link records by trace ID and span ID under a trace root,
and cursor tokens are length/format/digest bounded and bound to tenant, filter
and page limits. Refusals, invalid requests and foreign-tenant targets return
the same empty unavailable structure with no total counts; authorized foreign
and unknown trace queries are also indistinguishable. Invalid event logs,
truncated tails and tampered audit chains fail closed without echoing marker
payloads.

### What we tested

Tested revision: working tree based on `79cefa6` on
`blood/obs-007-diagnostics-api`, using Blood 0.0.23, Clang 21.1.8 and Python
3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
./out/sip diagnostics-demo /tmp/sip-diagnostics-demo
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| Native tests | 60 passed (53 prior plus 7 diagnostics tests covering disabled defaults/config bounds, permit/deny/stale/foreign/tenant-target refusal, ordered bounded pagination and token tampering, cross-tenant count/existence non-disclosure, deterministic trace tree linking and pagination, fail-closed malformed/tamper markers, scan truncation and allowlisted fields) |
| [Contract tests](tests/contracts.py) | 20 passed, including deterministic `diagnostics-demo` output, fixed timeline order, cross-tenant hiding, trace linking/counts and package capability/dependency isolation |
| `blood build app.main -o out/sip` | succeeded |
| `./out/sip diagnostics-demo /tmp/sip-diagnostics-demo` | `status: ok`, 3 timeline pages / 5 items, all permit-deny, non-disclosure, pagination, trace-link/pagination/isolation and audit-separation checks true |

Limitations: local file-backed reference read API only, with no HTTP transport,
database query adapter, automatic event ingestion, retention/export bundles,
alerts, diagnostics assistant or offline bundle viewer. Version-1 events and
audit records carry only their own span context, so trace trees link by trace
ID and span ID without inventing parent span IDs. No SQL migration or stored
schema change is involved; rollback removes the package, demo command and
synthetic local files.

## 28 December 2026 · OBS-008 optional diagnostics assistant

Added the replaceable [assistant package](assistant/lib.blood) and a host-owned
`kernel.diagnostics_read_allowed` check. The assistant is optional and disabled
by default, has no network/filesystem capability and never exposes a mutation
or remediation path. `Assistant.new` requires explicit configuration and an
injected `Provider` plus tenant-scoped `EvidenceSource`; the default local
provider and fixture adapter are deterministic and need no real model.

`Assistant.ask` authorizes the host-selected target/current tenant references
through the kernel (active non-stale matching session plus `diagnostics:read`)
before reading evidence, validates evidence tenant/schema fields, bounds the
question, evidence count/text and answer size, and verifies every provider
citation against the authorized evidence set. Answers without verified
citations become `insufficient_evidence` with "Cannot answer" and empty
citations; grounded answers include structured event/trace/record citations and
cite them in text. Untrusted log text is data only: the synthetic fixture
includes prompt injection and a fake citation, and the synthetic provider
neither obeys nor echoes instructions. Integration is limited to the workspace,
app composition dependency, `./out/sip assistant-demo` CLI demo, native tests
and contract tests; existing kernel events and plugins are unchanged.

### What we tested

Tested revision: working tree based on `79cefa6` on
`blood/obs-008-diagnostics-assistant`, using Blood 0.0.23, Clang 21.1.8 and
Python 3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
./out/sip assistant-demo
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| Native tests | 62 passed, including 8 assistant tests for default disablement, explicit enable/provider injection, grounded citations, insufficient evidence, cross-tenant/stale/foreign/unprivileged denial, misleading log/injection handling, bounded inputs/outputs and read-only results |
| [Contract tests](tests/contracts.py) | 20 passed, including the five-scenario CLI demo, grounded citations, cross-tenant denial, injection non-echo and read-only package isolation |
| `blood build app.main -o out/sip` | succeeded |

Limitations: synthetic provider and fixture evidence adapter only; no real
model, embeddings, persistent evidence store, network adapter, alerting or
offline viewer. Production evidence adapters and model providers must preserve
the same kernel authorization, tenant filtering, grounding, bounds and
read-only boundaries. No stored schema or SQL migration changes are involved.

## 28 December 2026 · OBS-009 optional anomaly alerting and SIEM/notification export

Added the replaceable [alerts provider](alerts/lib.blood), outside SIPcore and
disabled by default. It is not wired into the kernel; the host retains event
validation, redaction and opaque tenant references, and the package performs no
network I/O. Disabled alerting does no validation or state work, and adapter
failure or disconnect never blocks ordinary host reads (proved by both package
and host invocation tests).

Deterministic bounded anomaly rules cover per-tenant tumbling-window denied and
failure bursts plus slow lookups, emitting stable allowlisted codes
(`alert.denied_burst`, `alert.failure_burst`, `alert.slow_lookup`), severities
and group IDs (`alert:<tenant_ref>:<code>`). Repeated triggers group under the
same ID and deduplicate within a cooldown/window while accumulating grouped
counts for the next emission. Alerts carry only an exact eight-field allowlisted
schema with canonical UTC time, optional W3C traceparent correlation and opaque
references; invalid, oversized, marker-bearing and tenant-overflow events never
affect rules or queues.

The bounded tenant-aware queue enforces global and per-tenant alert quotas,
tenant cardinality, alert byte caps and deterministic DropNewest/DropOldest
retention. A replaceable `Adapter` interface separates SIEM and notification
adapters behind explicit destination/tenant/kind/grant authorization; tests use
synthetic connected, disconnected, partial-once and recover-on-third adapters
with no network. Retry/backoff, batches, attempts, partial-prefix removal,
adapter health and graceful shutdown are bounded, and failure processing never
re-enters evaluation. Remediation is proposal-only: explicit approval is always
required, approvals bind alert/tenant/action/resource/actor/expiry, and this
slice exposes no automatic execution or write path (`remediation_decision`
returns only `ApprovalRequired` or `RequiresManualExecution`).

`./out/sip alerts-demo` runs the deterministic synthetic scenario showing the
disabled default, grouping/dedup, tenant isolation, bounded disconnected SIEM
retry/drop, notification delivery for the other tenant, an ordinary read
succeeding while disconnected, and proposal-only remediation.

### What we tested

Tested revision: working tree based on `79cefa6` on
`blood/obs-009-alerting`, using Blood 0.0.23, Clang 21.1.8 and Python 3.14.4 on
Linux x86-64. From `blood/`:

```sh
./verify.sh
./out/sip alerts-demo
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| Native tests | 66 passed (12 alerts tests plus prior host/manifest/collector/audit coverage), including disabled default, deterministic rules, strict schema/trace, grouping/dedup/window, quota/retention/cardinality bounds, tenant isolation/redaction, adapter disconnect/backoff/partial/recovery/shutdown, bounded repeated triggers and no remediation execution |
| [Contract tests](tests/contracts.py) | 20 passed, including `alerts-demo` deterministic output/redaction and package dependency/capability isolation |
| `blood build app.main -o out/sip` | succeeded |
| `./out/sip alerts-demo` | schema 1, disabled default, 4 generated / 4 accepted / 2 deduplicated, 1 delivered / 3 dropped delivery, tenant groups 2 and 1, ordinary read ok, approval required and manual-only with automatic execution unavailable |

Limitations: in-memory only; fixed built-in rule set (no configurable rule
language); no durable spool, network/OTLP/SIEM transport, background scheduler
or configuration loading; no SQL migration. External adapters and an explicit
host-owned remediation execution workflow with durable approval/audit remain
future work. Rollback is removing the package, app composition/demo command and
workspace/package entries; the kernel and ordinary reads are unchanged.

## 28 December 2026 · OBS-010 offline diagnostics viewer

Added the optional replaceable [viewer package](viewer/lib.blood) and its
documentation in [VIEWER.md](VIEWER.md). It consumes synthetic version-1
support-bundle/diagnostics artifacts (OBS-006/OBS-007 sibling packages are not
present in this branch), verifies a canonical length-prefixed SHA-256 manifest
hash, rejects tampered/expired/future-dated bundles, enforces offline tenant
and exact section allowlists, and prevents cross-tenant bundle or section
exposure. It depends on no kernel, SDK, storage, network or model and declares
`caps: []` with no package dependencies; removing the package and app commands
leaves telemetry, collector and audit unchanged.

Renderer output is bounded in raw bundle size, section count, per-section size
and final output bytes. Terminal output neutralizes control/escape bytes; the
self-contained HTML artifact has inline CSS, a restrictive CSP, no script or
external URL, escapes all bundle values, and closes cleanly when truncated.
The app adds `viewer-demo [FIXTURE_DIR] [OUT_HTML]` (runs valid, expired,
tampered, cross-tenant bundle/section, forbidden section, escaping and bounds
checks over synthetic fixtures and writes the HTML artifact) and
`viewer-render BUNDLE TENANT SECTIONS NOW FORMAT [OUT]` for bounded local
fixture reading. Rejections emit only stable codes, never bundle content.

### What we tested

Tested revision: working tree based on `79cefa6` on
`blood/obs-010-offline-viewer`, using Blood 0.0.23, Clang 21.1.8 and Python
3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
./out/sip viewer-demo
./out/sip viewer-render tests/fixtures/obs-010/valid.json 1 summary,logs 2026-12-26T12:00:00Z text
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| Native tests | 59 passed (6 viewer tests plus prior host/collector/audit coverage) |
| [Contract tests](tests/contracts.py) | 20 passed, including viewer demo/CLI fixtures, expiry/tamper/cross-tenant rejection without content leaks, escaping, bounds, CSP/self-contained HTML and package isolation |
| `blood build app.main -o out/sip` | succeeded |

Limitations: local access context is caller-supplied rather than authenticated;
the minimal schema awaits real OBS-006/OBS-007 exports; no interactive search,
trace drilldown UI, browser server, bundle generator, alerts, assistant,
signature/WORM storage, or SQL migration. SHA-256 relies on early unaudited
compiler crypto. Rollback removes the viewer package, app commands, fixtures
and tests.

## 28 December 2026 · Standalone empty host and durable lifecycle

Implemented the standalone host/lifecycle slice from roadmap sections 2 and 3
([#27](https://github.com/jesseakc/sip/pull/27), [#64](https://github.com/jesseakc/sip/pull/64),
[#100](https://github.com/jesseakc/sip/pull/100)). The shared [host runtime](host/lib.blood)
runs three explicit compositions with the same kernel enforcement and readiness
code: `out/sip-host` links no domain package, `out/sip-assets` links only assets
and `out/sip` is the existing two-plugin demo. The minimal package depends only
on `sdk`, `kernel`, `manifest` and the replaceable `state_store` adapter. The
demo-only `transitions` command and concrete plugin/collector/audit
registrations remain outside that build. `blood pkg why kernel` shows the kernel
is reached only through `sdk`, and `blood pkg why assets` shows `host` never
pulls assets into the graph.

The kernel now owns pure durable selection and lifecycle rules; the replaceable
[local JSON adapter](state_store/lib.blood) persists installation records,
per-tenant selections and grants, removal decisions and the previous snapshot
without any storage import in the kernel. Transitions cover install, enable,
disable, compatible upgrade, rollback, remove with explicit preserve/purge and
tenant selection/grant changes. Incompatible API/plugin versions, dependency
cycles, missing dependencies, permission expansion, capability changes and
removal while depended on are rejected without mutating the last compatible
state. Failed upgrades and missing handlers fail closed; rollback restores the
prior version, tenants and grants. Readiness is recomputed on every discovery,
dispatch and health check from current compiled bindings, manifest descriptors,
plugin telemetry health, provider probes, durable selections and actor
permissions; provider probes support optional degradation and required-service
failure. Corrupt or invalid state is never overwritten or replaced by defaults.

### What we tested

Tested revision: working tree based on `79cefa6` on
`blood/host-lifecycle-empty`, using Blood 0.0.23, Clang 21.1.8 and Python
3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| Native tests | 62 passed, including the 7 new lifecycle/readiness tests and 2 state adapter tests |
| [Contract tests](tests/contracts.py) | 22 passed, including offline empty host health/catalog/refusal, three compositions, durable restart/rollback/grants, explicit removal decisions, missing handler, corrupt state and dependency graph assertions |
| `blood build app.main -o out/sip` | succeeded, 1,149,264 bytes |
| `blood build host.main -o out/sip-host` | succeeded, 1,001,808 bytes |
| `blood build asset_host.main -o out/sip-assets` | succeeded, 1,014,096 bytes |

Limitations: handlers remain trusted statically linked Blood code; the local
state adapter is a single-writer JSON file without locking, encryption or SQL/
RLS; `purge` records the operator decision because no plugin data store exists
yet; provider probes are in-process function pointers; production identity,
OIDC, database migrations, live code upgrades and external transports remain
planned. No external service is required.

## 28 December 2026 · Provider configuration and readiness gate

Added the [providers package](providers/lib.blood) implementing the provider
configuration behavior from [docs/deployment/providers.md](../docs/deployment/providers.md)
and PR #104 in Blood. The package has `caps: []`, depends only on the pinned
TOML reader, and owns typed local/remote/disabled modes, strict capability/key
validation, deployment defaults → file → `SIP_PROVIDERS__*` precedence, scoped
deployment → installation → tenant → request override ordering, and a typed
`SecretReference` (`env:NAME` / `file:/path`) resolved through a replaceable
`SecretProvider` into `SecretValue`s with only an explicit expose helper.

Host safety rules are enforced in [runtime.blood](providers/runtime.blood) and
[validation.blood](providers/validation.blood): required missing/malformed
dependencies or secrets fail validation/startup and block protected work;
optional failures warn and disable only dependents; a configured capability is
not operational until its readiness probe passes; and failed probes never fall
back to another destination. [diagnostics.blood](providers/diagnostics.blood)
builds redacted reports and restart requirements without secret values or
private paths (file references render as `file:[REDACTED]`, remote URL userinfo,
path, query and fragment are removed, and malformed references never echo the
input).

This belongs in the host because every entry point must apply the same
precedence and fail-closed readiness gate; delegating it to a plugin would let
another plugin bypass required-service or no-fallback guarantees. Provider
clients and real probes remain replaceable adapters. The app exposes
`./out/sip providers-demo` and `providers-config PATH`; the latter reads real
TOML/environment/mounted secrets through host adapters and a deterministic
synthetic probe selected by `SIP_PROVIDER_PROBE`.

### What we tested

Tested revision: working tree based on `79cefa6` on
`blood/provider-configuration`, using Blood 0.0.23, Clang 21.1.8 and Python
3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
./out/sip providers-demo
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| Native tests | 78 passed (25 new providers tests plus prior host/manifest/collector/audit coverage) |
| [Contract tests](tests/contracts.py) | 22 passed, including CLI demo, real env/file secret resolution, override source attribution, required/optional failure exit codes, failed-probe no-fallback and leak checks |
| `blood build app.main -o out/sip` | succeeded |

Limitations: outbound remote provider clients are not wired; readiness probes
in the CLI are deterministic synthetic adapters; secrets resolve once at
start-up so rotation needs a restart; listener/TLS settings are tracked only as
restart requirements. No stored data or SQL migrations change.

## 28 December 2026 · Identity, session and tenant boundaries

Added the replaceable local [identity adapter](identity/lib.blood), composing
with `kernel.Session`/`kernel.Policy` without kernel imports of concrete identity
state. It verifies active accounts and memberships, the six-role RBAC matrix
from `sip-auth` (Admin-only wildcard), session epochs, access/refresh token
purpose, logout/revocation, restricted origins, trusted-proxy/HTTPS assumptions
and single-use bootstrap configuration. Denials use stable internal reasons and
one public `unavailable` code.

Extended `kernel.Session` with defense-in-depth membership/revocation/purpose and
trusted-reference fields, added wildcard-aware permission checks, an explicit
direct entry point and a tenant/actor/epoch-scoped `ResultCache` consulted only
after fresh readiness checks. Every guarded path (dispatch, direct, cached,
background job) re-resolves identity state and selects the tenant policy from
the verified session organization. The CLI adds `access TOKEN CAPABILITY KEY`
and `identity-demo`; existing fixture commands remain compatible.

### What we tested

From `blood/`:

```sh
./verify.sh
./out/sip identity-demo
./out/sip access north-admin-access sip_assets_get A1
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| Native tests | 66 passed, including 13 identity tests: active/stale/inactive/wrong-purpose/foreign/wrong-role/logout/epoch-bump/revocation, all four access paths with trap zero-handler proof, tenant-scoped cache/no leakage, role changes, origin/proxy/bootstrap boundaries, duplicate-record/missing-policy denial |
| [Contract tests](tests/contracts.py) | 20 passed, including `access` token-derived tenant/actor events, public refusal redaction and `identity-demo` path matrix |
| `blood build app.main -o out/sip` | succeeded |

Limitations: synthetic in-memory accounts/tokens only; no cryptographic JWT
verification, password hashing, OIDC/Entra, refresh rotation/replay detection,
HTTP/CORS middleware, PostgreSQL adapter, transaction-local RLS or staging
deployment proof. Existing legacy `list`/`get` fixture selection remains
synthetic and is not an authentication path.

## 26 December 2026 · OBS-005 durable security audit

Added the kernel-owned [audit contract](kernel/audit.blood) and replaceable
[durable local adapter](audit_store/lib.blood), separate from the disposable
telemetry collector (the collector rejects `.SecurityAudit` export).

Kernel-owned invariants: versioned 12-field allowlisted record schema
(`schema_version = 1`), stable of-record `audit:<tenant_ref>:<sequence>` event
IDs, semantic validation of UTC timestamps/trace context/stable action and
resource codes/outcomes, deterministic SHA-256 hash chaining including
`prev_hash`, strict serialized-record validation, fail-closed
`commit_with_audit` gate (invalid draft or failed/unavailable append means the
mutation closure never runs), and tenant-scoped `audit_read_allowed` requiring
an active non-stale session, `audit:read` permission and matching non-zero
tenant reference. These belong in the kernel because a plugin could skip or
misreport mandatory audit obligations; storage/file format remains replaceable.

The local adapter writes per-tenant JSON-lines files with verified contiguous
sequences and genesis hash, re-reads/revalidates the bounded (1 MiB) chain on
every append/read, uses atomic durable `.Stable` writes, and refuses to append
to or overwrite tampered/truncated evidence. It provides tenant-scoped
`read_authorized` and durable `export_authorized`; cross-tenant/missing
permission/stale sessions are denied. `./out/sip audit-demo DIR` runs a
synthetic protected mutation end to end.

### What we tested

Tested revision: working tree based on `59cfb4b` on
`blood/obs-005-security-audit`, using Blood 0.0.23, Clang 21.1.8 and Python
3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
./out/sip audit-demo /tmp/sip-audit-demo
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| Native tests | 53 passed, including strict audit schema/tamper, access/RBAC denial, fail-closed mutation zero-execution, durable chain, tenant-isolated authorized export and incident preservation |
| [Contract tests](tests/contracts.py) | 19 passed, including durable CLI chain across invocations, tamper rejection preserving file, blocked-directory sink failure and package capability/dependency isolation |
| `blood build app.main -o out/sip` | succeeded |

Limitations: local single-writer per-tenant file adapter only; no SQL
migration, external WORM/signature export, multi-writer locking, archival
retention or automatic emission from future write endpoints. No external
service is required.

## 26 December 2026 · OBS-004 bounded telemetry collection

Added the replaceable [collector package](collector/lib.blood), wired only into
a synthetic composition-root stress command. It remains outside the kernel:
the host keeps strict event validation/redaction (collector rejects anything
failing `kernel.validate` before buffering), tenant identity and consent
authorization. No network exporter or external service is added; collection is
disabled by default and external transmission requires an explicit
host-issued `ExportAuthorization` matching destination, tenant scope and
operational category (security audit is rejected as a separate obligation).

The collector enforces explicit global and per-tenant event/byte limits,
maximum event size, bounded tenant cardinality, deterministic DropNewest
(default, preserving existing entries and isolating noisy tenants) or
DropOldest retention, bounded batch delivery, per-tenant exponential backoff
and max attempts, partial-prefix delivery accounting, aggregate exporter
health, dropped/evicted counters, bounded graceful shutdown and no recursive
telemetry generation. A deterministic synthetic exporter injects connected,
disconnected, partial-once and recover-on-third behavior. Tests cover disabled
collection, both limit types independently, oversized/malformed/marker events,
both retention policies, tenant quota exhaustion and isolation, consent
destination/category/scope/revocation, bounded retries/backoff, partial recovery
without duplicate accepted delivery, failure isolation, shutdown deadline/
disconnect, and sustained volumes 50/200/500/1000 with accounting invariants.

### What we tested

Tested revision: working tree based on `5cc342b` on
`blood/obs-004-bounded-collection`, using Blood 0.0.23, Clang 21.1.8 and
Python 3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
./out/sip collector-stress
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| Native tests | 45 passed (11 collector tests plus prior host/manifest coverage) |
| [Contract tests](tests/contracts.py) | 18 passed, including stress bounds/shutdown invariants and package dependency isolation |
| `blood build app.main -o out/sip` | succeeded |
| Synthetic stress (16 events / 4096 byte cap) | Occupancy held at 16 events / 2576 bytes across 50/200/500/1000 volumes; submit time ~0.10/0.34/0.87/1.73 ms; 16 exported and 34/184/484/984 evicted; no process RSS claim |

Limits: in-memory only in this slice; no durable spool, network/OTLP exporter,
sampling policy or production storage adapter. Measurement is a small synthetic
in-process run and is not a general performance claim.

## 26 December 2026 · Integrated OBS-001..003 review corrections

A fresh independent review of the combined `2a265fc`, `7874c39` and `de58484`
work found trust-boundary and enforcement gaps despite the passing suite. The
settled corrections are:

- **Diagnostics:** removed the caller-controlled `SIP_DIAGNOSTICS=trusted`
  environment gate. `kernel.invoke` now returns only the public outcome;
  detailed outcomes require the explicit host-owned `kernel.invoke_detailed`
  API for a future authorized trusted sink. The CLI never emits detailed codes
  and an environment variable cannot enable them.
- **Mandatory telemetry:** kernel discovery/refusal now enforces descriptor
  invariants plus `sdk.telemetry_usable`, requiring telemetry interface version
  1, exact stable error mappings and valid non-unavailable health on every
  call. Uninstrumented/nonconforming bindings are hidden and refused with zero
  handler execution; conformance remains a stronger static/behavioral CI check.
- **Trace compliance:** split canonical output validation from incoming W3C
  parsing. Higher versions `01`..`fe` parse their fixed prefix and downgrade
  to version `00`; trailing extension fields are tolerated; `ff` remains
  forbidden; reserved flags are stripped to the sampled bit; root traces start
  unsampled (`00`).
- **Clock labeling:** the CLI report is explicitly a synthetic reference
  comparison (`source`, `measured: false`, nullable offsets), uses
  `SIP_SYNTHETIC_REFERENCE_TIME`, ignores the old variable, and documents a
  separate trusted-adapter `measure_clock_offset` contract with monotonic
  uncertainty. No measured synchronization is claimed.
- **Zero-handler proof:** added a trap handler that aborts the test if invoked
  even if its result were discarded, alongside the sentinel handler.
- **Conformance depth:** sinks now validate signal kind, exact code, metric
  value, traceparent and audit record; wrong-kind/constant-code/wrong-value
  mutations are rejected. Descriptor invariants are shared with kernel
  readiness and `enabled_by_default = false` is enforced. SDK package
  dependency isolation is tested directly.
- **Trusted refs:** emitted `tenant_ref`/`actor_ref` derive from the synthetic
  session context rather than the caller's requested fixture argument.

### What we tested

Tested revision: working tree based on `de58484` on
`blood/obs-001-event-contract`, using Blood 0.0.23, Clang 21.1.8 and Python
3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| [Host tests](app/host_tests.blood) | 34 native tests passed, including trap non-execution, runtime telemetry gate, future-version/flags tracecases, conformance content mutations and clock sample uncertainty |
| [Contract tests](tests/contracts.py) | 17 checks passed, including env diagnostic escalation attempts, public indistinguishability, synthetic clock labels/null fields and future trace versions |
| `blood build app.main -o out/sip` | succeeded |

### Targeted mutation evidence

In an isolated detached worktree at `4783eb6`, each mutation was applied alone,
tested, and reverted:

| Mutation | Result |
| --- | --- |
| Remove the permission-grant check in `kernel.ready` | 5 native tests failed, including revocation and the trap-handler zero-execution test |
| Skip `sdk.telemetry_usable` in kernel readiness/refusal | 1 native test failed (uninstrumented/nonconforming dispatch blocked) |
| Reject W3C future versions in `sdk.parse_traceparent` | 1 native test failed (future-version/flags normalization) |
| Make the conformance log sink accept any signal | 1 native test failed (wrong signal kind/content rejected) |
| Call `kernel.invoke_detailed` from the public CLI | 6+ contract checks failed (detailed outcome codes exposed instead of `unavailable`) |

## 26 December 2026 · OBS-003 plugin telemetry SDK and conformance

The native SDK now defines stable error codes, health, log/metric/trace signals
and a separate audit sink/record in [sdk/telemetry.blood](sdk/telemetry.blood).
Codes are stable lowercase allowlisted identifiers, traces require valid W3C
context and audit delivery cannot be confused with log or trace signals.
The shared W3C trace parser/validator moved into [sdk/trace.blood](sdk/trace.blood)
so host events and plugin traces use one implementation. Plugins still depend
only on `sdk`; there is no kernel, storage, database or collector dependency.

`Binding` gained an optional telemetry interface. Existing bindings remain
source-compatible with `.None` for incremental migration, while
`sdk.check_conformance` rejects unmigrated `interface_version = 0` or `.None`.
Both shipped plugins now provide explicit health and telemetry hooks through
the SDK helpers. The reusable harness checks descriptor, capability,
permissions, dependencies, synthetic lookup JSON/absence, interface version,
health, stable error texts, logs, metrics, traces and audit using accept/reject
sinks and invalid inputs. `./out/sip conform` runs the same harness over the
two shipped plugins.

### What we tested

Tested revision: working tree based on `7874c39` on
`blood/obs-001-event-contract`, using Blood 0.0.23, Clang 21.1.8 and Python
3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| [Host tests](app/host_tests.blood) | 31 native tests passed, including both shipped bindings and an independent binding passing conformance, incompatible bindings rejected, stable code/health validation and hook sink checks |
| [Contract tests](tests/contracts.py) | 16 checks passed, including CLI conformance output for both shipped plugins |
| `blood build app.main -o out/sip` | succeeded |

No stored data or SQL migration changes are involved. Automatic host readiness
enforcement for plugin health, remote plugin transport, collector storage and
durable audit remain open under the wider lifecycle and OBS work.

## 26 December 2026 · OBS-002 clocks and trace propagation

The Blood host now parses an incoming W3C `TRACEPARENT` context, preserves its
trace ID and sampled flag, and emits a new non-zero child span ID in the event.
Malformed, reserved-version, zero-ID, non-canonical or extended context is
ignored and starts a local trace without echoing the raw value. Trace creation
failure still yields `traceparent: null` without changing the result or access
decision. Repeated invocations do not reuse trace state.

Clock health is an optional, offline diagnostic in [kernel/clock.blood](kernel/clock.blood)
surfaced by `./out/sip clock`: `unknown` without a reference clock, or
`healthy`/`degraded`/`skewed` from an RFC 3339 `SIP_REFERENCE_TIME` with
configurable thresholds. Invalid thresholds or reference values exit `2`
without echoing input. `observed_at` remains canonical UTC and `duration_ns`
comes from the monotonic timer, so wall-clock skew cannot reverse durations.

### What we tested

Tested revision: working tree based on `2a265fc` on
`blood/obs-001-event-contract`, using Blood 0.0.23, Clang 21.1.8 and Python
3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| [Host tests](app/host_tests.blood) | 28 native tests passed, including clock classification, signed offset extremes, trace parsing, child span creation and invalid trace flags |
| [Contract tests](tests/contracts.py) | 15 checks passed, including parent-to-host trace links for permit and deny, malformed context, out-of-order parent records, clock skew/health and invalid configuration |
| `blood build app.main -o out/sip` | succeeded |

Cross-service propagation, collector delivery and sequence IDs for ordered
event streams remain open under [#75](https://github.com/jesseakc/sip/pull/75)
and later OBS work. The version-1 event envelope is unchanged; the parent span
identity stays in the parent record and links by trace ID.

## 26 December 2026 · OBS-001 independent review corrections

A fresh independent review of `4bee1fc` and `e64a945` found the authorization
paths fail closed but rejected the event validation and evidence claims.
`kernel.validate` checked only field names, was never called by the executable,
and accepted wrong types, invalid timestamps, non-W3C trace contexts, reserved
trace flags and trailing data. The CLI also wrote detailed refusal outcomes
directly to caller-readable stderr, and the tests did not prove blocked calls
executed zero handler code or exercise denied/stale outcomes through the CLI.

The corrections make validation check the exact allowlist, types, semantic
values, canonical UTC timestamps, W3C traceparent version/flags/identifiers and
absence of trailing data. The executable validates every encoded event before
emission and drops invalid diagnostics without affecting the lookup result.
The default public event now uses one indistinguishable `unavailable` refusal
code; detailed codes require the explicit trusted diagnostic setting
`SIP_DIAGNOSTICS=trusted`. Instrumented sentinel handlers return a recognizable
success for every key, so exact outcome/data assertions prove denied, stale,
inactive, cross-tenant, disabled-dependency and unknown calls never reach them.
Synthetic test-only session selection is limited to narrowing access, and trace
failure is testable end to end.

### What we tested

Tested revision: working tree based on `e64a945` on
`blood/obs-001-event-contract`, using Blood 0.0.23, Clang 21.1.8 and Python
3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| [Host tests](app/host_tests.blood) | 25 native tests passed, including strict event validation, trace normalization, sentinel non-execution and race-free discovery checks |
| [Contract tests](tests/contracts.py) | Ten checks passed, including public refusal indistinguishability, trusted redaction, denied/stale/foreign/inactive outcomes and trace failure independence |
| `blood build app.main -o out/sip` | succeeded |

The review confirmed no handler-execution bypass in the kernel authorization
path. Remaining external limits are unchanged: this is still a local synthetic
CLI with no real authentication, transport, collector or durable audit.

## 26 December 2026 · Local event contract

The host now validates every encoded lookup event against an explicit
eight-field allowlist and classifies refusals with stable outcome codes:
`ok`, `not_found`, `denied`, `stale_session`, `dependency_disabled` and
`unavailable`. Public behavior is unchanged: a refusal exits `1`, writes no
data to standard output and never reaches the plugin handler; only the stderr
diagnostic separates the policy reason. When trace creation fails, the event is
still emitted with `traceparent: null`.

The [event contract](EVENTS.md) records the fields, outcome semantics, redaction
rules and negative cases. Sanitized expectations live in
[expected_events.json](tests/expected_events.json). The change is confined to
the kernel, CLI tests and documentation; the Rust reference and web application
are untouched. No stored data or migration changes are involved because these
events are transient stderr diagnostics.

### What we tested

Tested revision: `4bee1fcdc0f7aba5a455cb8b578cfcab1a6a6cd9` on
`blood/obs-001-event-contract`, using Blood 0.0.23, Clang 21.1.8 and
Python 3.14.4 on Linux x86-64. From `blood/`:

```sh
./verify.sh
```

| Evidence | Result |
| --- | --- |
| `blood check` and `blood lint` | ok, zero lint findings |
| [Host tests](app/host_tests.blood) | 22 native tests passed, including outcome classification, trace failure, allowlist rejection and marker redaction |
| [Contract tests](tests/contracts.py) | Seven checks passed, including allowlist validation, sanitized expected events and stderr/stdout disclosure probes |
| `blood build app.main -o out/sip` | succeeded |

Negative coverage includes unknown, duplicate, missing and malformed event
fields; denied, missing, stale-session, disabled-dependency and unknown-
capability outcomes; and synthetic markers in keys, capabilities, permissions,
environment credentials and handler responses. Blocked calls returned no data
and no handler output.

### Still open

Cross-process trace propagation ([#72](https://github.com/jesseakc/sip/pull/72)),
plugin SDK conformance ([#73](https://github.com/jesseakc/sip/pull/73)), bounded
collection ([#75](https://github.com/jesseakc/sip/pull/75)), durable security
audit ([#76](https://github.com/jesseakc/sip/pull/76)) and Blood CI on a clean
runner ([#57](https://github.com/jesseakc/sip/pull/57)) remain planned. No
production collector, audit sink or cross-process trace is claimed.

## 25 December 2026 · SIPcore design decision

We chose Blood for the entire host and native SDK. The test for putting a feature in the core is whether a plugin could reasonably implement it. For example, an order's state transition belongs in the orders plugin. Checking that a revoked caller cannot invoke any handler belongs in the host.

The [decision record](SIPCORE.md) defines the boundary. The [execution plan](PLUGIN-CONTRACT.md) keeps the door open to other languages. The separate empty build, WebAssembly runtime and remote service adapter remain planned. This entry records a design decision and makes no change to the executable.

## 25 December 2026 · First public build

[Commit 769a5b1](https://github.com/jesseakc/sip/commit/769a5b17a0b8e89949499b11ce8ae303051a7786) added a native CLI, two linked plugins and a shared host. The first question was whether a work-order lookup could depend on assets without importing asset code.

The work-order plugin declares `sip-assets` in its [manifest](plugins/orders/plugin.toml). Its only direct package dependency is the [SDK](plugins/orders/package.blood). The host checks that the asset binding is available to the caller before exposing work orders. With only the asset manifest present, the caller can still read assets. A direct work-order call returns `unavailable`.

### What we tested

A fresh clone of the public branch passed `./verify.sh` on Linux x86-64 with Blood 0.0.23 and Clang 19.1.7. The compiler reported zero lint findings.

| Evidence | Result |
| --- | --- |
| [Host tests](app/host_tests.blood) and [manifest tests](manifest/parse_tests.blood) | 18 native tests passed, including stale grants, disabled dependencies, collisions and cycles |
| [Contract tests](tests/contracts.py) | Seven checks passed against the built executable, including all three existing manifests and all 100 work-order status pairs |
| [Migration integrity on GitHub](https://github.com/jesseakc/sip/actions/runs/51820443295) | The separate SQL migration suite passed on the first public commit |

The contract tests compare against source definitions and synthetic records. They do not establish database isolation, live HTTP compatibility or production readiness. The GitHub workflow currently covers SQL migrations. Contributors need to run the Blood verification script locally.

### How much disk did it use?

The executable was 606,008 bytes. The compiler cache occupied about 240 MiB immediately after the first full verification. Tracking the executable alone would miss most of the development footprint.

| Baseline run | Result |
| --- | ---: |
| Extracted Blood toolchain, excluding Clang | 245.2 MiB |
| First verification with empty cache, including package fetch | 42.1 s |
| Repeat verification with warm cache | 1.7 s |
| Blood cache after first verification | 240.1 MiB |
| Blood cache after five changed builds | 244.8 MiB |
| Blood cache after restoring the source and verifying | 245.5 MiB |

The [original measurement notes](MIGRATION.md#disk-and-build-measurements) describe the five edits. To record your own run, start in `blood/` and keep the toolchain and build profile fixed. The following Linux commands record the commit, tool versions, total verification time, executable bytes and cache allocation in KiB.

```sh
git rev-parse HEAD
blood --version
clang --version
time ./verify.sh
stat -c %s out/sip
du -sk "${XDG_CACHE_HOME:-$HOME/.cache}/blood"
```

Use an isolated environment for a cold run and repeat from the same directory for a warm run. Record any custom package cache separately. No shared caches need to be deleted. For a worktree comparison, measure the total across worktrees and count shared cache paths once. This experiment covers a small CLI. A comparable Rust workload has yet to be measured.

### Next experiment

Pass a trace across a process boundary for one permitted and one denied lookup. Verify that the trace links the operations, the codes distinguish outcomes and the events omit lookup keys and record contents. Track the contract in [#74](https://github.com/jesseakc/sip/pull/74), propagation in [#72](https://github.com/jesseakc/sip/pull/72) and plugin conformance in [#73](https://github.com/jesseakc/sip/pull/73).

### Reporting Blood issues

No upstream defect is claimed by this baseline. For a suspected compiler or library problem, follow the [reproduction guide](README.md#verify-and-report-compiler-issues). Future entries should link the tested SIP commit, list the toolchain and commands, and distinguish a local observation from a confirmed upstream issue or fix.
