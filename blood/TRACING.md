# Clocks and trace propagation

[Event contract](EVENTS.md) · [Development log](DEVLOG.md) · [Roadmap](ROADMAP.md)

OBS-002 keeps the local event envelope stable while adding cross-process W3C
trace context propagation, optional clock offset health and explicit handling
of malformed context and clock skew. Everything remains offline and
vendor-neutral: no collector, reference time service or hosted backend is
required.

## Cross-process trace context

A parent process passes a W3C `traceparent` value through the standard
`TRACEPARENT` environment variable. The host accepts only version `00`,
canonical lowercase 32-hex trace IDs and 16-hex span IDs that are non-zero, and
`00`/`01` flags. The host then:

- keeps the parent trace ID;
- creates a fresh non-zero child span ID for this invocation;
- preserves the sampled flag;
- emits that child context as the event `traceparent`.

A refused lookup still emits the linked child context on the trusted
diagnostic sink, while the public response stays indistinguishable and the
plugin handler is never called. Repeated invocations never reuse a previous
trace or span.

Malformed, reserved-version, zero-ID, non-canonical or extended context is
ignored and starts a fresh local trace. The raw invalid value is never copied
into an event, diagnostic or error message. Trace creation failure produces
`traceparent: null` and never changes the lookup result or access decision.

Parent records may arrive out of order or carry skewed timestamps; the host
event always records its own canonical UTC `observed_at` and links only by
trace ID and child span. The version-1 envelope intentionally does not add a
new field, so the parent span identity stays in the parent's own record.

Example from Python using an already-computed synthetic parent context:

```python
parent = {"trace_id": "0123456789abcdef0123456789abcdef",
          "span_id": "1111111111111111"}
env = {"TRACEPARENT": f"00-{parent['trace_id']}-{parent['span_id']}-01",
       "SIP_DIAGNOSTICS": "trusted"}
```

The child event keeps `parent["trace_id"]`, has a different span ID and stays
valid under the [event contract](EVENTS.md).

## UTC timestamps, monotonic duration and clock health

`observed_at` is produced from the wall clock as canonical RFC 3339 UTC with a
`Z` suffix. `duration_ns` comes from the monotonic `std.time.Timer`, so wall
clock jumps or skew cannot make a read duration negative or move it backwards.

Clock health is an optional diagnostic contract in
[kernel/clock.blood](kernel/clock.blood) and is surfaced by:

```sh
./out/sip clock
```

Without a reference clock the status is `unknown`. Provide a synthetic or
local reference instant with `SIP_REFERENCE_TIME` (RFC 3339) to classify the
offset:

| Status | Rule (defaults) |
| --- | --- |
| `healthy` | absolute offset below 100 ms |
| `degraded` | absolute offset at least 100 ms and below 1 s |
| `skewed` | absolute offset at least 1 s |
| `unknown` | no valid reference clock or invalid thresholds |

Thresholds can be changed with `SIP_CLOCK_DEGRADED_MS` and
`SIP_CLOCK_SKEWED_MS`; they must be positive and degraded must be strictly
below skewed. Invalid values exit `2` with a generic message that never echoes
the supplied value. The report is deterministic JSON:

```json
{"schema_version":1,"observed_at":"2026-12-26T18:00:00Z","status":"healthy","offset_ns":1200000,"offset_abs_ns":1200000,"degraded_ns":100000000,"skewed_ns":1000000000}
```

The report contains no raw host names, credentials or environment values.
Clock health is optional: an absent or failed reference does not block reads,
and a skewed clock does not authorize or deny an operation.

## Acceptance evidence

From `blood/`, `./verify.sh` runs native and Python checks covering:

- parent process to host propagation for both a permitted lookup and a denied
  lookup, with the denial never reaching a plugin handler;
- distinct child span IDs for repeated calls under one parent and preserved
  `00`/`01` flags;
- malformed context rejection without echo or access change;
- out-of-order parent records and no state reuse between invocations;
- trace failure independence from read results and access decisions;
- healthy, degraded, skewed and unknown clock reports, custom thresholds,
  invalid configuration and non-negative monotonic durations;
- extreme signed clock offsets without arithmetic overflow.

Still open beyond this slice: a deployed collector, durable event storage,
sequence IDs for ordered streams (not needed for the single local event),
sampling policy and independent security audit storage ([#75](https://github.com/jesseakc/sip/pull/75), [#76](https://github.com/jesseakc/sip/pull/76)).
