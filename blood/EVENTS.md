# Local event contract

[Development log](DEVLOG.md) · [Architecture decision](SIPCORE.md) · [Roadmap](ROADMAP.md)

The Blood host emits one JSON diagnostic event for each `get` lookup. Public
results stay on standard output and diagnostic events stay on standard error.
Events describe host decisions only; they never carry request keys,
capabilities, permissions, organization or actor names, credentials or
response payloads.

This is the local OBS-001 contract slice. Cross-process trace propagation and
synthetic clock-offset reporting under OBS-002 are documented in
[TRACING.md](TRACING.md); plugin telemetry and conformance under OBS-003 are
documented in [SDK.md](SDK.md); bounded telemetry collection under OBS-004 is
documented in [COLLECTOR.md](COLLECTOR.md); durable security audit under
OBS-005 is documented in [AUDIT.md](AUDIT.md); the opt-in tenant-scoped
timeline and trace explorer under OBS-007 is documented in
[DIAGNOSTICS.md](DIAGNOSTICS.md); the optional, disabled-by-default read-only
diagnostics assistant under OBS-008 is documented in [ASSISTANT.md](ASSISTANT.md);
optional anomaly alerting, grouping/deduplication and SIEM/notification export
under OBS-009 are documented in [ALERTS.md](ALERTS.md); the optional OBS-010
offline diagnostics viewer is documented in [VIEWER.md](VIEWER.md).

## Envelope

Schema version `1` has exactly these allowlisted fields. `kernel.validate`
rejects unknown, duplicate, missing, malformed or trailing data, wrong field
types, invalid semantic values, non-canonical UTC timestamps and invalid
canonical trace contexts.

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | Envelope version, currently `1` |
| `traceparent` | string or `null` | Canonical W3C Trace Context `00-<32 lower hex trace>-<16 lower hex span>-<00 or 01 flags>` |
| `observed_at` | string | Canonical UTC observation time in RFC 3339 with a `Z` suffix |
| `duration_ns` | integer | Non-negative monotonic duration in nanoseconds |
| `tenant_ref` | integer | Opaque host-assigned tenant reference, positive |
| `actor_ref` | integer | Opaque host-assigned actor reference, positive |
| `operation` | string | Stable operation name, currently `plugin.lookup` |
| `code` | string | Stable outcome code from the table below |

The host emits only canonical version-00 trace contexts, normalizes trace flags
to the sampled bit and starts root traces unsampled (`00`). Incoming
`traceparent` parsing accepts the W3C future-version prefix rules separately
(see [TRACING.md](TRACING.md)). When trace creation fails or produces no valid
context, `traceparent` is `null`. The host still emits the event with every
other field intact, and does not refuse or alter the lookup because of trace
failure.

Serialization is deterministic for a fixed event: fields follow the struct
order above and version handling is explicit (`schema_version = 1`).

## Outcome codes and trust boundary

The detailed outcome codes are trusted diagnostics. Public refusals are
deliberately indistinguishable: the command returns exit code `1`, writes
nothing to standard output and exposes no handler data.

The local CLI is an untrusted caller boundary. It never emits detailed policy
outcomes: its event `code` is `ok` for an authorized read and `unavailable` for
every refusal or absent record. Setting an environment variable, header or
request parameter cannot enable detailed diagnostics. `kernel.invoke` returns
only the coarse public outcome by default; detailed outcomes are available only
through the host-owned `kernel.invoke_detailed` API for a future trusted
diagnostic sink, which must be configured and authorized by the host. That
trusted sink is not wired to caller-visible stderr in this prototype.

A blocked call never reaches the plugin handler. Two independent test
mechanisms prove this: a sentinel handler that returns a recognizable success
for every key, and a trap handler that aborts the test if invoked even when a
caller discards its result. Denied, stale, inactive, cross-tenant,
disabled-dependency, uninstrumented-plugin and unknown-capability calls execute
zero handler code.

Detailed trusted outcome codes are:

| Code | Kernel outcome | Meaning |
| --- | --- | --- |
| `ok` | `Found` | Authorized lookup returned a record |
| `not_found` | `Missing` | Authorized lookup found no record in the caller's tenant |
| `denied` | `Denied` | Active session lacks the capability permission, or the tenant did not select the plugin |
| `stale_session` | `StaleSession` | Inactive session, epoch mismatch, empty principal, or tenant/policy mismatch |
| `dependency_disabled` | `DependencyDisabled` | Plugin is disabled, unhealthy, uninstrumented, nonconforming, missing or mismatched metadata, or blocked by an unavailable dependency or cycle |
| `unavailable` | `Unavailable` | Unknown capability or ambiguous duplicate ID/capability registration |

The kernel recomputes readiness on every invocation; discovery results are
never trusted as grants.

## Redaction and validation

`kernel.Event` accepts only opaque numeric references and the outcome, not the
session, capability name, lookup key or reply data. The executable validates
the encoded event before writing it and drops an invalid diagnostic without
changing the lookup result or exit code; `eprintln` itself drops failed writes.
Mandatory host events are generated independently of plugin telemetry hooks, so
a failing plugin hook cannot suppress them. Tests assert that synthetic markers
in keys, capabilities, permissions, environment credentials and handler
responses never appear in raw stderr or decoded events.

Sanitized expected events live in
[tests/expected_events.json](tests/expected_events.json). Variable fields
(`traceparent`, `observed_at`, `duration_ns`) are validated by format and then
removed before comparing the deterministic fields.

The synthetic demo exposes test-only controls that can only narrow access or
suppress trace creation: `SIP_DEMO_SESSION=denied|partial|stale|inactive|foreign`
(unknown values fail closed) and `SIP_DEMO_TRACE=failed`. They are compiled
fixture controls, never authorization, and cannot grant a permission or select
a tenant other than the synthetic fixture.

Run the complete check from `blood/`:

```sh
./verify.sh
```

The negative coverage includes unknown, duplicate, missing, malformed,
wrong-type, out-of-range and trailing event data; invalid timestamps and trace
contexts; trace creation failure; denied, missing, stale-session, inactive,
cross-tenant, disabled-dependency, uninstrumented-plugin and unknown-capability
outcomes; public indistinguishability; environment-variable diagnostic
escalation attempts; and disclosure attempts through stdout, stderr,
environment variables, keys, capabilities and handler data.

No stored data or SQL migration changes are involved for this local event
slice: events are transient stderr diagnostics in this prototype.
