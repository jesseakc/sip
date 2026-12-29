# AI-first provider and router layer (Blood)

[Architecture decision](SIPCORE.md) · [Plugin contract](PLUGIN-CONTRACT.md) · [Provider configuration](PROVIDERS.md) · [Development log](DEVLOG.md)

The [ai package](ai/lib.blood) defines the model-agnostic capability contracts
and router for generation, embeddings, reranking and vision. It is a
standalone workspace package with no external dependencies: it uses only the
standard library plus the existing workspace `providers` secret/redaction
contract and `sdk` stable-code validation. It is deliberately not wired into
the demo app in this slice.

## Why this belongs in the host contract

The host must enforce the shared invariants that no single feature plugin can
guarantee consistently: disabled-by-default activation, explicit
per-tenant/deployment profile selection, typed secret references, fail-closed
readiness probes with no silent fallback, bounded per-tenant budgets, refusal
of write/remediation tool effects, prompt data/instruction separation, and
redacted audit correlation. Provider clients, model vendors, transport,
credentials and domain prompts remain behind replaceable `ProviderAdapter`
implementations and deployment configuration. Removing the `ai` package leaves
the minimal host, plugins and business capabilities unaffected.

## Capability contracts

Every request carries `RequestMeta` (`tenant_ref`, `request_id`, `trace_id`,
`timeout_ms`, non-streaming `stream` flag). All four capabilities have explicit
request and response types:

| Capability | Request | Response hooks |
| --- | --- | --- |
| Generation | `GenerationRequest` (`Message`s with `InputTrust`, `SourceRef`s, read-only `ToolSpec`s, `ToolChoice`, optional `output_schema`, token bound) | `text`, optional `structured` JSON, proposal-only `ToolCall`s, verified `citations`, `usage`, `provenance`, `finish`, `read_only`, non-streamed |
| Embeddings | `EmbeddingRequest` (`texts`, `max_dimensions`) | bounded `vectors`, `usage`, `provenance` |
| Reranking | `RerankRequest` (bounded query/documents/sources, `top_k`) | ordered `RerankScore`s with optional verified citations, `usage`, `provenance` |
| Vision | `VisionRequest` (messages, typed image metadata with untrusted `alt_text`, sources, token bound) | `text`, verified `citations`, `usage`, `provenance`, read-only/non-streamed |

`AiError` and `error_code()` are deterministic, machine-readable and contain
no free-form input or secret material. Runtime validation rejects oversized
inputs/outputs, malformed JSON, unknown/undeclared tool calls, unapproved tool
calls, citations outside the authorized source set, response `read_only = false`,
streamed responses and token budget overruns. Streaming is non-streaming-first:
requests with `stream = true` and streamed adapter responses fail closed with
`streaming_unsupported`.

## Explicit selection, disabled default and no fallback

`default_config()` is disabled and has no profiles, tenants, deployment
selection, model or provider. Starting with `enabled = false` does not resolve
secrets or probe adapters.

Enabling AI requires `config.enabled = true`, a `ProviderProfile` with an
explicit `model` and adapter, and a `TenantPolicy` with `enabled = true` and an
explicit profile selection. A tenant may select its own profile; otherwise an
explicit `deployment_profile` may be selected. A configured tenant profile
never falls back to the deployment profile or to any other profile. Requests
also require the host-resolved `tenant_ref` to match `request.meta.tenant_ref`.

Each profile declares its `capabilities`, typed `secret_ref`
(`providers.SecretReference`: only `env:NAME` or `file:/path`; pasted
credentials are rejected), optional absolute `endpoint` (requires `secret_ref`)
and `required` flag. Capability selection checks both tenant
`allowed_capabilities` and the selected profile's capabilities.

## Secrets, probes, readiness and redaction

Profiles never store raw keys. `start()` resolves each profile's typed secret
reference through a replaceable `providers.SecretProvider` using
`providers.resolve_secret()`. Missing, empty or unreadable secrets make the
profile fail closed (`secret_unresolved`) before probing or calling an adapter;
a required profile failure sets `startup_ok = false` and blocks calls with
`provider_not_operational`, while an optional failure degrades only that
profile. A configured profile is not operational until its adapter's readiness
probe returns `.Ready`; `.Unready` yields `probe_failed`. No other profile is
attempted and no cloud fallback exists.

