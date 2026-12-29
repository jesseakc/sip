# Versioned HTTP/JSON transport adapter

The [`transport`](transport/lib.blood) package is a deterministic HTTP/JSON
adapter core over the same [`kernel.invoke`](kernel/lib.blood) dispatcher used
by the CLI. It has no network dependency: `Gateway.handle` maps a `Request` to a
`Response`, and `Loopback` turns a wire-shaped request into a `Request` for
deterministic tests.

## Placement rule

Transport policy belongs in the host boundary rather than in a domain plugin:
every transport must apply the same authenticated context, refusal collapse,
origin/TLS/proxy checks and redacted logging. A plugin cannot guarantee those
cross-cutting rules for other plugins. The gateway is therefore a replaceable
composition adapter, not a kernel change; the empty host and all existing
plugins keep working without it. Business rules remain in plugins and the
mutation callback contract leaves write semantics to the package that owns them.

## Request and response

`Request` carries the method, path, raw query, headers, bounded body, request id,
validated-or-ignored `traceparent`, explicit `Origin`, and server-side transport
facts (`remote`, `tls`, `forwarded_proto`, `received_at_ms`). Caller-supplied
organization, actor, tenant or role fields are never accepted as authority.

Routes are versioned under `/v1`:

| Route | Result |
| --- | --- |
| `GET /v1/health` | Deterministic JSON: `schema_version`, `status`, `ready` from current kernel readiness. |
| `GET /v1/capabilities` | Discovery over `kernel.discover` with `limit`/`cursor` pagination envelope: `schema_version`, `capabilities`, `next_cursor`, `has_more`. |
| `GET /v1/capabilities/{capability}?key=...` | Authorized read through `kernel.invoke`. Returns the handler's JSON unchanged, preserving flat asset shapes and work-order `data` envelopes. |
| `POST /v1/mutations` | Optional strict JSON mutation contract when a `MutationBinding` callback is composed. |

`Response` contains status, safe headers, JSON body, request id and normalized
`traceparent`. Successful and error responses carry `X-Request-ID`,
`Cache-Control: no-store`, `X-Content-Type-Options: nosniff`,
`Referrer-Policy: no-referrer`, a restrictive `Content-Security-Policy` and
`X-Frame-Options: DENY`; HTTPS responses also carry HSTS. CORS emits only an
exact allowlisted origin (never `*`), `Vary: Origin` and explicit allowed
methods/headers on preflight.

## Authentication and boundaries

- All authentication goes through the replaceable `IdentityBinding.verify`
  callback. `default_identity` wraps the existing `identity` adapter; deployments
  can replace the callback while keeping the same decision contract.
- A missing, unknown, revoked, stale, wrong-purpose or membership-denied
  credential produces the same generic `401` response.
- Every non-preflight request requires an explicit allowlisted `Origin`, HTTPS
  (direct TLS or `X-Forwarded-Proto: https` from a configured trusted proxy),
  a non-empty remote peer, valid bounded headers and a valid JSON content type
  where applicable. Untrusted proxy headers fail closed.
- Missing origin, missing TLS, untrusted proxies and invalid forwarded schemes
  all collapse to the same generic `403` response. Kernel `Missing` and public
  `Unavailable` (hidden, denied, disabled or stale) collapse to the same `404`
  response. Detailed policy reasons never leave host diagnostics.
- `Config` is validated at construction. Production configuration fails closed
  if HTTPS is disabled, an origin is not `https://`, an origin list contains
  `*` or duplicates, or bootstrap/test modes are enabled.
- Preflight `OPTIONS` requires an allowed origin and explicit
  `Access-Control-Request-Method`/`Headers` values; it does not require a token.

## Inputs, limits and rate limiting

Query parsing rejects duplicate names, unknown names, malformed percent
escapes, empty segments and out-of-range limits/cursors. Cursor values are
bounded `c1:<offset>` strings checked against the current result length.
Malformed JSON, duplicate/unknown JSON fields, wrong types and authority fields
such as `organization` are rejected without echoing the body.

Body, header count/size, target length and response size are bounded by `Config`.
Errors use one stable schema:

```json
{"schema_version":1,"error":{"code":"not_found","message":"not found"},"request_id":"req-1"}
```

Per-actor and per-tenant fixed-window rate limits use bounded bucket state (LRU
eviction) and return `429` with `Retry-After` seconds. The handler consumes
timestamps from `received_at_ms`, so rate-limit tests are deterministic.

Headers are validated for token names, duplicate names and control bytes;
request ids are restricted to bounded safe ASCII; traceparents are normalized
or dropped; response headers are constructed only from validated/static values.
`Gateway.logs` exposes bounded redacted log entries containing only request id,
static route label, method, status, public code, trusted numeric references and
normalized trace context. Tokens, lookup keys, bodies, payloads, query strings
and detailed policy reasons are omitted.

## Mutation callback contract

`POST /v1/mutations` accepts a strict object with exactly these fields:

```json
{"capability":"sip_assets_get","key":"A1","expected_version":2,"idempotency_key":"idem-1","payload":"opaque"}
```

The callback receives the authenticated `kernel.Session` plus those fields and
returns `Applied { revision }`, `Conflict`, `InvalidInput` or `Unavailable`.
Without a composed callback the route fails closed as `404`. A denied or
malformed request never reaches the callback.

## Verification and limitations

`transport/transport_tests.blood` covers routes, flat/data preservation,
auth/revocation/tenant isolation, replaceable callback injection, origin/CORS
preflight, proxy trust, HTTPS enforcement, rate limits and bounded state,
pagination/cursor bounds, malformed input, header injection/escaping, error
collapse and redacted logs. `./verify.sh` runs the full workspace checks.

Limitations: no real socket listener, TLS termination or HTTP parser is
included; `Loopback` is synthetic and deterministic. There is no production
OIDC adapter, durable rate-limit store or shared write dispatcher yet. The
mutation route is a callback contract only and does not itself commit state,
audit or outbox records. `Map`-style HashDoS-resistant storage is not needed
for the numeric rate-limit buckets, and embedded NUL/non-ASCII control bytes
are rejected rather than normalized.
