# Bounded telemetry collection

[Event contract](EVENTS.md) · [Tracing](TRACING.md) · [Development log](DEVLOG.md) · [Roadmap](ROADMAP.md)

OBS-004 adds a bounded, offline-first operational telemetry collector in the
replaceable [collector package](collector/lib.blood). It is not part of the
kernel and performs no network I/O. The host keeps authority over event
validation, redaction, tenant identity, authorization and consent; the
collector provider owns buffering, retention, retry/backoff and exporter
transport boundaries.

## Placement rule

The shared invariant is that optional observability can never block, exhaust or
silently alter ordinary application work. A plugin could implement buffering or
export, and exporters/retention backends remain replaceable provider packages,
so the collector is not in SIPcore. The kernel's existing strict event
validator and operator allowlist enforce validation/redaction before any bytes
enter a collector; the host supplies opaque references and host-issued export
authorization. Regression tests in
[collector_tests.blood](collector/collector_tests.blood) prove bounded
occupancy, fail-closed consent, tenant isolation and non-blocking behavior.

## Configuration and bounds

`collector.Config` has explicit limits and defaults (`default_config` starts
**disabled**):

| Field | Meaning |
| --- | --- |
| `enabled` | Collection disabled by default |
| `max_events`, `max_bytes` | Global buffer event-count and byte limits |
| `max_event_bytes` | Maximum single validated event size |
| `max_events_per_tenant`, `max_bytes_per_tenant` | Per-tenant capacity quotas |
| `max_tenants` | Bound on tenant accounting cardinality |
| `retention` | `.DropNewest` (default) or `.DropOldest` |
| `max_batch` | Maximum events handed to one exporter attempt |
| `max_attempts` | Bounded delivery attempts per failed batch |
| `backoff_ns`, `max_backoff_ns` | Deterministic exponential retry delay and cap |
| `flush_deadline_ns` | Maximum graceful shutdown flush budget |

`config_valid` rejects zero limits, inverted tenant/global limits, an event
limit larger than its buffers, invalid retry/backoff bounds and zero deadlines;
`Collector.new` returns `.None` for invalid configuration.

### Overflow policy

The default is **drop newest**: when a tenant or global limit is reached, the
new event is dropped immediately (never blocks) and accounted, preserving
existing buffered events. This prevents a noisy tenant from evicting another
tenant's evidence and makes overflow deterministic without allocation. An
operator may explicitly choose **drop oldest**; it evicts the oldest entry
deterministically (same tenant for tenant-quota pressure, global FIFO for
global pressure) and counts it as `evicted`. Per-tenant quotas ensure one
tenant can only consume its share; `max_tenants` bounds tenant metadata.

Every event is checked for size then passed through `kernel.validate` before
tenant extraction or buffering. Malformed, unknown-field, oversized or
marker-bearing inputs are rejected and never retained or handed to an exporter.
Events carry only the allowlisted opaque fields, so raw credentials, paths,
payloads and other tenant events cannot enter the buffer.

## Exporter, consent and retry

`collector.Exporter` is a replaceable callback with a destination and
`deliver(events, attempt) -> ExportOutcome` (`Delivered`, `Partial { accepted }`
or `Disconnected`). Consumers supply their own adapter; this milestone ships no
network exporter, and a minimal deterministic synthetic exporter supports
`Connected`, `Disconnected`, `PartialOnce` and `RecoverOnThird` failure modes.

External transmission defaults to zero. `Collector.flush` requires a
host-issued `ExportAuthorization` with `granted = true`, matching destination,
positive tenant scope and category `.Operational`. Security audit
(`.SecurityAudit`) is a separate obligation and is rejected here. Revoking
`granted` immediately blocks subsequent transmission; only the authorized
tenant's events are selected, and other tenants' events/counts remain private.
Exporter callbacks receive only validated encoded event strings, never raw
credentials, paths or payloads.

