# Unified AI-forward API engine

`api_engine` is an optional composition package over `kernel` and `sdk`. It
turns a kernel `Host`, `Policy` and `Session` into one deterministic operation
registry for reads and mutations, exposes MCP/tool-calling-friendly metadata,
and maps execution to two stable public envelopes.

## Placement rule

The engine owns no business rules and no policy state. It does not import a
domain plugin in production code. Its shared invariants are cross-cutting:
every transport and agent adapter must use the same authorized read/mutation
dispatch, collapse refusals identically, bound metadata and output, and enforce
mutation audit/outbox hooks before a state commit. A plugin or one transport
cannot guarantee that for all other callers, so this package is a replaceable
interface adapter. Removing `api_engine` leaves the kernel, host, plugins,
`transport`, `mcp_gateway`, `outbox` and `storage` unchanged.

## Engine and discovery

- `Engine { host, policy, session, config }` is created with
  `api_engine.new(host, policy, session, config) -> Option<Engine>`. Invalid
  configuration returns `None`; stale or unauthorized sessions are allowed to
  construct an engine and fail closed on every discovery/execute call.
- `Engine.with_session(session)` returns an engine with a fresh session.
- `read_operations(engine)` uses `kernel.discover`; `mutation_operations(engine)`
  uses `kernel.discover_mutations`; `operations(engine)` merges them in
  deterministic name order and excludes a name that collides across kinds.
- `find_operation`, `read_count` and `mutation_count` are convenience lookups.
- Each `Operation` contains only safe metadata: stable capability/tool name,
  kind (`read`/`mutation`), bounded description, operation name, plugin id and
  version, required permission, read-only flag and maximum output size.

Readiness is never cached. Permission, policy, enablement, dependency, provider,
telemetry, ambiguity and session checks are recomputed by the kernel for each
discovery and execution call.

## Tool metadata and schemas

- `input_schema_json(operation, config)` emits a deterministic JSON Schema.
  Reads accept only `key`. Mutations accept `key`, `expected_version`,
  `idempotency_key`, `payload` and an optional `approval` token with fields
  `id`, `operation`, `resource_key`, `proposed_version`, `actor_ref` and
  `expires_at`; unknown properties are rejected.
- `tool_metadata_json(operation, config)` emits `name`, bounded `description`,
  `inputSchema`, `requiredPermission`, `readOnly`, `maxOutputBytes` and tool
  annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`,
  `openWorldHint`).
- `catalog_json(engine)` returns
  `{"schema_version":1,"tools":[...],"metadata_bytes":N}` within
  `Config.max_operations` and `Config.max_metadata_bytes`. Tool order and JSON
  bytes are deterministic, and the total tool count is not exposed.

`Config` bounds request size, operation count, metadata bytes, description
bytes, output bytes, lookup key bytes and mutation payload bytes.

## Execution envelopes

- `execute_read(engine, request)` calls `kernel.invoke` for a read request.
- `execute_mutation(engine, request, now, load_record, find_idempotency, commit,
  append_audit, enqueue_outbox)` calls `kernel.invoke_mutation` with the current
  session, policy, host, record loader, idempotency lookup and hooks.
- `execute(engine, request, ...)` dispatches by request kind.

Successful responses are deterministic:

```json
{"schema_version":1,"status":"ok","kind":"read","operation":"probe_get","read_only":true,"data":{...},"meta":{"evidence_id":"ev:...","traceparent":"..."}}
```

Every refusal (unknown or hidden operation, missing record, denied permission,
revoked/inactive/stale/foreign session, invalid mutation shape, missing
idempotency/version/approval, conflict, hook failure or oversized output) uses
the same coarse envelope with no operation, key, payload, policy reason,
permission, plugin id or approval token:

```json
{"schema_version":1,"status":"unavailable","error":{"code":"not_found","message":"not found"},"meta":{"evidence_id":"ev:...","traceparent":"..."}}
```

`evidence_id` is a SHA-256-derived opaque reference over the trusted numeric
tenant/actor/session epoch and a scope label; raw keys, payloads and trace
metadata never enter it. A valid W3C `traceparent` is echoed only in `meta`;
malformed values are dropped. Responses larger than `Config.max_output_bytes`
collapse to the unavailable envelope.

## Mutation hooks and retries

`enforce_commit(transaction, append_audit, enqueue_outbox, commit)` validates
the kernel `MutationCommit` (including its audit draft and outbox entry), then
requires both the audit and outbox hooks to succeed before calling the final
state commit callback. A failed audit or outbox hook therefore leaves the
business state uncommitted. The callbacks remain caller-supplied so deployments
can wire durable audit/outbox adapters or transactional storage.

Idempotency is handled by the kernel mutation contract: `find_idempotency`
returns an existing `sdk.IdempotencyRecord`, a matching retry replays the
original output without invoking the handler or commit hooks again, and a
changed payload under the same key is refused.

## Request adapters

- `TransportRequest` mirrors the minimal versioned transport shape (method,
  path, raw query, body, optional traceparent). `adapt_transport_request`
  accepts `GET /v1/capabilities/{capability}?key=...` and strict
  `POST /v1/mutations` JSON bodies mirroring `transport`'s mutation contract,
  with optional `approval`. It does not perform authentication or origin/TLS
  checks; the trusted transport still owns those and supplies the Engine session.
- `adapt_mcp_tool_call(engine, encoded)` validates a strict JSON-RPC 2.0
  `tools/call` document, resolves the operation kind from the authorized
  registry (or argument shape for unknown/hidden tools), rejects authority
  fields, and returns an `ExecuteRequest`. Unknown and hidden tool names still
  adapt so execution returns the same unavailable envelope.

## Tests

`api_engine_tests.blood` covers discovery/filtering (including the real
`sip-work-orders` mutation binding and dependency/policy hiding), schema and
tool metadata generation, deterministic catalog serialization, authorized read
and mutation calls, transport and MCP adaptation, rejected authority fields,
revoked/stale/foreign zero-handler denials, missing idempotency/version/approval,
idempotent replay and payload mismatch, audit/outbox hook enforcement, unknown
versus hidden response equivalence, metadata/output/description bounds and
sensitive-value redaction.

Run from `blood/`:

```sh
blood check api_engine
blood lint api_engine
blood test api_engine --engine native
./verify.sh
```

## Limitations

- This is a local protocol core, not an HTTP listener, MCP server or identity
  provider. `transport` and `mcp_gateway` remain the concrete transport/gateway
  packages; the adapters here mirror their minimal request shapes and can be
  replaced by direct use of those packages.
- Transport query adaptation does not percent-decode keys or implement full
  HTTP parsing; malformed query/body input returns `None`.
- Audit/outbox hook enforcement is fail-closed ordering over caller-supplied
  callbacks. True atomicity across state, idempotency, audit and outbox depends
  on the composed commit adapter; a failed outbox hook after a successful audit
  hook requires the audit adapter to be idempotent/compensating.
- The catalog/description and mutation schema do not encode plugin-specific
  payload schemas or dynamic approval requirements; domain payload rules stay in
  each plugin's approval policy and handler.
- No production OIDC, durable rate limiting, network transport or real
  Postgres/outbox integration is claimed here.
