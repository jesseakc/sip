# Local event contract

[Development log](DEVLOG.md) · [Architecture decision](SIPCORE.md) · [Roadmap](ROADMAP.md)

The Blood host emits one JSON diagnostic event for each `get` lookup. Public
results stay on standard output and diagnostics stay on standard error. Events
describe host decisions only; they never carry request keys, capabilities,
permissions, organization or actor names, credentials or response payloads.

This is the local OBS-001 contract slice. Cross-process trace propagation and
clock health under OBS-002 are documented in [TRACING.md](TRACING.md);
plugin telemetry and conformance under OBS-003 are documented in
[SDK.md](SDK.md). Bounded collection and durable security audit remain planned
work under [#75](https://github.com/jesseakc/sip/pull/75) and
[#76](https://github.com/jesseakc/sip/pull/76).

## Envelope

Schema version `1` has exactly these allowlisted fields. `kernel.validate`
rejects unknown, duplicate, missing, malformed or trailing data, wrong field
types, invalid semantic values, non-canonical UTC timestamps and invalid trace
contexts.

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | Envelope version, currently `1` |
| `traceparent` | string or `null` | W3C Trace Context `00-<32 lower hex trace>-<16 lower hex span>-<00 or 01 flags>` |
| `observed_at` | string | Canonical UTC observation time in RFC 3339 with a `Z` suffix |
| `duration_ns` | integer | Non-negative monotonic duration in nanoseconds |
| `tenant_ref` | integer | Opaque host-assigned tenant reference, positive |
| `actor_ref` | integer | Opaque host-assigned actor reference, positive |
| `operation` | string | Stable operation name, currently `plugin.lookup` |
| `code` | string | Stable outcome code from the table below |

The host normalizes trace flags to the defined sampled bit and rejects non-zero
trace or span identifiers, versions other than `00`, non-lowercase hex and
reserved flag bits. When trace creation fails or produces no valid context,
`traceparent` is `null`. The host still emits the event with every other field
intact, and does not refuse or alter the lookup because of trace failure.

Serialization is deterministic for a fixed event: fields follow the struct
order above and version handling is explicit (`schema_version = 1`).

## Outcome codes and trust boundary

The detailed outcome codes are trusted diagnostics. Public refusals are
deliberately indistinguishable: the command returns exit code `1`, writes
nothing to standard output and exposes no handler data. A blocked call never
reaches the plugin handler; instrumented sentinel handlers prove that denied,
stale, inactive, cross-tenant, disabled-dependency and unknown-capability calls
execute zero handler code.

By default the CLI emits only the public outcome: `ok` for an authorized read,
and `unavailable` for every refusal or absent record. An untrusted caller
therefore cannot distinguish denial, a stale session, a disabled dependency,
an unknown capability or a missing key.

Detailed policy reasons are restricted to an explicitly trusted local diagnostic
sink. Set `SIP_DIAGNOSTICS=trusted` for the operator/test harness; a transport
adapter must never forward this diagnostic stream to a caller. The detailed
table is:

| Code | Kernel outcome | Meaning |
| --- | --- | --- |
| `ok` | `Found` | Authorized lookup returned a record |
| `not_found` | `Missing` | Authorized lookup found no record in the caller's tenant |
| `denied` | `Denied` | Active session lacks the capability permission, or the tenant did not select the plugin |
| `stale_session` | `StaleSession` | Inactive session, epoch mismatch, empty principal, or tenant/policy mismatch |
| `dependency_disabled` | `DependencyDisabled` | Plugin is disabled, unhealthy, missing or mismatched metadata, or blocked by an unavailable dependency or cycle |
| `unavailable` | `Unavailable` | Unknown capability or ambiguous duplicate ID/capability registration |

The kernel recomputes readiness on every invocation; discovery results are
never trusted as grants.

## Redaction and validation

`kernel.Event` accepts only opaque numeric references and the outcome, not the
session, capability name, lookup key or reply data. The executable validates
the encoded event before writing it and drops an invalid diagnostic without
changing the lookup result or exit code; `eprintln` itself drops failed writes.
Tests assert that synthetic markers in keys, capabilities, permissions,
environment credentials and handler responses never appear in raw stderr or
decoded events.

Sanitized expected events live in
[tests/expected_events.json](tests/expected_events.json). Variable fields
(`traceparent`, `observed_at`, `duration_ns`) are validated by format and then
removed before comparing the deterministic fields.

The synthetic demo exposes test-only controls that can only narrow access:
`SIP_DEMO_SESSION=denied|partial|stale|inactive|foreign` (unknown values fail
closed) and `SIP_DEMO_TRACE=failed` to simulate trace creation failure. None of
these controls can grant a permission or select a tenant other than the
synthetic fixture.

Run the complete check from `blood/`:

```sh
./verify.sh
```

The negative coverage includes unknown, duplicate, missing, malformed,
wrong-type, out-of-range and trailing event data; invalid timestamps and trace
contexts; trace creation failure; denied, missing, stale-session, inactive,
cross-tenant, disabled-dependency and unknown-capability outcomes; public
indistinguishability; and disclosure attempts through stdout, stderr,
environment variables, keys, capabilities and handler data.

No stored data or SQL migration changes are involved: events are transient
stderr diagnostics in this prototype.
