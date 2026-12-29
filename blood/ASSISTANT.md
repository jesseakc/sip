# Optional evidence-grounded diagnostics assistant

[Event contract](EVENTS.md) · [Tracing](TRACING.md) · [Development log](DEVLOG.md) · [Roadmap](ROADMAP.md)

OBS-008 adds an optional, offline-first, read-only diagnostics assistant in the
replaceable [assistant package](assistant/lib.blood). It is disabled by default,
requires explicit configuration and provider injection, has no network or write
capability and returns only advisory answers grounded in cited diagnostics
evidence. A deterministic local synthetic provider and evidence adapter make the
whole path testable without a real model or hosted service.

## Placement rule

The shared invariant is that an optional diagnostic helper cannot read across
tenants, execute remediation actions, leak untrusted log text as authority or
turn an absent model into a mandatory dependency. A plugin could own a
vendor-specific model integration, and model routing/inference remain provider
responsibilities. The host owns the authorization decision
(`kernel.diagnostics_read_allowed`, requiring an active matching session and
`diagnostics:read`), the replaceable adapter boundary lives in this package and
the synthetic provider is selected only by explicit composition. The assistant
package declares no host capabilities (`caps: []`) and depends only on `sdk`
and `kernel`. Regression tests in
[assistant_tests.blood](assistant/assistant_tests.blood) prove default
disablement, authorization denial, grounding, bounded processing and injection
handling while unrelated plugins continue to work.

## Configuration and bounds

`assistant.default_config()` starts **disabled** (`enabled = false`). `Config`
sets explicit caps validated by `config_valid` and enforced by
`Assistant.new` / `Assistant.ask`:

| Field | Default | Hard ceiling | Purpose |
| --- | ---: | ---: | --- |
| `enabled` | `false` | — | Explicit opt-in; disabled calls return `.disabled` before any read or provider call |
| `max_question_bytes` | 512 | 2048 | Reject empty or oversized questions before reading evidence |
| `max_evidence` | 8 | 32 | Maximum evidence items requested/considered/cited |
| `max_evidence_text_bytes` | 1024 | 4096 | Truncate untrusted log text at a UTF-8 boundary |
| `max_answer_bytes` | 2048 | 4096 | Reject oversized provider output rather than returning it |

Zero limits, inverted count limits and values above the hard ceiling fail
validation; `Assistant.new` returns `.None`. There is no hidden default model:
providers and evidence adapters are explicit `Provider` / `EvidenceSource`
structs injected into `Assistant.new`.

## Interfaces

`EvidenceSource.read(EvidenceRequest) -> Option<Vec<EvidenceItem>>` receives only
the host-selected opaque tenant reference, bounded question and item limit. An
evidence item carries a stable `evidence_id` (`event:<tenant>:<n>`,
`record:<tenant>:<n>` or `trace:<tenant>:<n>`), the opaque tenant reference,
kind, canonical UTC observation time, optional 32-hex trace ID, stable outcome
code and untrusted log/diagnostic `text`. `Assistant.ask` validates every
returned item: wrong-tenant evidence, malformed identifiers/timestamps/trace
IDs or invalid kinds cause fail-closed `evidence_rejected` with zero provider
execution. Evidence text is truncated to the configured bound; the synthetic
provider ignores it for answer construction.

`Provider.synthesize(ProviderRequest) -> ProviderReply` receives only the
bounded question and bounded evidence views (no tenant reference, credentials or
session data). The reply contains candidate advisory text and cited evidence
IDs. The assistant verifies that every cited ID exists in the authorized
evidence set, that the answer text contains each cited ID, that the answer is
non-empty and within `max_answer_bytes`, and that at least one citation exists.
Any ungrounded, missing or oversized reply becomes `insufficient_evidence` with
empty citations and a "Cannot answer" message, never a partially trusted answer.

## Authorization and tenant isolation

`Assistant.ask(assistant, policy, session, target_tenant_ref,
current_tenant_ref, question)` calls `kernel.diagnostics_read_allowed` before
reading evidence or invoking the provider. It requires:

- an active session with matching epoch and non-empty actor/organization;
- an organization matching the supplied host policy;
- `diagnostics:read` permission;
- positive, equal target and current tenant references.

Cross-tenant targets, stale/inactive/foreign sessions and callers without the
diagnostic permission return `status: "unauthorized"` with no citations and
zero evidence/provider calls. The evidence adapter also receives the selected
tenant only; a misbehaving adapter that returns another tenant's item is
rejected before the provider runs.

## Grounding, prompt injection and no write path

Every `grounded` answer includes at least one `Citation { evidence_id, kind,
trace_id, observed_at }` and its text contains each cited ID. When no matching
evidence exists, or a provider returns no verifiable citation, the assistant
returns `insufficient_evidence` with empty citations and an explicit "Cannot
answer" message.

Untrusted log text is treated strictly as data: the synthetic provider never
interprets, executes or echoes directives from evidence text, and the host
citation check ignores IDs mentioned inside text. The synthetic fixture includes
a misleading log line instructing deletion and naming a fake `event:999:999`;
the answer neither obeys it nor cites the fake ID. The answer has
`read_only: true`, the package has no filesystem/environment/network capability
and there is no mutation, command or remediation callback in any interface.

## CLI demo and tests

From `blood/`:

```sh
./out/sip assistant-demo
```

The command prints a deterministic JSON array of five scenarios:
`disabled_default`, `grounded_citation`, `insufficient_evidence`,
`cross_tenant_denied` and `misleading_log_injection`. It uses only the synthetic
provider/evidence fixture.

Native tests cover default disablement, explicit enable and provider injection,
configuration validation, grounded event/trace/record citations, insufficient
evidence, ungrounded-provider rejection, cross-tenant/stale/foreign/unprivileged
denial, zero-read/zero-provider checks through trap callbacks, misleading log
handling, bounded question/evidence/text/answer handling and the read-only
result shape. Python contract tests run the CLI demo and assert the same
properties plus the package's empty capability list and lack of write APIs.

## Migration and limits

Pure additive local package and host authorization helper; no stored schema or
SQL migration is involved. Existing plugins and the kernel event envelope are
unchanged, and an installation that does not link the assistant package behaves
exactly as before. This slice ships only a deterministic synthetic provider and
fixture adapter: there is no real model, embedding store, network transport,
evidence persistence or alerting. Production deployments must provide their own
authorized evidence adapter and model provider behind these interfaces and
preserve the same host authorization, bounded-input/output and citation checks.
