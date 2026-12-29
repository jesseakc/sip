# Optional anomaly alerting and SIEM/notification export

[Event contract](EVENTS.md) · [Collector](COLLECTOR.md) · [Durable audit](AUDIT.md) · [Development log](DEVLOG.md) · [Roadmap](ROADMAP.md)

OBS-009 adds an optional, offline-first alerting provider in the replaceable
[alerts package](alerts/lib.blood). It is not part of the kernel and performs no
network I/O. Alerting is **disabled by default**; when disabled, evaluation,
flushing and shutdown do no validation or state work and ordinary host reads
are unaffected. The package depends only on the existing `sdk` and `kernel`
packages and declares no host capabilities.

## Placement rule

The shared invariant is that optional alerting can never block, exhaust or
silently alter ordinary application work, and that remediation is never
automatic. Alert rules, grouping, notification channels and SIEM adapters are
deployment-selected operational behavior, so they belong in a replaceable
provider package rather than SIPcore. The host keeps ownership of event
validation, redaction, opaque tenant references and authorization.

A plugin could implement alert routing, and concrete SIEM/notification
integrations remain replaceable adapters. Keeping alert state outside the
kernel also proves that removing the package leaves the host and plugins
unchanged. Regression tests in
[alerts_tests.blood](alerts/alerts_tests.blood) and
[host_tests.blood](app/host_tests.blood) cover the disabled default, grouping
and deduplication, bounded queues/attempts, tenant isolation, adapter
disconnect without blocking reads, and proposal-only remediation.

## Configuration and bounds

`alerts.Config` has explicit limits and defaults; `default_config()` starts with
`enabled = false`.

| Field | Meaning |
| --- | --- |
| `enabled` | Alert evaluation and export disabled by default |
| `denied_threshold`, `failure_threshold` | Per-window burst thresholds |
| `slow_threshold_ns` | Inclusive slow-lookup duration threshold |
| `rule_window_ns` | Deterministic tumbling window for burst rules |
| `dedup_cooldown_ns` | Minimum time between emitted notifications per group |
| `max_event_bytes` | Maximum accepted validated event size |
| `max_alert_bytes` | Maximum serialized alert size |
| `max_alerts`, `max_alerts_per_tenant` | Global and per-tenant queue limits |
| `max_tenants` | Bound on tenant accounting cardinality |
| `retention` | `.DropNewest` (default) or `.DropOldest` |
| `max_batch` | Maximum alerts handed to one adapter attempt |
| `max_attempts` | Bounded delivery attempts per failed batch |
| `backoff_ns`, `max_backoff_ns` | Deterministic exponential retry delay and cap |
| `flush_deadline_ns` | Maximum graceful shutdown flush budget |

`config_valid` rejects zero thresholds/limits, inverted quota limits, invalid
window/cooldown bounds, invalid batch/attempt/backoff bounds and zero
deadlines. `Alerts.new` returns `.None` for invalid configuration.

## Deterministic bounded anomaly rules

Rules run only over events that pass `kernel.validate` and have a validated UTC
`observed_at`. Events are tenant-scoped by the host-assigned opaque
`tenant_ref`; invalid, oversized, marker-bearing or tenant-cardinality-overflow
events never affect rule state, groups or queues.

| Alert code | Severity | Trigger |
| --- | --- | --- |
| `alert.denied_burst` | `warning` | `denied` or `stale_session` count reaches `denied_threshold` in a per-tenant tumbling `rule_window_ns` window |
| `alert.failure_burst` | `critical` | `unavailable` or `dependency_disabled` count reaches `failure_threshold` in a per-tenant tumbling `rule_window_ns` window |
| `alert.slow_lookup` | `warning` | `duration_ns >= slow_threshold_ns` |

Burst rules fire at most once per tenant, rule and window when the count reaches
the threshold. Windows use `observed_at` bucketed by `rule_window_ns`, so the
result is deterministic for a fixed event sequence. Slow lookup evaluates each
qualifying event and is controlled by grouping/cooldown.

## Grouping, deduplication and stable identifiers

Each alert group is keyed by tenant and fixed code, with a stable identifier
`alert:<tenant_ref>:<code>`. Because the rule set is fixed, at most three
groups exist per tenant and at most `3 * max_tenants` globally.

Repeated triggers for a group accumulate a pending count. The first trigger
emits an alert. Subsequent triggers within `dedup_cooldown_ns` increment the
pending count and are counted as `alerts_deduplicated` without enqueueing a new
notification. Once the cooldown has elapsed (measured forward from the last
emission), the next trigger emits the same stable `alert_id` with `count` equal
to the grouped occurrences since the previous emission. Older out-of-order
timestamps never rewind the group or emit out of order; they deduplicate into
the current group. Trigger order is deterministic: denied/failure rule first,
then slow lookup.

## Alert record schema and redaction

Serialized alerts are validated by `alerts.validate_alert`, which enforces an
exact eight-field allowlist (`schema_version = 1`), rejects unknown, duplicate,
missing, wrong-type, malformed or trailing data, and validates every semantic
value:

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | `1` |
| `alert_id` | string | Stable `alert:<tenant_ref>:<code>` group identifier |
| `tenant_ref` | integer | Opaque host-assigned tenant reference (>0) |
| `code` | string | Fixed allowlisted alert code |
| `severity` | string | Fixed severity for that code |
| `count` | integer | Grouped occurrences represented by this emission (>0) |
| `observed_at` | string | Canonical RFC 3339 UTC `Z` trigger timestamp |
| `traceparent` | string or `null` | Canonical W3C trace context from the triggering event when present |

