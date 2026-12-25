# SIP in Blood
## Engineering review and migration plan

25 December 2026 · [jesseakc/sip](https://github.com/jesseakc/sip) · [Reference commit 42027b9](https://github.com/jesseakc/sip/tree/42027b93aaabb7b40dd0d62001ff21fd94a5818d)

**Start with the plugin host and keep the current SIP implementation as the behavioral reference.** The first useful milestone is a read-only asset and work-order workflow with authorization checked again at invocation. Prove it against the existing manifests and API shapes before replacing the web UI or taking writes.

The [first public commit](https://github.com/jesseakc/sip/commit/769a5b17a0b8e89949499b11ce8ae303051a7786) added an independent `blood/` workspace. [Run the prototype](README.md) or [follow its development](DEVLOG.md). The PR register records the review date above. The rollout sequence is a proposal and leaves the existing queue intact.

## What the PRs actually contain

| GitHub status | Count | Migration decision |
| --- | ---: | --- |
| Merged | 6 | Read the resulting code on main. Keep migration and compatibility tests. |
| Closed without merge | 5 | #28 is covered by #104. #43, #44 and #59 were consolidated in #108. #36 is outside SIP. |
| Open draft, Markdown only | 89 | Use as requirements and test ideas. No runtime implementation to port in these diffs. |
| Open draft, documentation plus JSON | 1 | #83 contains a distribution target list. |
| Open draft, plugin scaffold | 1 | #58 contains a manifest, profiles and a README. No executable plugin. |
| Open draft, implementation or build tooling | 4 | #2, #3, #4 and #57 need reconciliation with main before reuse. |
| **Total** | **106** | **95 drafts, no open non-drafts.** |

I reviewed PR status, descriptions, changed paths, diff content and available discussion across all 106 PRs. The metadata counts matched 231 file changes across PRs, counting repeated paths separately. The timeline reads returned 283 entries. Binary assets were counted, not visually evaluated. This is an architecture and migration review. I did not execute each historical branch, perform a line-by-line security audit, review unpushed worktrees or independently verify past CI claims. The numbered register links each PR and reviewed head. Numbers 82 and 106 are issues.

Of the 95 drafts, the last tagged worker reports in the retrieved discussions included 62 failed verifications, 14 content-screening blocks, five inconclusive reviews, one convergence failure and one missing-documentation result. Nine reported a slice already satisfied and three had no tagged verdict. Those reports concern prior runs, sometimes on other commits. A screening alert alone does not establish a leaked secret and a worker success does not prove merged functionality.

## Findings that change the build order

1. **Keep the migration numbers on main.** [Draft #3](https://github.com/jesseakc/sip/pull/3/files) uses 013 for session epochs. [Draft #4](https://github.com/jesseakc/sip/pull/4/files) uses 014 for status repair. [Main](https://github.com/jesseakc/sip/tree/42027b93aaabb7b40dd0d62001ff21fd94a5818d/migrations) uses 013 for status repair and 014 for session epochs. Do not replay or rename either draft migration. Leave 004 absent. Retain 008, 011, the 012 restoration and #107's independent regression fixture. Any replacement runner must respect prior SQLx migration checksums, order and recovery history.
2. **Enforce enablement in one host.** The [registry](https://github.com/jesseakc/sip/blob/42027b93aaabb7b40dd0d62001ff21fd94a5818d/crates/sip-plugins/src/registry.rs) has validation and allowlist helpers. The [startup path](https://github.com/jesseakc/sip/blob/42027b93aaabb7b40dd0d62001ff21fd94a5818d/crates/sip-api/src/main.rs#L334-L365) loads defaults and explicitly registers the core UI without applying those two helpers there. Missing dependencies are [warnings](https://github.com/jesseakc/sip/blob/42027b93aaabb7b40dd0d62001ff21fd94a5818d/crates/sip-plugins/src/validation.rs#L304-L309). UI bundles and migration handlers have separate route registration. Require one decision for listing, calling, serving assets, subscribing and scheduling. Use #58 as a negative test until a working handler and authorized screen exist.
3. **Preserve established behavior and test the gaps.** [Main auth](https://github.com/jesseakc/sip/blob/42027b93aaabb7b40dd0d62001ff21fd94a5818d/crates/sip-api/src/middleware/auth.rs) already checks activity and session epoch. #3 also calls for organization and role checks. Test membership changes and both generic and named work-order actions. [Asset detail](https://github.com/jesseakc/sip/blob/42027b93aaabb7b40dd0d62001ff21fd94a5818d/crates/sip-api/src/routes/assets.rs#L62-L91) returns a flat object. [Work-order detail](https://github.com/jesseakc/sip/blob/42027b93aaabb7b40dd0d62001ff21fd94a5818d/crates/sip-api/src/routes/work_orders.rs#L63-L99) wraps its object in data. Preserve those contracts until a versioned API changes them.
4. **Separate configuration from availability.** [#104](https://github.com/jesseakc/sip/pull/104) landed provider settings, validation and redacted diagnostics. [The provider guide](https://github.com/jesseakc/sip/blob/42027b93aaabb7b40dd0d62001ff21fd94a5818d/docs/deployment/providers.md) distinguishes those from real remote clients. Do not list a provider as operational without a passing probe. Remote failure must never trigger silent fallback to another data destination.
5. **Keep AI optional and shared.** Reconcile #49 with #26, #35, #48 and #104 by requiring a fully configured profile only when enabled. Consolidate #33, #51 and #62 into one evidence pipeline and #50 and #63 into one authorized retrieval service. Give #6 through #18 a single gateway via #5. Keep store listings and installers separate from runtime logic.
6. **Separate data from examples.** The [SMRT README](https://github.com/jesseakc/sip/blob/42027b93aaabb7b40dd0d62001ff21fd94a5818d/data/smrt-maintenance-logs/README.md) describes real maintenance narratives and unverified provenance. The raw and generated data were absent from the checkout. Use fully generated records matching the counts for load tests. Avoid copying that text to public issues, CI logs or fixtures.

## The plugin boundary

| Layer | Responsibility | Extension rule |
| --- | --- | --- |
| Host | Trusted session and tenant context, capability policy, dependency resolution, lifecycle, dispatch and audit obligations | No domain tables, UI pages, model clients, billing rules or inventory calculations. |
| SDK | Versioned descriptors, typed operations, failure codes, events, health and test harness | Plugins compile against contracts. Additive minor releases and explicit major-version adapters are the target. |
| Domain plugins | Assets, work orders, locations, parts, schedules, inspections, inventory, contracts, expenses and other workflows | Each plugin owns its rules, migrations, event schemas, UI contributions and tests. No direct access to another plugin's tables. |
| Providers | Identity, SQL, file storage, clocks, queues, model inference, search and exporters | Select implementations by deployment. Use the same conformance tests for local and hosted providers. |
| Adapters | HTTP, MCP, CLI, existing web shell, future Blood UI, external connectors | Every adapter calls the same authorized operation. Client configuration never grants a permission. |
| Composition root | Explicit list of trusted implementations and deployment policy | Only this package wires concrete plugins. Keep untrusted third-party executables outside the process. |

**Proposed install paths.** An empty host runs without any domain plugin. A service profile enables assets, locations and work orders, with parts, scheduling and inspections selectable. A warehouse can add inventory without expenses, AI or infrastructure. A dedicated organization gets its own instance, database, object namespace and keys. Even in that profile, keep tenant checks for every request, job and source reference.

**Proposed activation rule.** A plugin must be installed and explicitly allowed by both deployment and tenant. It needs a compatible contract, healthy handler, satisfied dependencies, current session and operation permission. A manifest requests permissions. Only the host can grant them. On disable, revoke discovery, handlers, jobs, tools, UI assets and cached grants together. Remove access first and retain data for authorized recovery or uninstall. Treat optional failure as local to its dependents. Fail startup on a missing required service.

**Compatibility strategy.** Keep the existing UI, functional and hybrid TOML formats. Inspect existing manifests without launching them. Preserve plugin discovery, navigation, resources, extension points and iframe hosting APIs in an adapter. Initially allow only reviewed, statically linked Blood packages. Introduce a separately versioned process or service protocol for independently distributed plugins after authorization, timeout, quota and failure tests. A native library loader would give code the privileges of the host.

## Evidence from the starter

The first public build contains six Blood packages and a pinned TOML dependency. Two functional plugins each export a lookup through the same SDK. The work-order plugin depends on the asset plugin by ID and never imports its implementation. The kernel imports neither. The third-handler test adds an implementation without changing the kernel. The host uses a fixed-point check so unresolved cycles and missing dependencies stay unavailable.

| Verified here on Linux x86-64 | Limit |
| --- | --- |
| Blood 0.0.23, Clang 19.1.7, type and ownership check, zero lint findings, native binary | No Windows, macOS, browser or full SIP performance result. |
| 18 native tests and 7 independent Python checks | No real authentication, database, HTTP listener, UI, worker queue or write path. |
| Eight shared fields read from all three current plugin manifests | No claim of full manifest validation, UI execution or hot loading. |
| Ten status encodings and 100 ordered transition pairs, 18 allowed, checked against the Rust source | A source-derived oracle, not a live Rust service comparison. No persistent state changes. |
| Same local IDs across two synthetic organizations, policy mismatch, stale epoch, permissions, conflicts, missing manifests, cycles, health failure and direct invocation after disable | In-memory fixture sessions and policies only. The CLI lets a tester select a tenant. It is unsuitable as an authenticated service. |
| Lookup events with UTC time, duration, a traceparent, opaque references and fixed result codes | No distributed propagation, collector, audit durability or full OBS conformance. |

### Disk and build measurements

The official [0.0.23 release](https://github.com/anomalyco/blood/releases/tag/v0.0.23) was checksum-verified against the release metadata. I ran the full verification script in an isolated home with an empty Blood cache, repeated it unchanged, changed the synthetic asset label five times and checked the new value after each native build. I restored the source and ran the full checks again.

| Measurement | Observed |
| --- | ---: |
| Installed Blood distribution, excluding Clang | 245.2 MiB |
| Native executable | 606,008 bytes |
| Empty-cache verification, including package fetch | 42.1 s |
| Repeat verification with warm cache | 1.7 s |
| Total Blood cache after first verification | 240.1 MiB |
| Total Blood cache after five edited builds | 244.8 MiB |
| Total Blood cache after restoration and recheck | 245.5 MiB |

The cache grew by about 4.7 MiB over the five changed builds. This sample is too small for extrapolation. Test one checkout versus multiple simultaneous worktrees and compare identical Rust and Blood workloads before claiming savings. Monitor the user cache as well as the checkout. Keep orchestration on a persistent workspace when practical.

## Work sequence

The existing [queue in issue #82](https://github.com/jesseakc/sip/issues/82) puts observability before cloud staging. It remains unchanged. The following is a proposed Blood delivery sequence, not a replacement queue. Preserve active leases, review gates, independent Repogan review and human merge approval. Run new work on an isolated branch until parity is established.

| Order | Deliverable | Acceptance test |
| --- | --- | --- |
| 1 | Finish the #74 event contract with #72 propagation and #73 plugin conformance. Use #27, #64 and #100 as host constraints. | Trace one authorized and one rejected lookup across a process boundary. Reject stale sessions and denied tenant reads. Capture no keys or raw payloads. |
| 2 | Complete the #82 P0 sequence with #75, #76, #77, #78, #79, #80 and #81 in order. Reconcile duplicate OBS documents in six of those drafts. | Bounded offline collection, separate audit, scoped bundles and diagnostics work without a model, external collector or viewer. Optional integrations pass their own tests. |
| 3 | Add the #57 Blood CI job and complete #27 lifecycle and #64 durable enablement. Use #104 instead of #28. | A restart preserves policy. A disabled capability disappears immediately from every surface. Verify dependency versions, failed rollout and rollback. CI runs on a fresh checkout. |
| 4 | Prove #30, #31 and #32 with a PostgreSQL provider and one isolated installation. Use the existing SQL history. | Apply and restore a disposable database. With pool size one, alternate two organizations across success, failure and cancellation. Require transaction-local organization context, explicit scoping and RLS under a non-bypass role. Test active membership, logout, role change and cross-tenant denials. |
| 5 | Add a read-only HTTP adapter and connect the current shell. Verify discovery and asset, location and work-order detail before adding writes. | Compare status, field names, nesting, error bodies and pagination with current endpoints. Test ordinary, absent, denied and revoked reads. No secret material in metadata. |
| 6 | Keep #29, #40 and #41 as release gates. Use #88 and #89 to reconcile staging, then implement each domain write path behind its own switch. | Rehearse rollback with a dedicated database. One authoritative writer per operation. Require idempotency, concurrency checks and durable audit or outbox commits. Exercise 7 locations, 585 assets, 766 parts and 10,785 synthetic orders. |
| 7 | Expand optional domains and adapters using the register below. Try OpenCode first for local MCP after #5 and #97 through #101. | Install and remove each plugin independently, test upgrades, and publish support claims only after reproducible evidence. |

**Rollback.** Keep the existing application authoritative through read-only comparisons. Route a pilot back to it on any unexpected authorization result, contract mismatch, loss of evidence or restore failure. Do not enable a Blood writer until its data is readable by the fallback version and a rollback drill has passed. The [Blood project](https://github.com/anomalyco/blood/tree/v0.0.23) identifies its pre-alpha status and unaudited crypto and TLS. Keep real credentials, customer data and production ingress outside this prototype.

## PR register

Each number links to the GitHub discussion. Each short SHA links to the reviewed head. File counts are per PR. The owner column is a proposed package or responsibility. These decisions do not change GitHub state.

### Current behavior and fixes

| PR | Status | Head | Files | Owner | Recommended action |
| --- | --- | --- | ---: | --- | --- |
| [#1](https://github.com/jesseakc/sip/pull/1) | Merged | [5c1b1e5](https://github.com/jesseakc/sip/commit/5c1b1e5fb4bda05466941ae23fe7920f74dffa35) | 8 | SQL history | Preserve enum columns and the dependency-aware 011 cleanup. Run the independent fixtures from #107 against every replacement data provider. |
| [#2](https://github.com/jesseakc/sip/pull/2) | Draft | [f61b920](https://github.com/jesseakc/sip/commit/f61b9200255224d6d7131aea834de388cd650028) | 7 | Web shell | Keep the existing Next 16.4.3 shell during API parity. Reconcile the audit and build checks with #57. Skip a second package upgrade. |
| [#3](https://github.com/jesseakc/sip/pull/3) | Draft | [876680d](https://github.com/jesseakc/sip/commit/876680d92ffb9320b48096ece24520d40468adad) | 8 | Identity and workflow | Port access versus refresh purpose, active account, tenant membership, role and epoch checks. Exercise generic as well as named review and cancellation paths. Use main migration 014. |
| [#4](https://github.com/jesseakc/sip/pull/4) | Draft | [1a99d64](https://github.com/jesseakc/sip/commit/1a99d643c36e0504db2df2a86b94e0c1c83d2f0e) | 8 | Work orders | Lock down all ten status literals, history, sync and detail envelopes. Use main migration 013. The starter checks all 100 transition pairs. |

### Agent clients and the common gateway

| PR | Status | Head | Files | Owner | Recommended action |
| --- | --- | --- | ---: | --- | --- |
| [#5](https://github.com/jesseakc/sip/pull/5) | Draft | [1a7b653](https://github.com/jesseakc/sip/commit/1a7b6530620007becaee3592490a5eb06e735bfb) | 2 | MCP gateway | One read-only adapter over authorized capabilities. Start with asset and order reads, bounded pagination and evidence links. Require two-tenant and revocation tests. |
| [#6](https://github.com/jesseakc/sip/pull/6) | Draft | [62910a6](https://github.com/jesseakc/sip/commit/62910a6e5db96cb546a8d800d654cf6f59487bcd) | 1 | Dots adapter | Reuse #5 for hosted briefings. Require grant revocation and linked evidence before adding subscriptions. |
| [#7](https://github.com/jesseakc/sip/pull/7) | Draft | [9be2513](https://github.com/jesseakc/sip/commit/9be2513c803c9719e301efa3249edb4f073d18ee) | 1 | Grok Bot adapter | Keep the handoff and proposed edits separate from catalog submission in #87. Never grant implicit writes. |
| [#8](https://github.com/jesseakc/sip/pull/8) | Draft | [1ea016e](https://github.com/jesseakc/sip/commit/1ea016ef22ca1184d45d32b23915038d0d4ddc79) | 1 | Claude Code adapter | Package the shared tools with local setup. Test installation, uninstall and revoked credentials independently. |
| [#9](https://github.com/jesseakc/sip/pull/9) | Draft | [dfdd47a](https://github.com/jesseakc/sip/commit/dfdd47a327a5c6521f5b7d3ef26fee16af7882d8) | 1 | Hermes adapter | Use a per-operator principal for CLI or messaging. Verify one user's conversation cannot reuse another user's grant. |
| [#10](https://github.com/jesseakc/sip/pull/10) | Draft | [4d6332b](https://github.com/jesseakc/sip/commit/4d6332b61674633bd950210f345293e1e64a05d1) | 1 | OpenClaw adapter | Bind operator identity at the channel boundary. Test reconnect and uninstall with synthetic handoffs. |
| [#11](https://github.com/jesseakc/sip/pull/11) | Draft | [089d643](https://github.com/jesseakc/sip/commit/089d6436f55706365c2009bb8f9ccc48e5665de2) | 1 | Codex and ChatGPT adapters | Reuse the same tools for local and remote clients. Verify connector auth and evidence separately in each client. |
| [#12](https://github.com/jesseakc/sip/pull/12) | Draft | [eb7ab3a](https://github.com/jesseakc/sip/commit/eb7ab3a38eec9939cf5099491ebd83455a76ed9a) | 1 | OpenCode adapter | Make this the first local client after #5. Version setup for V1 and V2 separately and preserve existing project settings. |
| [#13](https://github.com/jesseakc/sip/pull/13) | Draft | [f95a44e](https://github.com/jesseakc/sip/commit/f95a44eb99e5d7cba86963a850959e62e6f7164a) | 1 | Cursor adapter | Test local and hosted credentials independently. Consume shared tool schemas, then evaluate #83 distribution. |
| [#14](https://github.com/jesseakc/sip/pull/14) | Draft | [63ef3ca](https://github.com/jesseakc/sip/commit/63ef3ca703b3971044bfdc421058c3bfda6099eb) | 1 | Gemini CLI adapter | Verify CLI setup and read-only summaries before #84. Keep directory publishing separate. |
| [#15](https://github.com/jesseakc/sip/pull/15) | Draft | [7e307f4](https://github.com/jesseakc/sip/commit/7e307f4cc5309411539158807edab1fbdec6025d) | 1 | Copilot adapters | Separate CLI, editor and cloud identities. Validate each client independently of the M365 store in #85. |
| [#16](https://github.com/jesseakc/sip/pull/16) | Draft | [4436a1a](https://github.com/jesseakc/sip/commit/4436a1ae9cd759bec9d7ff6fdba343d3f5348a7e) | 1 | Windsurf and Devin adapters | Test both clients against the same tenant fixture. A successful handshake is insufficient evidence of authorized reads. |
| [#17](https://github.com/jesseakc/sip/pull/17) | Draft | [84aaf47](https://github.com/jesseakc/sip/commit/84aaf471f340644ec56aa10245b55f598c8ec37a) | 1 | Cline and Kilo adapters | Share service workflows. Check both configuration formats, revocation and uninstall. |
| [#18](https://github.com/jesseakc/sip/pull/18) | Draft | [4a92ba7](https://github.com/jesseakc/sip/commit/4a92ba7f2f301c9999f44cb500792e9db1b6a2df) | 1 | Goose, Amp, Kiro and Pi | Create small per-client setup packages after #5. Record which clients actually passed the read contract. |

### Inventory and engineering

| PR | Status | Head | Files | Owner | Recommended action |
| --- | --- | --- | ---: | --- | --- |
| [#19](https://github.com/jesseakc/sip/pull/19) | Draft | [896654e](https://github.com/jesseakc/sip/commit/896654e3af87b2736cdad4b09dfe90cf1d6adcd4) | 1 | Inventory | Combine with the inventory specification in #108. Distinguish product, lot and serialized unit. Test idempotent bulk intake before adding forecasting. |
| [#20](https://github.com/jesseakc/sip/pull/20) | Draft | [f084801](https://github.com/jesseakc/sip/commit/f084801334898c5fe802013ac16b5b24e4538cca) | 1 | Intake assistant | Compose #19 with document ingestion and optional vision. Require field evidence and explicit approval before committing stock. |
| [#21](https://github.com/jesseakc/sip/pull/21) | Draft | [78d0483](https://github.com/jesseakc/sip/commit/78d04834392b2a88b7a0ca0c2238babbdbd719c5) | 1 | Engineering BOM | Share component identity with #61. Test substitutions, effective revisions and as-maintained history through a swap. |
| [#22](https://github.com/jesseakc/sip/pull/22) | Draft | [3ec4981](https://github.com/jesseakc/sip/commit/3ec49811155c09661e552f5bc9e2d4f491d9c3aa) | 1 | Maintenance policies | Consume BOM and component events. Version policy and date or usage triggers. Simulate a change without rewriting prior maintenance. |
| [#23](https://github.com/jesseakc/sip/pull/23) | Draft | [2cee1d6](https://github.com/jesseakc/sip/commit/2cee1d65d46bc920ad45f5728022050560bb0b43) | 1 | Fleet forecasting | Derive due windows and demand from #19, #21 and #22. Verify forecast inputs and tenant filtering. |
| [#24](https://github.com/jesseakc/sip/pull/24) | Draft | [d15d46a](https://github.com/jesseakc/sip/commit/d15d46adc7c12d9f985699ce6908e8c066b7636b) | 1 | Inventory documentation | Track the five preceding deliverables independently. Publish setup and examples only after corresponding behavior passes. |

### Deployment, configuration and identity

| PR | Status | Head | Files | Owner | Recommended action |
| --- | --- | --- | ---: | --- | --- |
| [#25](https://github.com/jesseakc/sip/pull/25) | Merged | [f3ea116](https://github.com/jesseakc/sip/commit/f3ea11614667ec6e5f7240c15e0986a19b01bebc) | 9 | Documentation | Use existing architecture and API references as a starting point. Version the Blood compatibility matrix separately and correct stale claims with test evidence. |
| [#26](https://github.com/jesseakc/sip/pull/26) | Draft | [0c6f37e](https://github.com/jesseakc/sip/commit/0c6f37eafb176bdc3db570a1e64eb42dde463c93) | 1 | Installer | Keep a separately released client of the host lifecycle API. Preview dependency plans and rollback before any activation. Reuse #38 trust rules. |
| [#27](https://github.com/jesseakc/sip/pull/27) | Draft | [848684a](https://github.com/jesseakc/sip/commit/848684a96f83253d468e327ac8885a8361f7eccb) | 1 | Plugin SDK | Define typed capability contracts, release compatibility, health, startup and shutdown. Compare local and remote conformance. Pair with #64 enforcement. |
| [#28](https://github.com/jesseakc/sip/pull/28) | Closed | [7b44baa](https://github.com/jesseakc/sip/commit/7b44baabb785d6e432793f006ec1da03a8b7c441) | 1 | Provider selection | Superseded by #104. Port tested configuration behavior from main. Retire the duplicate work item in any new queue. |
| [#29](https://github.com/jesseakc/sip/pull/29) | Draft | [a1f4c36](https://github.com/jesseakc/sip/commit/a1f4c3615a4fb97ac3531531480f4413b26d7f74) | 1 | Distribution | Build the same pinned artifact for independent operators. Prove reproducibility and a clean first-admin bootstrap with no demo accounts. |
| [#30](https://github.com/jesseakc/sip/pull/30) | Draft | [a5491ad](https://github.com/jesseakc/sip/commit/a5491adc894fb538bec6007433b1f2fc6569059b) | 1 | Tenant policy | Separate operator, organization and brand. Require fresh server membership and database-scoped enforcement for every plugin request and worker. |
| [#31](https://github.com/jesseakc/sip/pull/31) | Draft | [5f745d3](https://github.com/jesseakc/sip/commit/5f745d35b412e0611fead649d2d1785fd78bd81d) | 1 | Deployment controls | Keep ingress, TLS, allowed origins, startup validation, headers and proxy trust in host or deployment policy. Require negative startup tests. |
| [#32](https://github.com/jesseakc/sip/pull/32) | Draft | [f100137](https://github.com/jesseakc/sip/commit/f1001375c8e41392debf2e7fc3fc404c6b2863c6) | 1 | Identity providers | Implement local and OIDC or Entra adapters behind one identity interface. Validate issuer, audience, key rotation and membership before producing a session. |
| [#33](https://github.com/jesseakc/sip/pull/33) | Draft | [5c0bff0](https://github.com/jesseakc/sip/commit/5c0bff06958735baee1322d12de37a81ebb1305f) | 1 | Object storage | Use a tenant-scoped storage contract for documents, evidence and exports. Test scoped downloads and denied cross-tenant object access. |
| [#34](https://github.com/jesseakc/sip/pull/34) | Draft | [ab0bac9](https://github.com/jesseakc/sip/commit/ab0bac9a354b6f8c251fc3d5c697e94406464fc5) | 1 | Jobs and outbox | Use a durable transactional outbox. Start with PostgreSQL, add optional broker and delivery adapters, then test retries and duplicate delivery. |
| [#35](https://github.com/jesseakc/sip/pull/35) | Draft | [d9d26cd](https://github.com/jesseakc/sip/commit/d9d26cd5b3af868d353f8b5b7d489019c1a0ae29) | 1 | AI providers | Share #48 profiles and #104 provider settings. Isolate keys, usage budgets and optional inference by tenant. |
| [#36](https://github.com/jesseakc/sip/pull/36) | Closed | [12db425](https://github.com/jesseakc/sip/commit/12db4256dc19fa0fb578ba738401492e11efb53b) | 1 | Outside SIP | Keep closed. Website and marketing distributions belong in separate repositories. Do not revive the original proposal. |
| [#37](https://github.com/jesseakc/sip/pull/37) | Draft | [9d790cc](https://github.com/jesseakc/sip/commit/9d790cc2adff5d6d5130f06562c082f8176ee926) | 1 | Operator subscriptions | Optional plans and metering at the operator boundary. Separate SaaS entitlements from customer work-order billing in #92. |
| [#38](https://github.com/jesseakc/sip/pull/38) | Draft | [5ae4361](https://github.com/jesseakc/sip/commit/5ae436130d655024443d919ce448daac5a37d601) | 1 | Catalog and trust | Validate package origin, signatures, compatibility and offline install. Use #26 for UX. A catalog entry cannot grant runtime permission. |
| [#39](https://github.com/jesseakc/sip/pull/39) | Draft | [7820a02](https://github.com/jesseakc/sip/commit/7820a02c334a96e93020f21ae4c01ee9183c2c2a) | 1 | Operations console | Consume the OBS contracts in #74 through #81. Allow opt-in hosted diagnostics and offline use without two telemetry stacks. |
| [#40](https://github.com/jesseakc/sip/pull/40) | Draft | [5add79c](https://github.com/jesseakc/sip/commit/5add79c3411ea1169ba504cab9e32e7e16841444) | 1 | Backup and restore | Cover database, objects, plugin versions, configuration and key references in a consistent snapshot. Restore into a fresh isolated environment. |
| [#41](https://github.com/jesseakc/sip/pull/41) | Draft | [53438e9](https://github.com/jesseakc/sip/commit/53438e9943c91fbcb13cc40945e0a7248ddc17ee) | 1 | Deployment verification | Exercise local, hosted and hybrid provider profiles with failures, upgrade, recovery and cross-tenant checks before widening the deployment matrix. |
| [#42](https://github.com/jesseakc/sip/pull/42) | Draft | [65c0260](https://github.com/jesseakc/sip/commit/65c0260cfd61596d36b8b6c125ef5f6452f54191) | 1 | Release policy | Retain AGPL notices and the source delivery path. Treat trademark and commercial terms as proposals for separate review. |

### Operational plugins and knowledge services

| PR | Status | Head | Files | Owner | Recommended action |
| --- | --- | --- | ---: | --- | --- |
| [#43](https://github.com/jesseakc/sip/pull/43) | Closed | [203fb6f](https://github.com/jesseakc/sip/commit/203fb6f056d1162dabe1a3209dc89a2dbeccf1ec) | 1 | Inventory | Closed and consolidated in #108. Reuse the immutable movement ledger specification alongside #19. |
| [#44](https://github.com/jesseakc/sip/pull/44) | Closed | [d2b5926](https://github.com/jesseakc/sip/commit/d2b59267af88875db6fbca56a8ff5179a89ab69c) | 1 | Logistics | Closed and consolidated in #108. Own dispatch, cargo and mobile custody in a separate plugin that consumes inventory events. |
| [#45](https://github.com/jesseakc/sip/pull/45) | Draft | [caaeffe](https://github.com/jesseakc/sip/commit/caaeffea7d8a4f50703a1fdd9fa461271d8a9c22) | 1 | Notification rules | Subscribe to #34 using versioned tenant events. Keep audiences, cooldowns, ordering and replay protection in this optional plugin. |
| [#46](https://github.com/jesseakc/sip/pull/46) | Draft | [dd4db57](https://github.com/jesseakc/sip/commit/dd4db57cf79ed5f64aa867620c6cb5117e19ae57) | 1 | Email and approvals | Use #45 decisions and version-bound approvals. Model retry, rejection and delivery acknowledgment separately. |
| [#47](https://github.com/jesseakc/sip/pull/47) | Draft | [3a2ee9e](https://github.com/jesseakc/sip/commit/3a2ee9eab7d33b6df35b162a51bca56646656986) | 1 | Communications assistant | Offer cited drafts after #46. Keep deterministic templates usable with AI disabled. A generated message cannot authorize delivery. |
| [#48](https://github.com/jesseakc/sip/pull/48) | Draft | [8142f39](https://github.com/jesseakc/sip/commit/8142f39f67982bd6252acc37023abac883a7dca0) | 1 | Model registry | Implement capability-specific generation, embedding, reranking and vision bindings under #35. Check profiles without exposing credentials. |
| [#49](https://github.com/jesseakc/sip/pull/49) | Draft | [76db2dc](https://github.com/jesseakc/sip/commit/76db2dce49ca8354c5cc318cd40cc4fdb5ef53c7) | 1 | Installer AI step | Let operators explicitly skip AI. Require a complete applicable configuration only if enabled. Do not preselect a model or fabricate local credentials. |
| [#50](https://github.com/jesseakc/sip/pull/50) | Draft | [9d3a791](https://github.com/jesseakc/sip/commit/9d3a791e48ec269367237d728be683a77c6764a0) | 1 | SIPmem runtime | Trace actual query routes and replace disconnected retrieval paths. Start with lexical results, source references and authorization tests. |
| [#51](https://github.com/jesseakc/sip/pull/51) | Draft | [901f596](https://github.com/jesseakc/sip/commit/901f5966bf594268f11dcdeb52780c15c2db5daf) | 1 | Document ingestion | Combine with #33 and #62. Build one upload, parsing, revision and retry pipeline. Retain source offsets and allow lexical indexing without AI. |
| [#52](https://github.com/jesseakc/sip/pull/52) | Draft | [b2d94a4](https://github.com/jesseakc/sip/commit/b2d94a43fe3ec9c1b8412a8579e6ea91adfa986a) | 1 | Knowledge management | Attach ACLs, lifecycle and diagnostic evidence to immutable source revisions. Test revoked access against older versions. |
| [#53](https://github.com/jesseakc/sip/pull/53) | Draft | [2da9bb5](https://github.com/jesseakc/sip/commit/2da9bb5026fe34a8a6650d76fa384d74ec74900d) | 1 | Manual applicability | Model serial, firmware and date ranges using #52 and #60. Verify that superseded manuals cannot silently win current results. |
| [#54](https://github.com/jesseakc/sip/pull/54) | Draft | [7c1e699](https://github.com/jesseakc/sip/commit/7c1e69965d592609e50f92b27cbc26557e964a42) | 1 | Query routing | Start with rules and SQL. Benchmark fallback models by task class only after the #50 retrieval baseline exists. |
| [#55](https://github.com/jesseakc/sip/pull/55) | Draft | [ca75409](https://github.com/jesseakc/sip/commit/ca754090bcace7a7832a885cc6c3c54734a253b4) | 1 | Knowledge connectors | Implement resumable per-source sync. Propagate deletion, revision and ACL changes through indexes and caches. |
| [#56](https://github.com/jesseakc/sip/pull/56) | Draft | [621eeba](https://github.com/jesseakc/sip/commit/621eeba42587bbaf2c9eb61c14f4cd36826cab77) | 1 | Structured retrieval | Preserve sections, warnings, tables and parent context. Compare recall and source precision with #50 before adoption. |

### Build controls and infrastructure

| PR | Status | Head | Files | Owner | Recommended action |
| --- | --- | --- | ---: | --- | --- |
| [#57](https://github.com/jesseakc/sip/pull/57) | Draft | [abd6932](https://github.com/jesseakc/sip/commit/abd69327258c54a072c3951309d7a9307952a87a) | 14 | Build and review | Add a separate pinned Blood verification job. Keep existing migration checks, secret scanning and branch review. Reconcile the overlapping frontend changes in #2. |
| [#58](https://github.com/jesseakc/sip/pull/58) | Draft | [13b5fcb](https://github.com/jesseakc/sip/commit/13b5fcb325088ea38396a3b2a76804e760b9a000) | 4 | Infrastructure shell | Manifest and two profile files only. Keep disabled until the authenticated page, API implementation and #64 checks exist. Distinguish this plugin from Rust persistence. |
| [#59](https://github.com/jesseakc/sip/pull/59) | Closed | [cb24231](https://github.com/jesseakc/sip/commit/cb24231cfea154ab74fa5ee9c9f2cf145dc517b6) | 1 | Expenses | Closed and consolidated in #108. Keep receipt review and exact currency allocation here. Expose only authorized cost events to #92. |
| [#60](https://github.com/jesseakc/sip/pull/60) | Draft | [bf7de7a](https://github.com/jesseakc/sip/commit/bf7de7a930794c433e0c7b60173268ec846e5636) | 1 | Asset relationships | Expose typed, bounded tenant-safe graph traversal through an asset extension. Preserve existing location and parent hierarchies. |
| [#61](https://github.com/jesseakc/sip/pull/61) | Draft | [980ee5e](https://github.com/jesseakc/sip/commit/980ee5ec949844e2d05bb2665d6e356316ea28f7) | 1 | Components | Keep a stable component ID across removals and replacements. Share the swap history with #21 and the temporal view in #69. |
| [#62](https://github.com/jesseakc/sip/pull/62) | Draft | [810a991](https://github.com/jesseakc/sip/commit/810a991fff84f534217e6d466fb25b312be0703a) | 1 | Evidence and revisions | Extend the pipeline in #51 with immutable file revisions, access controls and applicability. Avoid a second infrastructure-only store. |
| [#63](https://github.com/jesseakc/sip/pull/63) | Draft | [b701183](https://github.com/jesseakc/sip/commit/b701183bf8f390bb223df4a8260147d336993fb6) | 1 | Evidence indexing | Reuse #50 for authorized retrieval. Add durable indexing checkpoints, deletion handling and retry tests for infrastructure evidence. |
| [#64](https://github.com/jesseakc/sip/pull/64) | Draft | [1f2b398](https://github.com/jesseakc/sip/commit/1f2b39831a6d84d54b19466f5dac8352a833fdea) | 1 | Host enforcement | Apply one policy on discovery, assets, API, jobs and tools. Enforce dependencies, compatibility, grants and lifecycle on every invocation. Test #58 as a disabled consumer. |
| [#65](https://github.com/jesseakc/sip/pull/65) | Draft | [742d760](https://github.com/jesseakc/sip/commit/742d760851c53a22e9930a5d989c577c94961911) | 1 | Data center profiles | Use #58 and #60 to add rack and power views with profile-specific metadata outside the host. Verify actual routes before listing. |
| [#66](https://github.com/jesseakc/sip/pull/66) | Draft | [ab1ef33](https://github.com/jesseakc/sip/commit/ab1ef333c8b5c16e7537983ea378a12e850f8707) | 1 | Incident management | Build on existing work orders, impact topology and notification events. Avoid a parallel authority for work-order states. |
| [#67](https://github.com/jesseakc/sip/pull/67) | Draft | [d687b4c](https://github.com/jesseakc/sip/commit/d687b4c472633f33e0186e3bf53cff3231a25813) | 1 | Hardware connector | Keep read-only and explicitly enabled. Limit endpoints and credential references. Test with synthetic recorded inputs and no hardware commands. |
| [#68](https://github.com/jesseakc/sip/pull/68) | Draft | [ab8a599](https://github.com/jesseakc/sip/commit/ab8a599e5539faa3e0ac5e96ea234c04175fe2bd) | 1 | Source reconciliation | Bind external identifiers to canonical tenant-local assets. Require review for ambiguous matches and preserve provenance when merging. |
| [#69](https://github.com/jesseakc/sip/pull/69) | Draft | [86487c2](https://github.com/jesseakc/sip/commit/86487c2b18a39dc4826725358acb17e55ba26991) | 1 | Temporal views | Reconstruct historical occupancy and topology from #60, #61 and #68. Check a known snapshot before and after a component swap. |
| [#70](https://github.com/jesseakc/sip/pull/70) | Draft | [0856cd1](https://github.com/jesseakc/sip/commit/0856cd1418ef00eaa9525b1f73fcba839a4d1490) | 1 | Data quality | Separate desired and observed values. Preserve origin, time, units, confidence and conflicting evidence in the read model. |
| [#71](https://github.com/jesseakc/sip/pull/71) | Draft | [2774065](https://github.com/jesseakc/sip/commit/2774065e062082f0d45750c9983174e3787bc8ae) | 1 | Capacity planning | Calculate rack, power and utilization headroom from #69 and #70. Treat unknown measurements as unknown, with explicit coverage. |

### Observability

| PR | Status | Head | Files | Owner | Recommended action |
| --- | --- | --- | ---: | --- | --- |
| [#72](https://github.com/jesseakc/sip/pull/72) | Draft | [67a9557](https://github.com/jesseakc/sip/commit/67a9557727afa109a85822d618e596b6deb156c1) | 1 | OBS clocks | Follow #74. Emit UTC, measure duration monotonically and propagate trace context through API and jobs. Test skew and out-of-order delivery. |
| [#73](https://github.com/jesseakc/sip/pull/73) | Draft | [830ab13](https://github.com/jesseakc/sip/commit/830ab134ffa9cdbeb832667674d332a50870cfeb) | 1 | OBS plugin SDK | Use one versioned event and health interface for every plugin. Add conformance checks for traces, health, stable errors and audit separation. |
| [#74](https://github.com/jesseakc/sip/pull/74) | Draft | [c57c93e](https://github.com/jesseakc/sip/commit/c57c93ed2be2191186cd28f818001c8656f5d4f3) | 1 | OBS contract | Start the tracked queue here. Define allowlisted fields, tenant and actor references, error taxonomy and source redaction. Exercise a request through a plugin. |
| [#75](https://github.com/jesseakc/sip/pull/75) | Draft | [17d1444](https://github.com/jesseakc/sip/commit/17d14446c21162eb6ef20eed9e411dd32a824ce5) | 2 | OBS collector | Make local collection bounded and optional. Test offline queues, retention, redaction, backpressure and exporter failure. |
| [#76](https://github.com/jesseakc/sip/pull/76) | Draft | [14b7a80](https://github.com/jesseakc/sip/commit/14b7a804ec0048a1f97a6d0250c9df1a0c143f32) | 2 | Security audit | Use a separately authorized append-only record for sensitive actions. Specify atomic failure behavior, preservation and independently verifiable export. |
| [#77](https://github.com/jesseakc/sip/pull/77) | Draft | [5e3fb9b](https://github.com/jesseakc/sip/commit/5e3fb9bc73912d80688be36c4f4d5c9e8f386e61) | 2 | Support bundles | Gate exports by tenant, role, size and TTL. Filter payloads before bundling and test manifest integrity and expiry. |
| [#78](https://github.com/jesseakc/sip/pull/78) | Draft | [15b2843](https://github.com/jesseakc/sip/commit/15b2843168d8c7da0edcda37b764f9ccdea2543e) | 1 | Diagnostics API | Offer paginated timeline and trace queries with per-tenant access checks. Verify that another organization cannot infer record counts. |
| [#79](https://github.com/jesseakc/sip/pull/79) | Draft | [66b312d](https://github.com/jesseakc/sip/commit/66b312ddf39a68165644007fc53eb3cc5754aa35) | 2 | Diagnostics assistant | Read evidence from #78 with citations. Require an explicit provider. Test misleading log text and disallow remediation writes. |
| [#80](https://github.com/jesseakc/sip/pull/80) | Draft | [ed182fc](https://github.com/jesseakc/sip/commit/ed182fcba983ca1609fb00f39ca0493b0b5a25a1) | 2 | Alerting | Group repeated alerts, support optional SIEM adapters and connect to #45. Require approval for any remediation. |
| [#81](https://github.com/jesseakc/sip/pull/81) | Draft | [4bd88d0](https://github.com/jesseakc/sip/commit/4bd88d0ad198fbf5f4111e9462e5b983738226ec) | 2 | Offline viewer | Consume #77 artifacts and #78 results in a standalone UI. Enforce expiration and access boundaries without a hosted account. |

### Distribution and hosting

| PR | Status | Head | Files | Owner | Recommended action |
| --- | --- | --- | ---: | --- | --- |
| [#83](https://github.com/jesseakc/sip/pull/83) | Draft | [335ca2a](https://github.com/jesseakc/sip/commit/335ca2a17eb0827a497dc745cdf6c34ac47df019) | 3 | Distribution registry | Treat targets.json as planning data. Publish only after #5 and #101 produce reproducible per-client evidence. Keep outbound channels separate from #38. |
| [#84](https://github.com/jesseakc/sip/pull/84) | Draft | [e6b9824](https://github.com/jesseakc/sip/commit/e6b9824655bc5afc2ac922e986519c103f892ff3) | 1 | Google distribution | Validate the hosted Connected Apps path separately from Gemini CLI in #14. Require consent, privacy information and revocation tests. |
| [#85](https://github.com/jesseakc/sip/pull/85) | Draft | [8d9be40](https://github.com/jesseakc/sip/commit/8d9be401602e84fe61d38b21050cb26792af087e) | 1 | Microsoft distribution | Validate M365 manifests and tenant consent independently of #15. Require installation evidence and an approved submission. |
| [#86](https://github.com/jesseakc/sip/pull/86) | Draft | [0776acc](https://github.com/jesseakc/sip/commit/0776acc3ebcd417270188d2d54f3bb7bddcd1919) | 1 | AWS and Salesforce distribution | Use separate publishing adapters and evidence per channel. Check actual publisher eligibility and approval before listing. |
| [#87](https://github.com/jesseakc/sip/pull/87) | Draft | [ac473a3](https://github.com/jesseakc/sip/commit/ac473a386dfca93d42e43f0a1ce79eb7f4a5209f) | 1 | Meta and Grok distribution | Recheck eligibility and available channels before packaging. #7 remains an independent runtime design. |
| [#88](https://github.com/jesseakc/sip/pull/88) | Draft | [0436a71](https://github.com/jesseakc/sip/commit/0436a7158f8c2eefe65e6b4828ea6cf0d74d9232) | 1 | Deployment profiles | Use one artifact and selectable profiles. Use a dedicated database, storage and keys for an isolated organization. Keep the API persistent across web deploys. |
| [#89](https://github.com/jesseakc/sip/pull/89) | Draft | [3d44220](https://github.com/jesseakc/sip/commit/3d4422030c1d7e775bdeee9bd6d633196a59201e) | 1 | Deployment gaps | Refresh the gap register against current code. Reconcile #82 and #104, then verify tenant reuse, singleton scheduling, durable jobs and real document indexing. |

### Service contracts and finance

| PR | Status | Head | Files | Owner | Recommended action |
| --- | --- | --- | ---: | --- | --- |
| [#90](https://github.com/jesseakc/sip/pull/90) | Draft | [acfc37b](https://github.com/jesseakc/sip/commit/acfc37b2995c1ba0454407dd53375a61d8d24b6f) | 1 | Contracts | Own agreements, effective dates, amendments, entitlements and references to evidence. Test overlapping revisions and date-bound lookup. |
| [#91](https://github.com/jesseakc/sip/pull/91) | Draft | [3f9706f](https://github.com/jesseakc/sip/commit/3f9706fd3d9a74b27b3ddcb1d777a1b1cdc53424) | 1 | Coverage rules | Return deterministic coverage with rule revision and rationale. Feed #92 without requiring AI. Test exclusions, deductibles and effective dates. |
| [#92](https://github.com/jesseakc/sip/pull/92) | Draft | [17b5c5b](https://github.com/jesseakc/sip/commit/17b5c5be936179b071332e75ced5d2ad7ee3d619) | 1 | Service billing | Own exact amounts, currencies, rate snapshots and allocations. Use idempotent events from expenses and coverage. Keep SaaS fees in #37. |
| [#93](https://github.com/jesseakc/sip/pull/93) | Draft | [766e708](https://github.com/jesseakc/sip/commit/766e708ef79457e6668343181e19ed50ab652e08) | 1 | Invoices | Require a frozen charge snapshot, approval and secure attachment. Prevent duplicate issuance on replay and check recipient permissions. |
| [#94](https://github.com/jesseakc/sip/pull/94) | Draft | [3d254e1](https://github.com/jesseakc/sip/commit/3d254e1a2d541a59aa4ec0c2d67df18dfe161b1d) | 1 | Contract extraction | Use optional evidence-grounded extraction on versioned documents. Route exceptions to review. No automatic change to approved coverage. |
| [#95](https://github.com/jesseakc/sip/pull/95) | Draft | [9f11ae9](https://github.com/jesseakc/sip/commit/9f11ae9dc384e4bc2269b778dd6f42c66aa0c99f) | 1 | Accounting adapters | Map external accounts per tenant. Exercise retries, duplicate acknowledgments and reconciliation with synthetic payments. |
| [#96](https://github.com/jesseakc/sip/pull/96) | Draft | [5bee53e](https://github.com/jesseakc/sip/commit/5bee53ed96938bd01b8576b4e469640e2de5d3d9) | 1 | Contract analytics | Compute renewals, utilization and profitability from permitted history. Test time-zone boundaries and expired terms. |

### Agent evaluation

| PR | Status | Head | Files | Owner | Recommended action |
| --- | --- | --- | ---: | --- | --- |
| [#97](https://github.com/jesseakc/sip/pull/97) | Draft | [2ccc05a](https://github.com/jesseakc/sip/commit/2ccc05a22370d5c4fe68f2d7b33ee416e3d7e376) | 1 | Agent readiness | Inventory actual callable APIs, permissions and side effects. Record unknowns and missing contracts before publishing any gateway claims. |
| [#98](https://github.com/jesseakc/sip/pull/98) | Draft | [ac6e2df](https://github.com/jesseakc/sip/commit/ac6e2df678245dfd56eae2b37ab072081eefd026) | 1 | Agent evaluation | Create the proposed 25 to 30 synthetic tasks. Include missing access, stale sessions, ambiguous intent and cross-tenant denial cases. |
| [#99](https://github.com/jesseakc/sip/pull/99) | Draft | [b26b291](https://github.com/jesseakc/sip/commit/b26b29102004d04440507e177b3569f0c5846336) | 1 | Tool contracts | Define small typed schemas and standard errors. Require bounded paging, idempotency and approval binding for eventually writable tools. |
| [#100](https://github.com/jesseakc/sip/pull/100) | Draft | [d45414e](https://github.com/jesseakc/sip/commit/d45414e9c5c21b0316416db6c643c8b3c8ce936c) | 1 | Capability catalog | Filter before discovery and recheck on invocation. Hide unknown, unhealthy or disabled tools. Measure metadata budget and revoke cached permissions. |
| [#101](https://github.com/jesseakc/sip/pull/101) | Draft | [08b9052](https://github.com/jesseakc/sip/commit/08b9052fc8e0a699794f431ed224dbf0184a4138) | 1 | Agent workflows | Run discovery through execution on disposable tenants. Score source correctness, refusal and audit events before enabling a client. |
| [#102](https://github.com/jesseakc/sip/pull/102) | Draft | [8506652](https://github.com/jesseakc/sip/commit/8506652aacd2f5278d9bcf5c43f6c29db9dd15ac) | 1 | Directory readiness | Publish only verified integration and setup claims. Include privacy disclosures, synthetic demonstrations and evidence for each directory. |
| [#103](https://github.com/jesseakc/sip/pull/103) | Draft | [b9adad4](https://github.com/jesseakc/sip/commit/b9adad4f5d6932e1d8afc533ffeb132d09d608e2) | 1 | Agent metrics | Record aggregate selection, latency, cost and failures via OBS. Avoid prompts, per-tenant leaks and unbounded metric labels. |

### Recent merges

| PR | Status | Head | Files | Owner | Recommended action |
| --- | --- | --- | ---: | --- | --- |
| [#104](https://github.com/jesseakc/sip/pull/104) | Merged | [644471c](https://github.com/jesseakc/sip/commit/644471c56709dce91fa027449c023b0e3e4c3844) | 64 | Provider configuration | Use the merged schema, overrides, typed secret references, redaction and required-dependency behavior as the oracle. Remote connectivity still needs implementation tests. |
| [#105](https://github.com/jesseakc/sip/pull/105) | Merged | [843e61f](https://github.com/jesseakc/sip/commit/843e61f3a1bc41df86226c46ac8f11b5c548507c) | 1 | Sign-in UI | Retain pending-state behavior and no demo hint. Test rapid double-submit and failure recovery before replacing the web shell. |
| [#107](https://github.com/jesseakc/sip/pull/107) | Merged | [127cc05](https://github.com/jesseakc/sip/commit/127cc05911b4deea2664ba9bcc1aee3adc994ac6) | 1 | SQL regression tests | Retain independent fixtures, repeat cleanup and surviving-tenant checks. This resolved issue #106. Never reintroduce the removed seed migration. |
| [#108](https://github.com/jesseakc/sip/pull/108) | Merged | [f30dfbd](https://github.com/jesseakc/sip/commit/f30dfbd391d83d1254aa4689e0f5b144a0a5911c) | 3 | Domain specifications | Use the consolidated inventory, logistics and expense designs as independent plugin backlogs. No runtime code was delivered by this merge. |
