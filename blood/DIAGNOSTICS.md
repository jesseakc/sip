# Scoped diagnostics and trace explorer

[Event contract](EVENTS.md) · [Tracing](TRACING.md) · [Security audit](AUDIT.md) · [Development log](DEVLOG.md) · [Roadmap](ROADMAP.md)

OBS-007 adds an explicit, tenant-scoped read API in the replaceable
[diagnostics package](diagnostics/lib.blood). It answers bounded, paginated
timeline and trace queries over local operational events and verified audit
records. It is **disabled by default** in `diagnostics.Config` and is wired
only to the explicit `diagnostics-demo` CLI command, not to core host startup
or plugin dispatch. No network listener, database, model or hosted backend is
required.

## Placement rule

1. **Shared invariant:** a caller must not read or infer records from another
   tenant, every page and scan must be bounded, denied/refused responses must
   reveal no record counts or existence, and only allowlisted event/audit
   fields may leave the read API.
2. **Plugin approach considered:** a domain or interface plugin could format
   timeline views, but a buggy viewer must not be able to bypass host tenant
   policy, expose raw payloads, mint unbounded cursors or inject audit records
   into operational telemetry.
3. **Why this package owns it:** `diagnostics` is an opt-in operations package
   separate from the kernel. It reuses `kernel.Event`, `kernel.validate`,
   `kernel.audit_read_allowed`, the `sdk` traceparent contract and the
   `audit_store` verified tenant chain. `audit_store` remains the replaceable
   storage adapter; the kernel never imports `diagnostics`, and removing the
   package only removes the opt-in viewer/API.
4. **Regression tests:** [diagnostics tests](diagnostics/diagnostics_tests.blood)
   cover disabled defaults, permit/deny, stale/inactive/foreign sessions,
   tenant-target refusal, ordering, bounded cursor pagination, cross-tenant
   count/existence indistinguishability, trace tree linking, audit separation
   and fail-closed malformed/tampered evidence. CLI contract tests exercise
   `./out/sip diagnostics-demo DIR`.

## API contract

`diagnostics.Config` has `enabled = false` by default plus explicit bounds:
`max_page_size` (default 20, allowed 1..100), `max_records` per source
(default 1000, allowed 1..10000) and `max_cursor_len` (default 128, allowed
80..256). Invalid config or disabled mode returns the ordinary unavailable
response without touching local files.

### Authorization and tenancy

`access_allowed(policy, session, target_tenant_ref, current_tenant_ref)`
requires:

- an active session with matching `epoch`/`current_epoch`;
- non-empty actor and organization, with organization equal to the host policy;
- the dedicated `diagnostics:read` permission;
- positive `target_tenant_ref == current_tenant_ref`.

The host supplies `current_tenant_ref` from trusted membership (the CLI fixes
`north = 1`, `south = 2`); it is never parsed from an untrusted query
parameter. Audit records are included only when the existing
`kernel.audit_read_allowed` check also passes (`audit:read`). A session with
`diagnostics:read` alone still sees operational events but no audit material.

### Timeline query

`diagnostics.timeline_query(config, base_dir, policy, session,
target_tenant_ref, current_tenant_ref, TimelineRequest)` returns a
`TimelineResponse`:

| Field | Meaning |
| --- | --- |
| `schema_version` | `1` |
| `status` | `ok` or an indistinguishable `unavailable` refusal |
| `items` | Bounded `TimelineItem` page, ordered deterministically |
| `next_cursor` | Opaque bounded token when more items remain, otherwise `null` |
| `has_more` | Whether another page exists within the bounded scan |
| `truncated` | Whether a source hit `max_records` |

`TimelineFilter` supports `kind` (`event` or `audit`), stable `code`,
`operation`, `trace_id`, and canonical inclusive UTC `since`/`until` bounds.
Invalid filters return `unavailable` without echoing the rejected value.

Timeline items expose only allowlisted fields already present in the shared
contracts: stable `event_id` (`event:<tenant>:<sequence>` for event log order,
`audit:<tenant>:<sequence>` from the audit chain), `kind`, `observed_at`,
`actor_ref`, `operation`, `code`, optional trace/span IDs, optional event
`duration_ns` and optional audit `resource_ref`. No raw event line, request
key, response payload, credential, header or audit hash payload is returned.

Ordering is deterministic: `observed_at` ascending (parsed UTC instant), then
`kind` (`audit` before `event`), then source `sequence`, then `event_id`.

### Trace explorer

