# Plugin telemetry SDK and conformance

[Event contract](EVENTS.md) · [Tracing](TRACING.md) · [Development log](DEVLOG.md) · [Roadmap](ROADMAP.md)

OBS-003 adds one shared plugin telemetry interface in Blood's native SDK, with
stable error codes, health, logs, metrics, traces and a separate audit sink.
The [SDK package](sdk/contract.blood) still has no dependency on the kernel,
storage, a database driver or a hosted collector. Plugins depend only on
`sdk`; delivery and storage remain host/provider responsibilities.

## Interface

`sdk.Binding` keeps the descriptor and lookup and adds an optional
`telemetry` field. Existing bindings remain source-compatible while they
migrate: a binding without the field has `telemetry: .None`, which the
conformance harness reports as unmigrated. A migrated binding supplies
`sdk.Telemetry { interface_version: 1, ... }` with all hooks:

| Interface item | Contract |
| --- | --- |
| `sdk.ErrorCode` / `sdk.error_text` | Stable codes `not_found`, `invalid_input`, `unavailable`, `internal`; no free-form failure text |
| `errors` | Maps every `sdk.ErrorCode` to its exact stable text, verified by the harness |
| `health` | Returns a `sdk.Health` whose `healthy`/`degraded`/`unavailable` status matches the stable code `ok`/`degraded`/`unavailable` |
| `log` | Emits a stable lowercase code through a host `sdk.Sink`; payloads, marker text and secrets are invalid |
| `metric` | Emits a stable code and numeric `u64` value through the same sink |
| `trace` | Emits a stable code with a required, valid W3C `traceparent` |
| `audit` | Emits a stable code through a separate `sdk.AuditSink`/`AuditRecord`, so log or trace delivery cannot be confused with security audit |

SDK helpers `sdk.emit_log`, `sdk.emit_metric`, `sdk.emit_trace` and
`sdk.emit_audit` validate codes, trace context and the sink result. Signal codes
must be lowercase ASCII letters, digits, `_`, `.` or `:`, at most 64 bytes,
starting with a letter. The shared W3C trace validator also lives in
[sdk/trace.blood](sdk/trace.blood) so host events and plugin traces enforce the
same version-00 format.

Both shipped plugins ([assets](plugins/assets/lib.blood) and
[orders](plugins/orders/lib.blood)) now provide explicit health and telemetry
hooks delegating to the SDK helpers. No plugin imports storage or the kernel.

## Conformance harness

Use the reusable harness from any plugin test:

```blood
test "plugin conformance" {
    let report = sdk.check_conformance(my_plugin.binding())
    assert sdk.report_ok(report)
    assert report.failed.is_empty()
}
```

`sdk.check_conformance` checks the descriptor (`0.1.0`, functional, one unique
capability, non-empty unique permissions, valid unique dependencies without a
self-edge), invokes a synthetic lookup and requires JSON or absence, verifies
interface version `1`, checks stable error texts, validates health, and calls
every telemetry/audit hook with accept and reject sinks plus invalid codes and
trace contexts. The report carries stable check names in `passed` and `failed`
vectors.

The same harness also runs from the CLI against the two shipped plugins:

```sh
./out/sip conform
```

It prints a deterministic JSON array with the plugin id, `ok`, `passed` checks
and empty `failed` checks. A failing plugin would return exit code `1` without
preventing the other plugin's report from being shown.

## Evidence and migration notes

Native tests validate both shipped bindings and an independent test binding,
and reject incompatible bindings: unmigrated `telemetry: .None`, bad health
code, wrong stable error text, a log hook that ignores the reject sink, unsupported `sip_version`,
duplicate capabilities, empty permissions, a self-dependency and non-JSON
lookup output. Contract tests run `./out/sip conform` and assert the complete
check set for both shipped plugins.

Migration is incremental at source level: add the `telemetry` field and hook
implementations to one binding at a time; the existing lookup contract and
`Descriptor` are unchanged. No stored data or SQL migration is involved.
Health reporting is validated by the harness but automatic host readiness
enforcement and lifecycle transitions remain with the host lifecycle work
([#64](https://github.com/jesseakc/sip/pull/64), [#27](https://github.com/jesseakc/sip/pull/27)).
Remote plugins, collector storage and audit persistence remain separate
out-of-scope infrastructure ([#75](https://github.com/jesseakc/sip/pull/75),
[#76](https://github.com/jesseakc/sip/pull/76)).
