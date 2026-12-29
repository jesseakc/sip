# Read-only MCP gateway

`mcp_gateway` is an optional, replaceable interface package over the kernel
capability dispatcher. It exposes eligible authorized lookup capabilities as
MCP tools and handles bounded JSON-RPC requests with `std.json` only. It has no
external package dependency and no write path.

The package is a host/transport boundary, not a business plugin. Plugins cannot
enforce a shared read-only protocol boundary, cursor binding, metadata budget or
uniform non-disclosure across callers. The gateway owns those invariants while
each plugin keeps its lookup implementation and manifest metadata. Removing the
package leaves the kernel, host and plugins unchanged.

## API

- `handle(host, policy, context, config, request_json) -> response_json`
- `context_from_session(session, client_id, traceparent, metadata_budget) -> Option<Context>`
- `default_config()` / `config_valid(config)`
- `PROTOCOL_VERSION = "2025-06-18"`

Supported JSON-RPC methods:

| Method | Behavior |
| --- | --- |
| `initialize` | Requires `protocolVersion == "2025-06-18"`; returns server info and read-only tool capability metadata. Unsupported or malformed versions are rejected. |
| `tools/list` | Returns currently authorized capabilities as deterministic, sorted tools with bounded page size and optional opaque `nextCursor`. |
| `tools/call` | Invokes one authorized lookup capability with a bounded `key` argument. A JSON array result is paginated with `limit`/`cursor`. |

Every request re-evaluates `kernel.discover` (or `kernel.invoke`, which
recomputes the same readiness rules) for the current host, policy and session.
There is no stored catalog, grant cache or handler shortcut.

## Security invariants

- **Server-owned authority.** `Context` carries the host-resolved kernel
  `Session` (including `tenant_ref` and `actor_ref`), client id, optional
  validated traceparent and per-client metadata budget. Tool arguments only
  allow `key`, `limit` and `cursor`; authority fields such as `organization`,
  `tenant`, `actor`, `session` and `policy` are rejected.
- **Read-only surface.** Only lookup bindings are exposed. Every tool includes
  `readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true` and
  `openWorldHint: false`. Unknown write-like methods are rejected.
- **Recheck on every call.** Session revocation, epoch/permission changes,
  tenant opt-out, plugin disablement, dependency disablement, ambiguous
  capabilities, unhealthy telemetry/health and provider readiness are recomputed
  before discovery and invocation. Denials never invoke a handler.
- **Uniform public outcomes.** Callers see only `ok` or `unavailable` tool
  outcomes. Hidden, disabled, revoked, ambiguous, cross-tenant and unknown tool
  calls are indistinguishable; detailed policy and refusal codes are never
  serialized. No total tool count is exposed.
- **Safe catalog metadata.** Tool names are the stable capability names.
  Descriptions use only descriptor id, version and capability; schemas contain
  only generic lookup bounds. Raw manifests, permission names, dependency lists
  and refusal state are omitted.
- **Bounds and pagination.** Request and response byte bounds, maximum tools,
  page size, key/cursor length, description length and metadata budgets are
  enforced. Cursor tokens bind scope, tenant, actor, client, session epoch,
  page bounds and (for result paging) tool/key digest with SHA-256; tampered,
  cross-client, cross-scope or cross-key cursors fail closed.
- **Redaction and evidence.** Response `_meta` contains only an opaque hashed
  `evidenceId`, `kind`, public `outcome`, `readOnly` and optional validated
  `traceparent`. Keys, payloads, credentials, raw errors and authority details
  are not placed in metadata or error messages.
- **Per-client metadata budget.** `effective_metadata_budget` caps each
  client's tool metadata by `min(context.metadata_budget, config.max_metadata_bytes)`;
  catalog pages stop deterministically before exceeding it.

## Tests

`mcp_gateway_tests.blood` covers initialize/list/call, revocation after listing,
disabled dependencies, unhealthy/unmigrated telemetry, ambiguous tools,
hidden-versus-unknown equivalence, cross-tenant denial, count hiding and
redaction, pagination and cursor tampering, malformed JSON-RPC and unsupported
protocol versions, size/metadata bounds, no-write rejection and trap/sentinel
zero-handler checks.

## Limits

This is a pure protocol core, not a listener or authentication provider. A
transport must resolve the host identity context, enforce transport security
and bind the MCP session to that context. The local synthetic identity adapter
is the current source of host sessions; production OIDC/HTTP transport remains
outside this package. Cursor digests are deterministic binding checks, not
secret-keyed MACs. Lookup handlers remain trusted linked Blood code.