Resolved `providers.SecretValue` values are held only in private runtime state
and handed to an adapter via its explicit argument (or the explicit
`expose_profile_secret()` escape hatch). `diagnostics()`,
`diagnostics_render()`, `health()` and `readiness()` are redacted: environment
references remain visible as pointers, file references become
`file:[REDACTED]`, endpoint userinfo/paths/queries are redacted, and secret
values never appear in config, reports, errors or audit records.

## Per-tenant budgets and validation

Each `TenantPolicy` carries `Budgets`: input bytes, output bytes, per-request
and total tokens, request count, item count, embedding dimensions and
timeout bound. Invalid budgets fail configuration validation. Request and
response checks enforce hard limits and tenant usage is tracked independently
per tenant; exhausting one tenant's request/token budget does not affect
another.

## Data versus instructions, tools and read-only behavior

`Message.trust` distinguishes `Instruction` from `UntrustedData`. System-role
messages may not carry untrusted instruction authority and tool-role results
must be tagged untrusted data (`untrusted_instruction` otherwise). Untrusted
content is never interpreted as a directive by the synthetic adapter and is
never echoed into synthetic answers or audit records.

Tools are read-only proposals. `ToolSpec.effect` may only be `ReadOnly`;
`Mutating` and `Remediation` effects fail closed with `write_not_allowed`.
Tenants may deny tools entirely with `allow_tools = false` (`tool_not_allowed`).
Response tool calls must name a declared read-only tool, carry valid JSON
object arguments and set `requires_approval = true`; they are returned for an
agent/host approval flow and never executed by this package. There is no
write or automatic remediation API.

Generation supports structured output via `output_schema` (validated as a JSON
object and returned as `structured` when required) and tool-calling shape
suitable for AI/MCP agents. Rerank and vision citations are checked against
the request's bounded `SourceRef` set; provenance is stamped by the runtime
from the selected profile and request metadata (adapter-supplied provenance is
overwritten).

## Audit and trace correlation

Every call (including disabled/refused calls) appends a bounded `AuditRecord`
(up to 64 in memory) containing schema version, tenant, request ID, trace ID,
capability, selected profile/adapter/model, outcome/error code, byte counts,
citation/tool counts and `read_only`. Records never include prompts, evidence
text, arguments or secrets. `start_with_hook()` accepts a replaceable
`AuditHook { name, emit: fn(AuditRecord) }` for forwarding to a host audit
sink.

## Deterministic synthetic adapter

[ai/synthetic.blood](ai/synthetic.blood) provides `synthetic_adapter()` with
deterministic generation, embeddings, reranking and vision, plus
`synthetic_profile(profile_id, model)` (model always supplied explicitly) and
`synthetic_tenant(...)`. It is suitable for tests and offline compositions:
embeddings and rerank order are deterministic, citations come only from the
request source set, structured output is valid JSON, tool calls are
approval-required proposals, and untrusted content is treated as data only.

## Tests and verification

[ai/ai_tests.blood](ai/ai_tests.blood) has 14 native tests covering disabled
default (including no probes/calls when disabled), explicit enablement and
deployment/tenant selection, capability selection, missing secret and failed
probe fail-closed behavior, no fallback, per-tenant budgets and bounds,
redaction of endpoints/references/secret values, deterministic synthetic
capabilities, prompt-injection data tagging, citations, structured/tool-call
shape and write/remediation denial, tenant isolation and mismatch, malformed
responses/timeouts, audit/trace hooks and config validation.

Run from `blood/`:

```sh
./verify.sh
```

The package has zero lint findings and is included in the workspace members.

## Limitations

- No outbound HTTP/cloud/local provider client is implemented here; adapters
  are function-pointer interfaces wired by the host/composition root. A
  production adapter must supply real probes, deadlines, retries and network
  policy.
- Streaming is rejected rather than partially supported in this slice.
- Structured output validates JSON syntax/object shape and bounded size; full
  JSON Schema evaluation of provider output is left to callers/adapters.
- Token usage for the synthetic adapter is a deterministic heuristic estimate,
  not a tokenizer count.
- Secrets are resolved once at start-up; rotation requires restarting the
  runtime.
- The audit buffer is bounded at 64 records in memory; production hosts should
  attach `AuditHook` to durable audit storage.
- This package is not yet wired into `app/main.blood`; composition and CLI
  contract tests remain a later slice.