`diagnostics.trace_query(config, base_dir, policy, session,
target_tenant_ref, current_tenant_ref, TraceRequest)` takes a validated trace
ID (32 lowercase hex, non-zero), optional `kind` filter, optional cursor and a
bounded limit. `TraceRequest.limit == 0` uses `config.max_page_size`.

The response contains a `TraceTree` with a deterministic trace root
`trace:<trace_id>` and paginated top-level `TraceSpan` children
`span:<trace_id>:<span_id>` sorted by first observation in the timeline. Each
span lists its linked event and audit records in timeline order. Event and
audit records that share a span ID are linked under the same span, and spans
that share a trace ID are linked under the same trace root. This reuses the
canonical W3C `traceparent` in the existing event/audit contracts.

The version-1 event envelope intentionally has no `parent_span_id` field, so
arbitrary cross-process parent-child edges beyond trace/span correlation are
not invented. Trace trees group by trace ID and span ID and remain stable and
deterministic.

### Cursor bounds and non-disclosure

Cursor tokens are `v1:<offset>:<limit>:<digest>` strings bounded by
`max_cursor_len`. The digest is computed over the scope, current tenant, page
bounds and filter fields. Tokens are rejected when oversized, malformed,
tampered, issued for another tenant/filter, or outside
`offset <= max_records` and `1 <= limit <= max_page_size`. A page request
cannot widen the limit embedded in an existing token.

Public responses contain no total record count. Every refusal (disabled,
invalid config/filter/cursor, missing permission, stale/inactive session,
foreign organization or cross-tenant target) returns the same empty
`unavailable` structure with `items = []` or `tree = null`, `has_more = false`,
`next_cursor = null` and `truncated = false`. A target tenant with many records
and a target tenant with no records therefore produce byte-identical refusals.
Similarly, a trace ID belonging to another tenant returns the same `ok`/empty
result as an unknown trace ID, and filtering by a foreign trace matches an
empty timeline.

## Local storage and failure behavior

Operational events are read from per-tenant files
`events-tenant-<tenant_ref>.jsonl` under the supplied base directory. Each
line is validated with `kernel.validate`; extra fields, malformed JSON,
truncated tails, wrong types or unexpected trailing data fail the query closed
instead of skipping evidence. Reads are bounded to 4 MiB per event file and
`max_records` lines per source. Audit records come from
`audit_store.read_tenant`, so the existing hash-chain verification and tamper
preservation apply; a tampered audit chain fails closed when audit is included.
A missing event/audit file is an authorized empty source.

No API writes events or audit records. The `diagnostics-demo` CLI command
prepares deterministic synthetic fixture files for tenants 1 and 2 in the
supplied directory before exercising the read API; use a fresh or disposable
directory.

## CLI demonstration

```sh
./out/sip diagnostics-demo /tmp/sip-diagnostics-demo
```

The command prints a deterministic JSON summary showing three paginated
timeline pages over five merged event/audit records in order, denied/stale/
foreign refusals, byte-identical cross-tenant refusals, bounded token rejection,
trace tree linking (two spans / three records for the traced events and audit
record), trace pagination, foreign trace isolation, separate audit permission
and absence of payload fields. Repeat runs produce the same output and rewrite
only those synthetic tenant fixtures.

## Tests and limitations

From `blood/`, `./verify.sh` runs the new native diagnostics tests and the
Python contract check for `diagnostics-demo`, alongside the existing suite.
Coverage includes:

- disabled-by-default and invalid config bounds;
- permit, missing permission, stale epoch, inactive session, foreign
  organization and mismatched tenant target refusal;
- deterministic merged ordering, multi-page cursor traversal with no gaps or
  duplicates, tampered/oversized/limit-mismatched/cross-tenant token rejection;
- cross-tenant record-count and existence non-disclosure for timeline filter
  and trace queries, plus no `total`/`count` fields;
- trace root/span/record linking, same-span event+audit correlation, trace
  pagination and event-only/audit-only filters;
- malformed event logs, truncated tails and tampered audit evidence fail closed
  without echoing synthetic markers;
- scan truncation at `max_records` and allowlisted response fields.

Limitations: this is a local file-backed reference read API with no HTTP
transport, database queries, cross-process event ingestion, retention/export
bundles, alerts or assistant. Event files are expected to be written by a
local producer under the validated `kernel.Event` schema; the demo writes
synthetic fixtures. Operator-supplied storage adapters and higher-level
transport authorization remain future work. No SQL migration or stored schema
change is involved; rollback is removing the `diagnostics` package, the
`diagnostics-demo` command and its synthetic local files.
