# Clocks and trace propagation

[Event contract](EVENTS.md) · [Development log](DEVLOG.md) · [Roadmap](ROADMAP.md)

OBS-002 keeps the local event envelope stable while adding cross-process W3C
trace context propagation and an optional synthetic clock-offset report.
Everything remains offline and vendor-neutral: no collector, reference time
service or hosted backend is required.

## Cross-process trace context

A parent process passes a W3C `traceparent` value through `TRACEPARENT`. The
host parses it according to W3C Trace Context rules:

- version is two lowercase hex digits; `ff` is forbidden;
- version `00` is exactly 55 bytes;
- higher versions (`01`..`fe`) are parsed from the 55-character prefix and
  trailing extension fields are ignored, rather than breaking trace continuity;
- trace ID (32 hex) and parent ID (16 hex) are lowercase, non-zero and exactly
  positioned;
- trace flags are two lowercase hex digits; only the sampled bit is retained
  and unknown/reserved bits are stripped on output;
- malformed, truncated, uppercase or zero-ID context is ignored and starts a
  fresh local trace without echoing the raw value.

The host then keeps the parent trace ID, creates a fresh non-zero child span ID
for this invocation, preserves only the sampled flag and emits the child
context as canonical version-00 `traceparent` on the event (downgrading higher
versions as W3C specifies). New root traces default to unsampled (`00`).
Repeated invocations never reuse a previous trace or span.

A refused lookup still emits the linked child context on the diagnostic event,
while the public response stays indistinguishable and the plugin handler is
never called. Trace context feeds only telemetry fields; it never feeds
session, policy, permissions or identity and can never grant access.

Parent records may arrive out of order or carry skewed timestamps; the host
event always records its own canonical UTC `observed_at` and links only by
trace ID and child span. The version-1 envelope intentionally does not add a
new field, so the parent span identity stays in the parent's own record.

Example from Python using an already-computed synthetic parent context:

```python
parent = {"trace_id": "0123456789abcdef0123456789abcdef",
          "span_id": "1111111111111111"}
env = {"TRACEPARENT": f"00-{parent['trace_id']}-{parent['span_id']}-01"}
```

The child event keeps `parent["trace_id"]`, has a different span ID and stays
valid under the [event contract](EVENTS.md).

## UTC timestamps, monotonic duration and synthetic clock offset

`observed_at` is produced from the wall clock as canonical RFC 3339 UTC with a
`Z` suffix. `duration_ns` comes from the monotonic `std.time.Timer`, so wall
clock jumps or skew cannot make a read duration negative or move it backwards.

The local CLI offers a **synthetic reference comparison**, not measured clock
synchronization:

```sh
./out/sip clock
SIP_SYNTHETIC_REFERENCE_TIME=2026-12-26T18:00:00Z ./out/sip clock
```

Without a synthetic reference the status and both offset fields are explicitly
`null`/unknown (`source: "none"`, `measured: false`). With
`SIP_SYNTHETIC_REFERENCE_TIME` the CLI compares the local wall clock to that
caller-supplied value solely for deterministic classification tests; the report
labels `source: "synthetic-reference"` and `measured: false`. Any caller can
choose the synthetic value, so it must not be presented or used as trusted
clock health, synchronization proof or authorization.

| Status | Rule (defaults) |
| --- | --- |
| `healthy` | absolute synthetic offset below 100 ms |
| `degraded` | absolute synthetic offset at least 100 ms and below 1 s |
| `skewed` | absolute synthetic offset at least 1 s |
| `unknown` | no synthetic reference or invalid thresholds |

Thresholds can be changed with `SIP_CLOCK_DEGRADED_MS` and
`SIP_CLOCK_SKEWED_MS`; they must be positive and degraded must be strictly
below skewed. Invalid values exit `2` with a generic message that never echoes
the supplied value. The legacy `SIP_REFERENCE_TIME` name is ignored.

For a real deployment, a trusted reference-clock adapter supplies a reference
wall reading bracketed by monotonic local readings to
`kernel.measure_clock_offset`. That records `ClockSample` with `offset_ns`,
`offset_abs_ns` and an `uncertainty_ns` bound (`(after - before) / 2`) before
`kernel.classify_clock_sample` classifies it. The trusted adapter is not wired
in this prototype and no measured synchronization claim is made; clock health
remains optional and never blocks or authorizes an operation.

## Trace explorer

The opt-in OBS-007 diagnostics API documented in [DIAGNOSTICS.md](DIAGNOSTICS.md)
groups local event and audit records by trace ID and span ID for authorized
same-tenant sessions. It reuses the canonical traceparent contract above and
does not infer parent span IDs that the version-1 envelope does not carry.

## Acceptance evidence

From `blood/`, `./verify.sh` runs native and Python checks covering:

- parent process to host propagation for both a permitted lookup and a denied
  lookup, with the denial never reaching a plugin handler;
- distinct child span IDs for repeated calls under one parent, fresh root
  traces defaulting to unsampled, and preserved sampled flags;
- W3C future versions (`01`/`fe`), trailing extension fields, reserved flags
  normalized to the sampled bit, downgrade to version `00`, and rejection of
  `ff`, all-zero IDs, uppercase, malformed version-00 extras and short headers;
- malformed context rejection without echo or access change;
- out-of-order parent records and no state reuse between invocations;
- trace failure independence from read results and access decisions;
- synthetic offset reports with explicit source/measured/nullable fields,
  healthy/degraded/skewed classification, invalid configuration fail-closed,
  non-negative monotonic durations and trusted-adapter sample uncertainty math;
- extreme signed clock offsets without arithmetic overflow.

Still open beyond this slice: a deployed collector, durable event storage,
sequence IDs for ordered streams (not needed for the single local event),
sampling policy and independent security audit storage ([#75](https://github.com/jesseakc/sip/pull/75), [#76](https://github.com/jesseakc/sip/pull/76)).
