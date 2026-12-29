# SIPcore plugin contract plan

[Architecture decision](SIPCORE.md) · [Current plugin walkthrough](README.md#add-a-trusted-read-plugin) · [Implementation milestones](ROADMAP.md)

**Design target.** The prototype implements a narrow local read contract plus local durable installation/tenant selections, readiness probes and lifecycle transitions for trusted linked handlers. Sections marked planned describe work still to build and test. No external protocol, stable ABI or independently installable package is advertised yet.

## Two independent choices

The manifest field `plugin_type` describes a plugin's role. UI, functional and hybrid plugins describe what they contribute. The execution model describes where code runs. Keep those choices independent. A hybrid plugin could supply a web surface and a remote backend.

| Execution model | Status | Contract and limits | Proof required |
| --- | --- | --- | --- |
| Native Blood | Two linked handlers today | Review and link trusted packages at build time. Keep package grants minimal. Linked code shares the host process. | A new handler works with changes confined to its package, app wiring and tests. |
| Isolated WebAssembly | Planned | Version the host imports and exported calls. Default to no filesystem, environment, database, network or process access. Broker individual capabilities and bound memory, execution and output. | Denied imports, traps, over-budget calls and invalid output leave the host and an unrelated plugin usable. |
| Remote service in any language | Planned | Use a versioned request and response schema, authenticated transport, explicit destinations, scoped identity, deadlines and bounded payloads. | A non-Blood reference service passes the same tests through connection failures, retries, revocation and incompatible versions. |

Start with one read operation in each model. Defer the choice of WebAssembly engine and remote transport until a small implementation demonstrates the required controls. Prohibit loading arbitrary native code or running commands supplied in a manifest.

## Current read contract

The [manifest reader](manifest/parse.blood) projects [eight fields](../docs/plugins/manifest-reference.md#blood-manifest-subset). A [binding](sdk/contract.blood) pairs the expected descriptor with a lookup taking an organization and a record key. The demo uses exact descriptor equality, including list order, `sip_version = "0.1.0"`, one operation per binding and exact permission names.

| Plugin | Capability | Direct grant | Required plugin |
| --- | --- | --- | --- |
| [sip-assets](plugins/assets/plugin.toml) | `sip_assets_get` | `asset:read` | None |
| [sip-locations](plugins/locations/plugin.toml) | `sip_locations_get` | `asset:read` | None |
| [sip-parts](plugins/parts/plugin.toml) | `sip_parts_get` | `part:read` | None |
| [sip-work-orders](plugins/orders/plugin.toml) | `sip_work_orders_get` | `work_order:read` | `sip-assets` and its grant |

A manifest is a request for capabilities. The installation and tenant must select the plugin, and the actor must have the grants. A changed descriptor with fewer permissions fails matching. A missing handler cannot become available by adding metadata.

The local reference now persists per-installation records (ID, version, enabled flag, approved permissions, capabilities, dependencies and provider requirements), per-tenant selections and grants, and explicit removal decisions in the replaceable [state adapter](state_store/lib.blood). The [kernel lifecycle rules](kernel/lifecycle.blood) validate versions, dependency order, cycles, permission expansion and rollback; [host](host/lib.blood) recomputes readiness from current bindings, manifests, plugin health and provider probes on every discovery, dispatch and health check. See [LIFECYCLE.md](LIFECYCLE.md) for the durable schema, transitions, CLI and limitations.

## Lifecycle contract

The local reference implements the local single-writer pieces of this table for trusted statically linked handlers; external runtime packaging, SQL persistence and reviewed migration execution remain planned. Store installation state separately from per-organization activation and per-request authorization. Persist desired selections and versions. Recompute actual readiness from current bindings, provider state and dependency health after restart.

| Step | Host behavior | Failure behavior |
| --- | --- | --- |
| Discover | Read metadata without running code. Check ID, version, operation names and requested permissions. | Quarantine conflicting IDs, routes or capabilities. Exclude ambiguous entries from discovery. |
| Install | Check approved origin and integrity, inspect dependencies and prepare a migration plan. | Refuse an incompatible contract, cycle, missing requirement or unapproved permission expansion. |
| Initialize | Bind scoped services, run reviewed versioned migrations, start dependencies first and probe health. | Keep incomplete operations hidden. Record a reason for the operator. Preserve the last compatible configuration. |
| Enable | Require installation and tenant selection, accepted versions, registered handlers and healthy prerequisites. | Leave unrelated operations available. Refuse readiness for required failed services. |
| Serve | Evaluate membership, grant, object scope, provider state and dependency access on every call. | Withhold the operation on a stale or incomplete decision. Never trust a cached menu or tool list. |
| Disable | Block new calls, invalidate cached grants and subscriptions, stop new jobs and drain or cancel outstanding work. Shut down dependents first. | Recheck authorization before committing queued mutations. Record the disposition of outstanding operations. |
| Upgrade or remove | Check compatibility, back up state and rehearse rollback. Separate disabling, uninstalling and removing stored records. | Preserve data on disable or failure. Require an explicit data removal decision. |

Version plugin releases, host contracts and operation schemas independently. For a future major version, require an explicitly supported version or an adapter. Test additive changes against the previous consumer. A new permission, required field or changed meaning requires review even if the package version looks compatible.

## Planned request contract

Publish language-neutral schemas with versioned synthetic examples and expected outcomes before supporting an external runtime. The native SDK and external adapters will use the same operation semantics. Do not serialize Blood memory layouts across a process boundary.

| Source | Fields and responsibilities |
| --- | --- |
| Caller | Operation, supported schema version and validated arguments. For writes, supply the expected record version and an idempotency key. |
| Host | Resolve tenant and actor from authenticated membership. Attach the permitted operation, resource scope, expiry, request ID, trace context and deadline. Keep raw credentials and unneeded grants out of plugin inputs. |
| Handler | Validate domain invariants and return the versioned projection or a typed failure. Return bounded continuation information for lists. |
| Adapter | Map outcomes to the client protocol, preserve documented response shapes and exclude internal diagnostics. |
| Audit and telemetry | Distinguish policy decisions from business outcomes. Log stable codes and opaque references. Omit credentials, raw lookup keys, documents and request bodies. |

For example, the current CLI lookup `get north sip_work_orders_get W1` uses `north` to select a fixture. A future authenticated client requests `W1` and supplies no authority to select an organization. The host checks the actor's current organization, both direct and dependent grants, and the binding before dispatch. The authorized handler may return `IN_PROGRESS` for one fixture and `ON_HOLD` for the other. A revoked actor reaches neither handler.

Keep these outcomes distinguishable internally. Public responses must avoid revealing inaccessible capabilities, tenant membership or the existence of a record in another organization.

| Outcome | Today | Planned client behavior |
| --- | --- | --- |
| Success | `Found` | Return the documented projection. Retain flat asset details and the work-order `data` envelope for current clients. |
| Absent in scope | `Missing` | Return an ordinary absent result without checking another tenant. |
| Hidden or denied | `Unavailable` | Omit from discovery and reject direct calls. Keep the detailed policy reason in restricted diagnostics. |
| Validation, version conflict, timeout or dependency failure | No general transport mapping | Return stable typed errors. Retry only safe operations within the original deadline and authorization scope. |

## Provider and data rules

- **Identity.** A local or OIDC provider verifies identity. The host enforces current membership, tenant, roles and revocation. A human, agent and background job pass through the same policy. Bind delegated approval to the operation, resource, proposed version, actor and expiry.
- **Configuration.** Follow the [existing provider behavior](../docs/deployment/providers.md) for local, remote and disabled modes, overrides, required services and redaction. Configuration must never silently redirect work or data to another provider. A configured client must still pass a readiness probe.
- **Persistence.** Scope database transactions to the selected organization. Use explicit tenant filters and row-level security. Do not persist tenant state on a pooled connection between requests. Scope object keys, caches, search results, queues, exports and diagnostic access the same way.
- **Writes.** Only one implementation owns each mutation during migration. Check authorization, approval, record version and idempotency in the write path. Commit the change, required audit record and outbox entry atomically. Reject a reused idempotency key with different input. Treat a timeout after dispatch as an unknown outcome until reconciled.
- **Events.** Use a versioned event containing an event ID, tenant, producer, type, resource reference, UTC occurrence time and correlation context. Expect redelivery. Deduplicate per tenant and subscriber, preserve ordering where the domain requires it and recheck grants before delivery or replay.
- **Failures.** Bound retries and queue depth. Quarantine exhausted deliveries for scoped operator review. Loss of an optional exporter should not block ordinary reads. A mutation requiring durable audit must fail if the audit obligation cannot be met.

## Conformance scenarios

Use the following tests for every execution adapter. The [existing native host tests](app/host_tests.blood), [lifecycle tests](app/lifecycle_tests.blood), [state adapter tests](state_store/state_tests.blood) and [CLI tests](tests/contracts.py) provide the starting cases for trusted linked handlers. The cross-runtime suite remains planned.

| Scenario | Expected result |
| --- | --- |
| All grants and service plugins present | List the selected operations. Resolve the same local ID independently in two synthetic organizations. |
| Revoke only `work_order:read` after listing | Assets, locations and parts remain callable. Direct order invocation fails with zero order-handler calls. |
| Disable assets or remove `asset:read` | Hide assets, locations and work orders and refuse direct calls while independent parts remain available. |
| Duplicate operation, cycle or incompatible version | No partial registration. An unrelated healthy capability remains available. |
| Restart after tenant opt-out | Restore the selection and exclude the opted-out plugin before serving requests. |
| A timed-out or failed read is followed by another tenant's read | No previous result, context, authorization or tenant-specific diagnostic survives. |
| Redeliver one approved mutation | Exactly one business change and one durable event. A changed payload under the same key fails. |
| Plugin fails during upgrade | Retain data, recover the last compatible version and verify the same authorization behavior. |
