# Durable outbox, event delivery and jobs

[Architecture decision](SIPCORE.md) · [Plugin contract](PLUGIN-CONTRACT.md) · [Delivery plan](ROADMAP.md)

The optional `outbox` package is a replaceable local adapter for the event
delivery and background job obligations described in
[the plugin contract](PLUGIN-CONTRACT.md#provider-and-data-rules). The kernel
does not import it, no business plugin depends on it, and the demo application
composition is unchanged. A deployment can replace this package with a
SQL/queue-backed implementation while preserving the envelope, authorization,
idempotency and delivery outcomes. Keeping it out of the kernel follows the
placement rule: durable queue storage, retry workers and dead-letter review are
replaceable provider concerns, while the host still owns event validation,
tenant policy and rechecks before delivery.

## Versioned event envelope

`outbox.Envelope` has an explicit allowlist of fields:

| Field | Contract |
| --- | --- |
| `event_id` | Bounded opaque reference, unique per tenant while retained. |
| `schema_version` | Exactly `1`. |
| `tenant_ref` | Non-zero tenant reference. |
| `producer` | Stable lowercase code from the SDK grammar. |
| `event_type` | Stable lowercase code from the SDK grammar. |
| `resource_ref` | Stable lowercase code naming the affected resource. |
| `occurred_at` | Canonical UTC RFC 3339 timestamp ending in `Z`. |
| `correlation_id` | Bounded opaque correlation reference. |
| `traceparent` | Valid W3C trace context or `null`. |
| `payload` | UTF-8 payload bounded to 4096 bytes. |
| `payload_digest` | Lowercase SHA-256 hex of the payload. |
| `payload_size` | Exact payload byte length. |

`build_envelope(EnvelopeDraft)` computes digest and size and rejects invalid
fields. `encode_envelope` emits compact JSON in fixed field order.
`validate_envelope` rejects unknown, duplicate, missing or non-canonical
fields, wrong types, invalid timestamps, invalid trace contexts, digest or size
mismatches and oversized envelopes. `decode_envelope` validates before
decoding.

## Durable local outbox

`Outbox.open(base_dir, config)` loads `outbox-state.json` under `base_dir`.
Missing state starts empty. Corrupt, semantically invalid or over-limit state
returns `None` instead of silently emptying the queue. Each mutation writes a
complete replacement through `std.sys.Fs.write_durable(..., .Stable)`, keeping
only the `Fs` capability.

### Transactional enqueue and idempotency

- `enqueue` validates, enforces quota bounds, deduplicates per tenant and
  appends one event. The same `event_id` with identical canonical input is a
  `Duplicate`; with changed input it is a `Conflict`. Different tenants have
  independent event-id namespaces.
- `enqueue_with_commit` stages the event in a durable pending journal, calls
  the caller-supplied commit hook, and finalizes only when the hook returns
  true. A false hook restores the previous queue snapshot; invalid, duplicate,
  conflict or bound-rejected events never call the hook.
- An interrupted pending journal is rolled back and counted on the next
  `Outbox.open`. This is a local compensating journal, not a distributed
  two-phase commit; see limitations below.
- Rejected events leave no queue count, bytes or sequence consumption behind.
- The outbox never creates follow-on events recursively.

### Delivery, leases, retries and dead letters

- `register_subscriber` stores a tenant-scoped subscription with an event-type
  filter (empty means all types), a required stable permission, an ordered flag
  and an active flag. Registration and limits are persisted.
- `claim_kernel` requires a current `kernel.Policy` and `kernel.Session`.
  Stale epoch, revoked session, wrong organization, wrong purpose, foreign
  tenant or missing permission are refused as `Denied` before subscriber lookup
  or state mutation, so the response does not reveal whether another tenant's
  subscriber exists. `claim_callback` exposes the equivalent callback
  authorizer for adapters that revalidate current grants themselves.
- `claim_kernel`/`claim_callback` lease eligible events for `lease_ns`. A
  leased event is not claimed again until expiry; the lease id changes on each
  attempt so a stale worker receives `LeaseLost`. Reopening the store preserves
  pending leases.
- Expired leases become retryable, or dead-letter when attempts are already
  exhausted. `recover_expired` sweeps all expired leases without claiming.
- `fail` schedules an attempt with bounded exponential backoff
  (`base_backoff_ns * 2^(attempt-1)`, capped by `max_backoff_ns`) and
  dead-letters at `max_attempts`. `reject` quarantines immediately.
- Dead letters are bounded and exposed through `dead_letter(index)` without
  private state. Delivery requests use `Delivery` leases; an ordered
  subscription has at most one in-flight event and blocks later events behind
  a leased, retrying or backoff event. Unordered subscriptions skip busy events.
- `ack` records the event in a bounded per-tenant, per-subscriber dedup set and
  removes delivery work once every active matching subscriber has acknowledged
  or quarantined the event. Duplicate acks are idempotent. `replay_kernel` and
  `replay_callback` refuse already delivered events without scheduling work.
- `dispatch_kernel` drives a replaceable `Adapter` (`fn(Delivery) ->
  AdapterOutcome`) through claim → deliver → ack/retry/quarantine. Synthetic
  adapters cover accept-all, fail-once, fail-until-third, always-retry and
  permanent rejection for tests.

### Bounds and cardinality

`Config` bounds events, bytes, events and bytes per tenant, tenants,
subscribers, subscribers per tenant, pending/dedup history, dead letters,
attempts, backoff, lease duration and batch size. Exceeding a quota returns the
specific rejection outcome (`QueueFull`, `BytesFull`, `TenantLimit`,
`TenantQueueFull`, `TenantBytesFull`, `Oversized`) without mutation. Dedup and
seen-id sets are bounded per tenant/subscriber; eviction of the oldest markers
means very old replays may be accepted again.

## Optional background jobs

`JobQueue.open(base_dir, config)` stores `outbox-jobs.json` with the same bounds
and `Fs` capability. `enqueue_job` deduplicates per tenant, `claim_jobs`
requires a non-stale session for the same tenant with the `jobs:run` permission
and leases work, `complete_job` and `fail_job` implement idempotent completion
and bounded retry/dead-lettering, and `reject_job` quarantines permanent
failures. `recover_expired_jobs` sweeps expired leases across tenants.
`run_jobs` drives a replaceable `JobHandler`; `synthetic_job_handler` mirrors
the synthetic delivery modes. Job state never enqueues outbox events.

## Tests

`outbox/outbox_tests.blood` contains 12 native tests covering:

- deterministic envelope encoding and malformed/unknown/duplicate/oversized
  field rejection;
- commit-hook success, failure rollback, stale sequence behavior and
  unavailable-directory refusal;
- duplicate enqueue, conflict, duplicate ack, seen-set replay protection and
  independent dedup per tenant/subscriber;
- restart persistence of leases, lease expiry, stale lease rejection and
  explicit recovery sweep;
- bounded retry backoff, max-attempt dead-letter quarantine and dead-letter
  views;
- ordered FIFO delivery, retry blocking and unordered skipping;
- stale, revoked, foreign, missing-permission, callback-denied and inactive
  subscriber authorization with zero delivery and no cross-tenant leakage;
- queue, byte, tenant, per-event and subscriber bounds plus fail-closed corrupt
  state;
- synthetic delivery adapter accept/retry/reject paths;
- tenant-scoped job claims, restart, completion, retry, DLQ and corrupt job
  state.

Run them with:

```sh
cd blood
blood test outbox --engine native
blood lint outbox
```

## Limitations

- This is a local, single-writer reference adapter. It uses whole-file durable
  replacement but no cross-process locking; production deployments need a
  transactional database or queue with tenant row isolation.
- Enqueue journaling is compensating, not a distributed transaction with the
  caller's store. If the process crashes after the caller hook commits but
  before the outbox finalizes, reopening rolls the pending outbox entry back.
  Production deployments should place state, audit and outbox rows in one
  database transaction (the `mutations` package's write path).
- Delivery is at-least-once. A crash after an adapter side effect but before
  `ack` can redeliver; subscribers must deduplicate side effects using the
  stable `(tenant_ref, subscriber_id, event_id)` key. Duplicate ack/replay is
  suppressed locally, but the adapter itself is outside the transaction.
- Dedup markers and seen ids are bounded by configuration. Permanent
  idempotency is not claimed for markers evicted by retention.
- The envelope payload is bounded but not encrypted or redacted. Callers must
  keep private inputs and credentials out of events; only opaque references
  and required metadata belong in the envelope.
- No network transport, cryptographic credential verification, automatic
  retention purge or operator DLQ replay UI is included. This package is not
  wired into `app/main.blood` or any existing package by scope.
