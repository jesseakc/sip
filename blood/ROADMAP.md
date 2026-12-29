# SIPcore delivery plan

[Decision](SIPCORE.md) · [Plugin contract](PLUGIN-CONTRACT.md) · [Current results](DEVLOG.md) · [106-PR register](MIGRATION.md#pr-register) · [Contributor checklist](AGENTS.md)

**The local event contract, cross-process trace propagation/synthetic clock offset, plugin telemetry conformance, bounded collection, durable security audit, bounded support bundles, scoped diagnostics/trace explorer, optional diagnostics assistant, optional anomaly alerting and optional offline diagnostics viewer are implemented in [Blood](EVENTS.md)** ([tracing](TRACING.md), [SDK](SDK.md), [collector](COLLECTOR.md), [audit](AUDIT.md), [bundles](BUNDLES.md), [diagnostics](DIAGNOSTICS.md), [assistant](ASSISTANT.md), [alerts](ALERTS.md), [viewer](VIEWER.md)). The P0 OBS-001 through OBS-010 slice is complete. The local proof includes allowed and rejected lookups with traceable outcomes, strictly validated event fields, parent/child trace links, runtime telemetry enforcement, bounded tenant-aware collection with consent, fail-closed protected mutation audit, bounded tenant-scoped support bundles with TTL/tamper detection, tenant-scoped paginated timeline/trace diagnostics with non-disclosure, deterministic grounded assistant citations, disabled-by-default bounded anomaly alerting with grouping/dedup and replaceable SIEM/notification adapters, manifest-verified expired/tampered/cross-tenant offline bundle rejection with escaped bounded viewer output, and no sensitive inputs in diagnostic events, buffers, alerts, bundles, assistant outputs or audit records.

The first identity boundary slice is also implemented in [Blood](IDENTITY.md): a replaceable local identity/session adapter proves active accounts and memberships, RBAC roles and permissions, session epochs, access/refresh token purpose, logout/revocation, restricted origin/trusted proxy/bootstrap assumptions and trusted tenant/actor references on dispatch, direct, cached and background-job paths. The Rust reference and its SQL migrations remain authoritative; production OIDC/Entra, PostgreSQL RLS and staging checks remain planned below.

## Starting point

[The public prototype](https://github.com/jesseakc/sip/commit/769a5b17a0b8e89949499b11ce8ae303051a7786) contains the read-only CLI, two linked plugins and a small SDK. Its 18 native tests and seven Python checks were the original baseline. Run `./blood/verify.sh` from the repository root. The [SQL migration workflow](../.github/workflows/migration-integrity.yml) is a separate check.

Everything below is planned work. [Issue #82](https://github.com/jesseakc/sip/issues/82) controls PR Worker dispatch. The numbered milestones group related requirements and acceptance tests. They do not change leases, priorities or merge permissions. Use the [register](MIGRATION.md#pr-register) to recover each proposal's intent. Bring forward tests and behavior from Rust, including metadata and response shapes. Implement the new host in Blood.

## 1. Establish observability

### First implementation PR

Start with [the event type](kernel/telemetry.blood), [dispatch](kernel/lib.blood), [CLI](app/main.blood) and [existing contract tests](tests/contracts.py). Keep the change local to the event contract and its callers.

- [x] Specify the version, UTC observation time, monotonic duration, trace context, opaque tenant and actor references, operation and stable outcome. Define the behavior when trace creation fails. Validate serialized events against an explicit list of allowed fields.
- [x] Cover success, missing record, denied request, stale session and disabled dependency. Preserve the public denial behavior. For a blocked call, assert no handler execution and no returned data.
- [x] Inject distinct synthetic markers in the key, caller input, credentials and response. Check decoded event fields and captured diagnostics for disclosure. Preserve the result on stdout and diagnostics on stderr.
- [x] Save sanitized expected events, negative tests, the tested commit and exact commands. Record what remains for propagation and SDK conformance.

### Complete the P0 sequence

| Queue item | Deliverable | Acceptance evidence |
| --- | --- | --- |
| [#74](https://github.com/jesseakc/sip/pull/74) | Local event contract above | Deterministic positive and negative fixtures with stable serialization and redaction |
| [#72](https://github.com/jesseakc/sip/pull/72) | Clocks and propagation | A synthetic parent process calls the CLI. A trace links parent and host across process boundaries for both permit and deny. A denial never reaches the handler. Check malformed context and clock skew. |
| [#73](https://github.com/jesseakc/sip/pull/73) | SDK conformance | The same harness validates both shipped plugins and an independent test binding. An incompatible binding is rejected. |
| [#75](https://github.com/jesseakc/sip/pull/75) | Bounded collection | Disconnect the exporter, fill the buffer, observe the retention policy and recover without blocking ordinary reads. |
| [#76](https://github.com/jesseakc/sip/pull/76) | Security audit | Test access restrictions and an unavailable audit sink. A simulated protected mutation must not commit without its required audit. |
| [#77](https://github.com/jesseakc/sip/pull/77) | Support bundles ([implemented](BUNDLES.md)) | Optional artifact providers, filtered events/artifacts, deterministic manifest hashes, bounded exports, TTL expiry, tamper detection, role/permission/tenant gating, audit and absence of other tenants' events/counts. |
| [#78](https://github.com/jesseakc/sip/pull/78) | Scoped diagnostics ([implemented](DIAGNOSTICS.md)) | Authorized paginated timeline and trace queries, bounded cursor tokens, tenant-scoped non-disclosure and audit separation. |
| [#79](https://github.com/jesseakc/sip/pull/79) | Optional diagnostics assistant ([implemented](ASSISTANT.md)) | Disabled by default, cited evidence, tenant-scoped reads, bounded synthetic provider/adapter and no remediation writes. |
| [#80](https://github.com/jesseakc/sip/pull/80) | Alerts ([implemented](ALERTS.md)) | Disabled by default, bounded rules, grouping/dedup, replaceable SIEM/notification adapters and proposal-only remediation. |
| [#81](https://github.com/jesseakc/sip/pull/81) | Offline viewer ([implemented](VIEWER.md)) | Disabled/offline viewer with manifest integrity, expiry, tenant/section access checks, escaping and bounds over synthetic support-bundle fixtures. |

After the event contract stabilizes, #72 and #73 can proceed independently. Keep collectors, models, external alert services and viewers optional. Use synthetic adapters in early tests and rerun against the integrated host before release.

## 2. Prove the host can stand alone

- [x] **Build verification, [#57](https://github.com/jesseakc/sip/pull/57).** Pin the Blood release and lockfile. Run the verification script on a clean Linux runner with no service credentials. Keep database migration and secret checks separate. Confirm a broken manifest and a failed permission test fail the build. See [build verification](VERIFICATION.md).
- [x] **SDK and lifecycle, [#27](https://github.com/jesseakc/sip/pull/27).** Build a minimal entry point that links no domain package. Move the demo-only transition command and concrete registrations out of that build. Inspect the dependency graph. Launch offline, obtain health and an empty catalog, and verify a business call is unavailable. Implemented by the [host runtime](LIFECYCLE.md) and empty/asset-only compositions.
- [x] **Enforcement, [#64](https://github.com/jesseakc/sip/pull/64) and [#100](https://github.com/jesseakc/sip/pull/100).** Add durable per-installation and per-tenant selections, readiness probes and lifecycle transitions. Exercise a restart, incompatible versions, cycles, failed upgrades, grant changes and plugin removal. Keep [the infrastructure scaffold](https://github.com/jesseakc/sip/pull/58) hidden until it has a usable implementation. Implemented locally for trusted linked handlers by [kernel lifecycle rules](kernel/lifecycle.blood), [state adapter](state_store/lib.blood), [lifecycle tests](app/lifecycle_tests.blood) and [contract tests](tests/contracts.py).
- [x] **Provider configuration.** [#104](https://github.com/jesseakc/sip/pull/104) supersedes closed #28. Ported the [configuration behavior](../docs/deployment/providers.md) into the [providers package](PROVIDERS.md): local, remote and disabled modes, strict override precedence, typed secret references through a replaceable provider, readiness probes with no fallback, required failure and optional degradation, and redacted reports. Synthetic tests and `./out/sip providers-demo` / `providers-config PATH` exercise the behavior.

Run three configurations with the same host code. An empty build links no domain handlers. An asset-only build resolves `A1` and rejects `W1`. The existing service demo resolves both. Adding a third plugin changes the plugin package and composition code without changing the kernel.

## 3. Establish identity and storage boundaries

Start with [#30](https://github.com/jesseakc/sip/pull/30) and [#31](https://github.com/jesseakc/sip/pull/31). Use one dedicated synthetic installation, a local identity provider and a replaceable PostgreSQL adapter. Reserve OIDC and Entra integration for [#32](https://github.com/jesseakc/sip/pull/32). Keep production credentials and customer data outside the prototype.

- [x] Verify active membership, roles, session epoch, token purpose and logout. Repeat the checks for dispatch, direct access, cached results and background jobs. (Blood synthetic [identity adapter](IDENTITY.md); production HTTP/database checks remain below.)
- [ ] Preserve [SQLx history](../migrations/README.md). Leave 004 absent, retain 013 for status repair and 014 for session epochs, and run [#107](https://github.com/jesseakc/sip/pull/107) cleanup fixtures. Exercise fresh install and upgrade. Keep exactly one migration owner per schema.
- [ ] With a pool of one connection, alternate two synthetic tenants across successful reads, errors, cancellation and rollback. Require transaction-local organization context, explicit tenant filters and row-level security under a non-bypass role. Deny missing context and verify no stale rows in caches or exports.
- [ ] Confirm restricted origins, trusted proxy configuration, bootstrap behavior, redacted errors and required-service startup failure on the staging profile.

**Production dependency.** The [pinned PostgreSQL client](https://github.com/anomalyco/blood/blob/v0.0.23/pkg/pg/README.md) warns that its SCRAM authentication uses Blood cryptography even without TLS. Keep the database client replaceable. A TLS proxy alone cannot address that dependency. Before production, review the full authentication and transport path and demonstrate a supported implementation, including a separate provider process if needed.

## 4. Compare reads and rehearse recovery

- [ ] Keep the existing web application available. Add a read-only transport adapter using the same dispatcher as the CLI. Compare discovery, navigation, asset, location and order details against the reference. Check field names, envelopes, errors, pagination, absent records, role changes and direct denial after disable.
- [ ] Reproduce the data shape with **generated** records for 7 locations, 585 assets, 766 parts and 10,785 work orders. Compare correctness first, then cold and warm timings, peak memory, binary size and disk use for one checkout and multiple worktrees. Report both toolchains and cache settings.
- [ ] Follow [#29](https://github.com/jesseakc/sip/pull/29), [#40](https://github.com/jesseakc/sip/pull/40) and [#41](https://github.com/jesseakc/sip/pull/41) in order. Produce a reproducible deployment, back up data and plugin selections, restore to a clean target and repeat tenant denial and restart tests. Keep staging isolated from production. The prototype Blood audit/collector/selection backup, clean-room restore and tenant-denial rehearsal is recorded in [build verification](VERIFICATION.md); production deployment, database/object-storage backup and staging isolation remain open.

A successful comparison requires zero unauthorized disclosures and an explained disposition for every contract difference. Revert read routing on an unexplained mismatch, stale grant or restore failure. Avoid asserting resource savings until the workload is comparable.

## 5. Introduce writes one operation at a time

Begin with one authorized work-order transition on disposable data. Test the ten canonical states, all 100 ordered pairs, privileged review and cancellation, optimistic conflicts and duplicate delivery after a timeout. Commit the state change, audit obligation and outbox entry together. Retry the same request and verify exactly one change.

Keep one authoritative writer per operation. Switch a single tenant only after a restore rehearsal proves the previous version can read the new state. On failure, stop new writes, reconcile in-flight operations and queued events, verify compatibility, then restore the previous writer. Never enable both writers to recover from uncertainty.

## 6. Open the extension ecosystem

| Workstream | Start when | Proof of completion |
| --- | --- | --- |
| Additional Blood plugins | Lifecycle and tenant contracts pass | Install and remove a domain without changing kernel code or losing retained records. Start with service essentials. Reuse [#108](https://github.com/jesseakc/sip/pull/108) for optional inventory, logistics and expenses. |
| Remote and WebAssembly adapters | External operation schemas and negative fixtures are published | A non-Blood service and a restricted guest pass the [same conformance scenarios](PLUGIN-CONTRACT.md#conformance-scenarios). Record supported runtimes and limits. |
| MCP and agent clients | Discovery and scoped reads pass | Use [#5](https://github.com/jesseakc/sip/pull/5) and [#97 through #101](MIGRATION.md#agent-evaluation). Try OpenCode locally first. Test revocation, disabled tools and source accuracy. |
| UI and knowledge plugins | Read contracts and provider isolation pass | Exercise a Blood UI alongside the web shell. Verify lexical retrieval without a model and selected AI capabilities only after explicit configuration. |

These workstreams can progress independently once their prerequisites are met and the relevant work is scheduled. Keep the [progress tracker](../docs/PROGRESS.md#blood-prototype) tied to verified results. Publish a [development log](DEVLOG.md) entry for each demonstrated milestone, including limitations, regressions and any minimal upstream reproducer.
