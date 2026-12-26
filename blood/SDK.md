# Plugin telemetry SDK and conformance

[Event contract](EVENTS.md) · [Tracing](TRACING.md) · [Development log](DEVLOG.md) · [Roadmap](ROADMAP.md)

OBS-003 adds one shared plugin telemetry interface in Blood's native SDK, with
stable error codes, health, logs, metrics, traces and a separate audit sink.
The [SDK package](sdk/contract.blood) has no dependency on the kernel, storage,
a database driver or a hosted collector. Plugins depend only on `sdk`; delivery
and storage remain host/provider responsibilities.

## Interface

`sdk.Binding` keeps the descriptor and lookup and adds an optional `telemetry`
field. Existing bindings remain source-compatible while they migrate
(`telemetry: .None`), so migration can proceed one binding at a time; however,
normal kernel dispatch refuses unmigrated or nonconforming bindings. A migrated
binding supplies `sdk.Telemetry { interface_version: 1, ... }` with all hooks:

| Interface item | Contract |
| --- | --- |
| `sdk.ErrorCode` / `sdk.error_text` | Stable codes `not_found`, `invalid_input`, `unavailable`, `internal`; no free-form failure text |
| `errors` | Maps every `sdk.ErrorCode` to its exact stable text |
| `health` | Returns a `sdk.Health` whose `healthy`/`degraded`/`unavailable` status matches the stable code `ok`/`degraded`/`unavailable` |
| `log` | Emits a stable lowercase code through a host `sdk.Sink`; payloads, marker text and secrets are invalid |
| `metric` | Emits a stable code and numeric `u64` value through the same sink |
| `trace` | Emits a stable code with a required, canonical W3C `traceparent` |
| `audit` | Emits a stable code through a separate `sdk.AuditSink`/`AuditRecord`, so log or trace delivery cannot be confused with security audit |

SDK helpers `sdk.emit_log`, `sdk.emit_metric`, `sdk.emit_trace` and
`sdk.emit_audit` validate codes, trace context and the sink result. Signal codes
must be lowercase ASCII letters, digits, `_`, `.` or `:`, at most 64 bytes,
starting with a letter. The shared W3C trace validator also lives in
[sdk/trace.blood](sdk/trace.blood) so host events and plugin traces enforce the
same canonical output format.

Both shipped plugins ([assets](plugins/assets/lib.blood) and
[orders](plugins/orders/lib.blood)) provide explicit health and telemetry hooks.
No plugin imports storage or the kernel.

## Runtime enforcement versus conformance

The kernel enforces mandatory telemetry on every discovery and invocation:
`descriptor_ok`/`refusal` require valid descriptor invariants
(`sdk.plugin_descriptor_valid`) and `sdk.telemetry_usable(binding.telemetry)`.
That runtime gate requires interface version `1`, exact stable error texts and
valid health that is not `Unavailable`. A binding with `.None`, version `0`,
invalid error mapping, invalid health or `Unavailable` health is hidden from
discovery and refused with zero handler execution. Shipped plugins report
healthy; a plugin that reports `Unavailable` may still pass the structural
conformance harness but is blocked at runtime readiness.

The conformance harness is a separate, stronger development/CI check:

- **Static contract validation:** descriptor `sip_version = "0.1.0"`,
  functional type, `enabled_by_default = false`, one unique valid capability,
  non-empty unique permissions, valid unique dependencies without a self-edge,
  and JSON or absent synthetic lookup output.
- **Behavioral hook checks:** invokes health/error hooks and every
  log/metric/trace/audit hook with content-validating sinks (kind, exact code,
  metric value, traceparent, audit record code), reject sinks, and invalid
  codes/trace contexts. Wrong signal kind, constant code, wrong metric value or
  dropped traceparent fails the harness.
- **Runtime enforcement:** kernel readiness gates described above. Log,
  metric, trace and audit hooks are not invoked during dispatch; therefore a
  failing plugin hook cannot suppress mandatory host events, which are produced
  by the host independently.

## Conformance harness

Use the reusable harness from any plugin test:

```blood
test "plugin conformance" {
    let report = sdk.check_conformance(my_plugin.binding())
    assert sdk.report_ok(report)
    assert report.failed.is_empty()
}
```

`sdk.check_conformance` returns a report with stable check names in `passed`
and `failed` vectors. The same harness runs from the CLI against the two
shipped plugins:

```sh
./out/sip conform
```

It prints a deterministic JSON array with the plugin id, `ok`, `passed` checks
and empty `failed` checks. A failing plugin would return exit code `1` without
preventing the other plugin's report from being shown.

## Evidence and migration notes

Native tests validate both shipped bindings and an independent binding with
its own lookup and hook implementations, and reject incompatible bindings:
unmigrated `telemetry: .None`, wrong interface version, invalid health, wrong
error text, wrong signal kind/code/value, constant audit code, ignoring a
reject sink, unsupported `sip_version`, `enabled_by_default = true`, duplicate
capabilities, empty permissions, a self-dependency and non-JSON lookup output.
Runtime tests verify uninstrumented/nonconforming/unavailable plugins are
hidden and refused without executing their trap handler. Contract tests run
`./out/sip conform` and assert the complete 12-check set for both shipped
plugins, and verify the SDK package has no dependencies or extra capabilities.

Migration is incremental at source level: add the `telemetry` field and hook
implementations to one binding at a time; the descriptor and lookup contract
are unchanged, and a migrated binding must pass runtime readiness before it is
served. No stored data or SQL migration is involved. Automatic host lifecycle
transitions for degraded health, remote plugin transport and collector/audit
persistence remain separate out-of-scope infrastructure
([#64](https://github.com/jesseakc/sip/pull/64), [#27](https://github.com/jesseakc/sip/pull/27), [#75](https://github.com/jesseakc/sip/pull/75),
[#76](https://github.com/jesseakc/sip/pull/76)).
