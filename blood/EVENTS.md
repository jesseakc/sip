# Local event contract

[Development log](DEVLOG.md) · [Architecture decision](SIPCORE.md) · [Roadmap](ROADMAP.md)

The Blood host emits one JSON diagnostic event for each `get` lookup. Public
results stay on standard output and diagnostics stay on standard error. Events
describe host decisions only; they never carry request keys, capabilities,
permissions, organization or actor names, credentials or response payloads.

This is the local OBS-001 contract slice. Cross-process trace propagation,
plugin SDK conformance, bounded collection and durable security audit remain
planned work under [#72](https://github.com/jesseakc/sip/pull/72),
[#73](https://github.com/jesseakc/sip/pull/73),
[#75](https://github.com/jesseakc/sip/pull/75) and
[#76](https://github.com/jesseakc/sip/pull/76).

## Envelope

Schema version `1` has exactly these allowlisted fields. `kernel.validate`
rejects unknown, duplicate, missing or malformed fields.

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | Envelope version, currently `1` |
| `traceparent` | string or `null` | W3C Trace Context `00-<32 hex trace>-<16 hex span>-<2 hex flags>` |
| `observed_at` | string | UTC observation time formatted as RFC 3339 with a `Z` suffix |
| `duration_ns` | integer | Non-negative monotonic duration in nanoseconds |
| `tenant_ref` | integer | Opaque host-assigned tenant reference |
| `actor_ref` | integer | Opaque host-assigned actor reference |
| `operation` | string | Stable operation name, currently `plugin.lookup` |
| `code` | string | Stable outcome code from the table below |

When trace creation fails or produces no valid context, `traceparent` is
`null`. The host still emits the event with every other field intact, and does
not refuse or alter the lookup because of trace failure.

## Outcome codes

Public refusals are deliberately indistinguishable: the command returns exit
code `1`, writes nothing to standard output and exposes no handler data. Only
the restricted stderr diagnostic distinguishes the policy reason.

| Code | Kernel outcome | Meaning |
| --- | --- | --- |
| `ok` | `Found` | Authorized lookup returned a record |
| `not_found` | `Missing` | Authorized lookup found no record in the caller's tenant |
| `denied` | `Denied` | Active session lacks the capability permission, or the tenant did not select the plugin |
| `stale_session` | `StaleSession` | Inactive session, epoch mismatch, empty principal, or tenant/policy mismatch |
| `dependency_disabled` | `DependencyDisabled` | Plugin is disabled, unhealthy, missing or mismatched metadata, or blocked by an unavailable dependency or cycle |
| `unavailable` | `Unavailable` | Unknown capability or ambiguous duplicate ID/capability registration |

A blocked call never reaches the plugin handler and returns no data. The
kernel recomputes readiness on every invocation; discovery results are never
trusted as grants.

## Redaction and validation

`kernel.Event` accepts only opaque numeric references and the outcome, not the
session, capability name, lookup key or reply data. The executable passes the
same field set to `std.json.encode`; tests additionally assert that synthetic
markers in keys, capabilities, permissions, environment credentials and
handler responses never appear in the event or captured stderr.

Sanitized expected events live in
[tests/expected_events.json](tests/expected_events.json). Variable fields
(`traceparent`, `observed_at`, `duration_ns`) are validated by format and then
removed before comparing the deterministic fields.

Run the complete check from `blood/`:

```sh
./verify.sh
```

The negative coverage includes unknown, duplicate, missing and malformed event
fields; trace creation failure; denied, missing, stale-session, disabled-
dependency and unknown-capability outcomes; and disclosure attempts through
stdout, stderr, environment variables, keys, capabilities and handler data.

No stored data or SQL migration changes are involved: events are transient
stderr diagnostics in this prototype.
