# Identity, session and tenant boundaries

[Architecture decision](SIPCORE.md) · [Plugin contract](PLUGIN-CONTRACT.md) ·
[Event contract](EVENTS.md) · [Development log](DEVLOG.md) · [Roadmap](ROADMAP.md)

This slice ports the identity and tenant boundary behavior from the reference
auth crates (active account and membership, RBAC roles and permissions, session
epoch, access/refresh token purpose, logout/revocation) and the deployment
boundary assumptions from PRs #3, #30 and #31 into the Blood host. It is a
synthetic local reference adapter, not production authentication or database
row-level security.

## Placement rule and kernel justification

1. **Shared invariant:** a protected dispatch, direct call, cached result or
   background job must revalidate the current account, membership, role,
   session epoch, token purpose and revocation before any handler executes.
   The tenant policy and trusted tenant/actor references come from that verified
   session, never from a caller fixture argument.
2. **Plugin approach considered:** a domain plugin or transport adapter could
   implement its own token checks, but then a second transport, cache or queued
   job could skip them or use stale cached grants.
3. **Why host ownership is necessary:** the kernel already recomputes policy,
   permission and dependency checks on every invocation. The new
   [identity](identity/lib.blood) package is a replaceable provider boundary
   composed by the app, not imported by the kernel. It turns current host identity
   state into a finite `kernel.Session`; the kernel independently rejects stale,
   inactive, revoked, wrong-purpose and mismatched-tenant sessions and wildcard
   permissions are limited to the trusted Admin role.
4. **Regression tests:** [identity tests](identity/identity_tests.blood) cover
   active, stale, inactive account, inactive membership, wrong purpose, foreign
   claim, unknown token, revoked token, logout/epoch bump, role change, origin,
   trusted proxy, bootstrap and duplicate-record denial on dispatch, direct,
   cached and background job paths, including trap-handler zero-execution proof
   and tenant-scoped cache/ref checks.

## Replaceable local adapter

[identity](identity/lib.blood) has no filesystem, network, clock or environment
capability and depends only on `sdk` and `kernel`. Its local records are
synthetic:

| Type | Trusted fields |
| --- | --- |
| `Account` | Stable actor ID, opaque `actor_ref`, active flag, current `auth_epoch` |
| `Membership` | Actor, organization, opaque `tenant_ref`, role, active flag |
| `Token` | Opaque local token record, actor, organization, purpose, epoch, revoked flag |
| `Directory` | Accounts, memberships, tokens, allowed origins, trusted proxies, HTTPS requirement and one-time bootstrap secret |
| `Request` | Host-supplied token plus origin/peer/forwarded-proto context |

The adapter never hashes or checks production credentials; tokens are lookup
keys into synthetic records. A real identity provider can replace this package
behind the same decision contract while the app composition and kernel stay
unchanged.

`evaluate_access` / `resolve_access` require:

- a configured, exact-match allowed origin (empty allowlist denies by default);
- HTTPS when configured, including an allowlisted scheme or trusted proxy
  forwarding decision;
- a unique token record with purpose `Access` (refresh tokens are never accepted
  for protected access);
- a unique active account, its epoch equal to the token epoch, and the token not
  revoked;
- a unique active membership for the token's actor/organization, with non-zero
  trusted references;
- permissions derived from the current membership role (the exact six-role
  matrix from `crates/sip-auth/src/rbac.rs`, with `*` only for Admin).

Duplicate account, membership or token records fail closed. `renew_access`
accepts only a valid `Refresh` token while the account and membership remain
active and the epoch matches; logout bumps the account epoch so both existing
access and refresh tokens stop working immediately. `revoke_token` adds
per-token revocation, and membership/account/role mutations take effect on the
next request.

The host constructs `Request`. `peer` must come from the accepted connection and
`forwarded_proto` only from a configured trusted proxy; caller headers or bodies
never populate those fields. `Directory.bootstrap` is closed when no bootstrap
secret is configured, requires an allowed origin and matching secret, and is
single-use while the directory is empty. Denial detail uses stable internal
codes; `public_code` returns the same `unavailable` value for every refusal and
callers never receive tokens, emails, origins or other raw inputs in errors.

## Every access path revalidates

`identity` exposes four host path functions, all resolving the token against
current host state and choosing the matching tenant `kernel.Policy` from the
verified session organization on each request:

| Path | Entry point | Result |
| --- | --- | --- |
| Dispatch | `identity.dispatch_request` → `kernel.invoke` | Public reply; denied calls return `Unavailable` with no data |
| Direct call | `identity.direct_request` → `kernel.invoke_direct` | Same recomputed checks without discovery |
| Cached result | `identity.cached_request` → `kernel.invoke_cached` | Kernel cache only consulted after fresh authorization; keyed by tenant, actor, epoch and references |
| Background job | `identity.run_job` | Original request context revalidated when the job executes, not when queued |

The kernel still enforces its own defense-in-depth checks on a supplied
`kernel.Session`: `active`, `membership_active`, `revoked`, `purpose = "access"`,
`epoch == current_epoch`, non-empty actor/organization and policy-organization
match. A blocked call never reaches the plugin handler (proven with a trap
handler and a sentinel handler), and denials add no cache entries and never
return another tenant's data or counts. Cached entries are scoped by trusted
organization, actor, epoch, references, capability and key, and the existing
policy/dependency readiness check runs before every cache lookup.

## CLI and demo

From `blood/` after building `out/sip`:

```sh
./out/sip identity-demo
./out/sip access north-admin-access sip_assets_get A1
./out/sip access south-admin-access sip_assets_get A1
./out/sip access north-admin-refresh sip_assets_get A1
```

`access` takes only a synthetic token, capability and record key; no caller
organization or actor argument exists. Successful responses and diagnostic
events use trusted references from the resolved session (for example south is
`tenant_ref = 2`, viewer is `actor_ref = 3`). Refusals exit 1 with empty stdout,
one public `unavailable` event and no detailed policy reason; an unauthenticated
refusal has no trusted session references and uses a fixed placeholder reference
only for event schema validity.

`identity-demo` runs the same host path functions in one process and reports
active dispatch/direct/cached/job results, viewer read, south-tenant selection,
wrong-purpose, stale epoch, inactive account, inactive membership, foreign claim,
revocation, untrusted origin, logout across all four paths and bootstrap-closed
behavior.

The pre-existing `list`/`get` fixture commands remain for compatibility with the
original synthetic demo contracts; they are explicitly a non-production fixture
selector. The authenticated `access` path and `identity-demo` are the boundary
proof.

## Test evidence and limitations

`./verify.sh` runs the workspace checks, 66 native tests (including the identity
suite) and 20 Python contract checks. Identity coverage includes active/stale/
inactive/wrong-purpose/foreign/wrong-role/logout/epoch-bump/revocation,
dispatch/direct/cached/job paths, trap zero-handler proof, tenant-scoped cache,
redaction/public indistinguishability, origin/HTTPS/trusted-proxy/bootstrap
assumptions and deny-by-default duplicate-record/missing-policy cases.

Limitations: local in-memory synthetic records only; no cryptographic signature
verification, password hashing, OIDC/Entra integration, refresh rotation/replay
detection, HTTP server/CORS middleware, PostgreSQL adapter, transaction-local
RLS or staging deployment proof. Those remain under [ROADMAP section 3](ROADMAP.md#3-establish-identity-and-storage-boundaries)
and later work; this slice makes no production readiness claim.