Alerts carry only opaque references, stable codes and counts. Raw lookup keys,
capabilities, permissions, organization or actor names, response payloads,
credentials and free-form marker text cannot enter an alert because they are
not in the allowlist or the host event, and invalid/marker events are rejected
before rule evaluation. Tests assert that synthetic markers never appear in
retained state or adapter deliveries.

## Bounded queue and delivery adapter

`alerts.Adapter` is the replaceable SIEM/notification boundary:

```blood
Adapter { name, destination, kind: .Siem | .Notification, deliver: fn(Vec<str>, u64) -> AdapterOutcome }
```

`AdapterOutcome` is `.Delivered`, `.Partial { accepted }` or `.Disconnected`.
No network adapter is shipped; `synthetic_adapter` supplies deterministic
`Connected`, `Disconnected`, `PartialOnce` and `RecoverOnThird` behaviors for
tests and the demo. `flush` requires an explicit host-issued
`ExportAuthorization { destination, tenant_ref, kind, granted }`; revoking
`granted`, mismatching the destination or adapter kind, or using a zero tenant
returns `.Unauthorized`. Only the authorized tenant's alerts are selected and
handed to the adapter; other tenants' queued alerts and counters remain private.

The queue enforces global `max_alerts`, per-tenant `max_alerts_per_tenant`,
`max_tenants` and `max_alert_bytes`. Default DropNewest preserves existing
buffered alerts and accounts for quota/overflow drops; explicit DropOldest
evicts deterministically (same tenant for per-tenant pressure, global FIFO for
global pressure). Accounting invariants are checked in tests:

- `events_seen == events_valid + events_invalid + events_oversized + events_dropped_overflow`
- `rule_triggers == alerts_generated + alerts_deduplicated`
- `alerts_generated == alerts_accepted + alerts_dropped_quota + alerts_dropped_overflow + alerts_dropped_oversized`
- `alerts_accepted == delivered + dropped_delivery + alerts_evicted + queued_alerts`

Retries are bounded per tenant: deterministic exponential backoff
`backoff_ns * 2^(attempt-1)` capped at `max_backoff_ns`, bounded batches and
`max_attempts`. Partial delivery removes only the accepted prefix. Once
attempts are exhausted the failed batch is dropped and counted as
`dropped_delivery`. Evaluation never calls the adapter and adapter failure
never changes ordinary host reads; `shutdown` drains in bounded batches until
empty, failure/backoff/revocation or the smaller caller/configured deadline.
`stats()` reports aggregate counters without tenant identifiers;
`tenant_stats(tenant_ref)` returns only that tenant's counters;
`adapter_health(now_ns)` reports aggregate `unknown`, `healthy`,
`disconnected` or `degraded` status, attempts, successes, consecutive failures,
retry-pending state and dropped deliveries. Failure processing never calls
`evaluate`, so alerts cannot recursively generate more alerts.

## Remediation approval boundary

Remediation is proposal-only in this slice. `RemediationProposal` always
carries `requires_explicit_approval = true`; validation binds it to a valid
alert ID/code, tenant reference and stable action/resource codes.
`RemediationApproval` must explicitly set `approved = true`, bind the same
alert, tenant, code, action and resource, identify a positive approving actor
and provide a valid canonical UTC expiry. `remediation_decision` returns
`.ApprovalRequired` for missing, invalid, mismatched or expired approvals and
`.RequiresManualExecution` only for a valid unexpired approval.
`remediation_requires_explicit_approval()` is always true and
`remediation_automatic_execution_available()` is always false: the package
exposes no remediation write function, callback or execution path. Even an
approved proposal stops at a manual operator step, and tests prove no automatic
execution exists.

## CLI demo

`./out/sip alerts-demo` runs a deterministic synthetic scenario using only the
synthetic adapters and synthetic event timestamps. It demonstrates disabled by
default, anomaly triggering, grouping/deduplication under cooldown, tenant
isolation, a disconnected SIEM attempt bounded by retry limits, a connected
notification delivery for the other tenant, an ordinary `kernel.invoke` read
succeeding while the adapter is disconnected, and explicit-approval/manual-only
remediation. The command performs no network I/O and writes no remediation
state.

## Operating conditions covered

| Condition | Behavior and test |
| --- | --- |
| Alerting disabled | Default config; evaluate returns `.Disabled`; no validation, tenants, groups or queue; flush/shutdown disabled |
| Invalid config | `Alerts.new` returns `.None` for zero/inverted/invalid bounds |
| Denied/failure burst | Deterministic per-tenant tumbling window threshold; stable code/severity/id |
| Slow lookup | Inclusive duration threshold; trace and UTC observed time preserved |
| Grouping/dedup | Same alert ID and count aggregation within cooldown; out-of-order values deduplicate |
| Queue bounds | Count quotas, global cap, tenant cardinality, alert bytes and DropNewest/DropOldest accounting |
| Tenant isolation | Independent windows, groups, queues and export; other tenant absent from adapter batches |
| Invalid/oversized/marker events | Rejected before state; never retained or exported |
| Adapter disconnect | Evaluation continues bounded; backoff/attempts/drops bounded; ordinary host reads unaffected |
| Partial/recovering adapter | Accepted prefix removed; retry recovers without duplicate accepted alerts |
| Shutdown | Bounded batches drain, stop on failure or effective deadline, report remaining state |
| Remediation | Proposal-only; explicit approval required; automatic execution always unavailable |

## Migration and limits

Pure local in-memory package with no stored schema or SQL migration. Rollback
is removing the `alerts` package, its app composition/demo command and
workspace/package entries; the host and plugins keep working. No external SIEM,
notification service, network transport, durable spool or background worker is
required or shipped. Future work can add concrete replaceable adapters with
their own transport, deadlines and authorization, durable optional spooling,
configurable rules and an explicit host-owned remediation execution workflow
only after a separate approval, audit and write-ownership design.