Retries are bounded per tenant. A failure schedules deterministic exponential
backoff (`backoff_ns * 2^(attempt-1)`, capped at `max_backoff_ns`); flushes
before the deadline return `.Backoff` without calling the exporter. Once
`max_attempts` is reached the failed batch is dropped and counted as
`dropped_delivery`. A `.Partial` outcome removes only the accepted prefix, so
accepted events are not re-sent by the collector; an adapter that accepts an
event but reports failure can still cause bounded at-least-once duplicates up
to `max_attempts`, never uncontrolled repeating. Recovery resets consecutive
failures and restores healthy status.

`Collector.exporter_health(now_ns)` reports aggregate status (`unknown`,
`healthy`, `disconnected`, `degraded`), attempts, successes, consecutive
failures, retry-pending state and dropped-delivery count. `Collector.stats()`
reports aggregate counters without tenant identifiers; `tenant_stats(tenant_ref)`
returns only that tenant's counters. Required accounting invariants are:

- enabled `submitted == accepted + dropped_invalid + dropped_oversized + dropped_quota + dropped_overflow`
- `accepted == exported + evicted + dropped_delivery + buffered_events`
- `dropped_total` is the sum of initial drops, evictions and delivery drops.

## Backpressure, shutdown and no recursion

`submit` never calls the exporter and never blocks on it. Exporter failure,
revocation or backoff only affects explicit `flush`/`shutdown`; ordinary reads
and event submission continue with bounded memory. Shutdown drains in bounded
batches until empty, failure/backoff or the smaller of the caller deadline and
configured `flush_deadline_ns`, then reports remaining buffered events/bytes and
whether the deadline was exceeded. Collector processing emits no telemetry
events and never calls `submit`, so failures cannot recursively generate
events.

## Operating conditions covered

| Condition | Behavior and test |
| --- | --- |
| Collection disabled | Default config; submits return `.Disabled`, no validation/decode work, buffer and tenant map stay empty |
| Local collection enabled | Explicit valid config with bounded buffers; accepts validated synthetic events |
| Exporter connected | Synthetic connected adapter drains bounded batches; shutdown flushes all |
| Exporter disconnected | Submit still succeeds; flush returns `.Disconnected`, schedules backoff, status disconnected |
| Buffer exhausted | Count and byte limits enforced independently; deterministic DropNewest/DropOldest; counters update |
| Exporter partially failing | Accepted prefix removed; remainder retries after backoff; total exported equals accepted batch |
| Exporter recovering | `RecoverOnThird` fails twice then delivers; health resets healthy with no state reuse side effects |
| Invalid configuration | `Collector.new` returns `.None` for inverted/zero limits and invalid deadlines/backoff |
| Oversized or malformed event | Rejected before buffer with `oversized`/`invalid` counters; marker never retained or exported |
| Shutdown during failure | Bounded attempts stop on backoff/incomplete or immediate deadline; remaining events reported |

Additional tests cover revoked consent, wrong destination/category, cross-tenant
scope, tenant quota exhaustion with another tenant unaffected, cardinality cap,
partial/dropped accounting and sustained generation at 50/200/500/1000 events.

## Synthetic stress measurement

`./out/sip collector-stress` runs the synthetic deterministic stress in the app
composition root using only the local synthetic connected exporter. It reports
elapsed submit time, average latency, events/second, bounded occupancy and
accounting for volumes 50, 200, 500 and 1000 with `max_events = 16`,
`max_bytes = 4096` and DropOldest.

Measured locally on Linux x86-64, Blood 0.0.23, Clang 21.1.8 (small synthetic
run; not a general performance claim; process RSS was not measured): occupancy
stayed at 16 events / 2576 buffered bytes at every volume; submit time was
about 0.10 ms for 50 events, 0.34 ms for 200, 0.87 ms for 500 and 1.73 ms for
1000 (roughly 477k-589k events/s, average 1.7-2.1 us/event in this small
synthetic run), with 34/184/484/984 evictions and 16 exported for each volume.
The exact numbers vary by host and run; the invariant is bounded occupancy and
accurate counters.

## Migration and limits

Pure local package, no stored schema or SQL migration. No external collector,
network exporter, OTLP transmission or hosted backend is required or shipped.
Sampling policy, durable local spooling, real exporter retry transport and
collector-specific observability integration remain future work; durable
security audit is a separate contract ([AUDIT.md](AUDIT.md)).
