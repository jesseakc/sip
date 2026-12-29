# SIP Blood conversion review and priority plan

Reviewed: 28 December 2026 · integration branch `blood/integrated-conversions`

This review covers the current Blood workspace, the Rust/Next.js reference, issue
[#82](https://github.com/jesseakc/sip/issues/82), and all 106 pull requests in the
[PR register](MIGRATION.md#pr-register).

## 1. Where the conversion stands

### Implemented and verified in Blood

- Host, SDK, manifest reader, dependency resolution, permission checks, durable
  selections, lifecycle transitions, readiness probes and empty/asset-only hosts.
- Local identity/session/tenant adapter: active membership, roles, epoch,
  access/refresh purpose, logout/revocation, origin/proxy/bootstrap checks,
  tenant-scoped cache and zero-handler denials across dispatch, direct, cached
  and background-job paths.
- Provider configuration: local/remote/disabled modes, precedence, typed secret
  references, required/optional readiness, no fallback and redacted reports.
- P0 observability `OBS-001` through `OBS-010`: events, tracing/clocks, SDK
  conformance, bounded collector, durable hash-chained audit, support bundles,
  diagnostics/trace API, grounded assistant, alerting and offline viewer.
- Read-only service plugins: `sip-assets`, `sip-locations`, `sip-parts` and
  `sip-work-orders`, including status encoding and all 100 transition pairs.
- Build verification: pinned toolchain/lockfile, frozen checks, negative
  manifest/permission gates, reproducible build identity and local recovery
  rehearsal.

Combined verification on `blood/integrated-conversions`: `blood check`, zero
lint findings, 145 native tests, 34 contract tests, three built binaries,
manifest/permission negative gates and recovery rehearsal all pass.

### PR disposition (all 106 PRs)

- **6 merged:** #1, #25, #104, #105, #107, #108. Keep as behavior/oracle only;
  do not replay their branches.
- **5 closed:** #28 (superseded by #104), #36 (outside SIP), #43, #44 and #59
  (consolidated into #108).
- **95 open drafts:** proposals and test/requirement specifications. None is a
  ready runtime implementation to cherry-pick. Only #2, #3, #4, #57, #58 and #83
  contain non-Markdown files; they are stale or incomplete relative to the
  integrated Blood work.
- **Already represented in Blood:** #27, #30/#31 (local slice), #57, #64/#100,
  #72–#81, #104. Mark them implemented only at the scope demonstrated by tests;
  production identity, PostgreSQL/RLS and deployment proofs remain open.

### Core conversion still missing

1. **Persistence provider contract and tenant-safe transactions.** A replaceable
   store with migrations/checksums, optimistic record versions, transaction-local
   tenant context and RLS-like denial on missing/mismatched tenant. The Rust SQL
   migration history (`001`–`014`, with `004` absent) remains authoritative and
   must not be rewritten. The Blood `pkg/pg` path is explicitly unaudited, so the
   first slice should keep the adapter replaceable and test a local durable
   implementation before any production PostgreSQL claim.
2. **Durable outbox, jobs and event bus.** Versioned event envelope, tenant-scoped
   transactional outbox, idempotency keys, retry/backoff/dead-letter handling,
   subscriber replay protection and authorization recheck before delivery.
3. **Write path primitive.** Host-authorized mutations with approval binding,
   expected record version, idempotency, atomic commit of state + security audit
   + outbox, duplicate/timeout reconciliation, and one authoritative writer.
4. **Transport adapter.** Versioned HTTP/JSON adapter over the same dispatcher as
   the CLI: discovery, reads, mutations, errors, pagination, request identity,
   CORS/origin/HTTPS/proxy boundaries, rate limits and redacted diagnostics.
5. **Agent/MCP gateway contract.** Read-only capability exposure with stable tool
   metadata, bounded pagination, evidence links, revocation rechecks and no
   detailed-policy leakage. OpenCode is the first local client (#5, #12, #97–#101).
6. **Identity and deployment hardening.** Production OIDC/Entra adapter with
   issuer/audience/JWKS rotation, membership mapping, session revocation, service
   identities and delegated approvals; mandatory production startup/ingress
   checks (#31, #32). Keep synthetic local identity for tests only.
7. **External execution adapters.** Isolated WebAssembly and remote-service
   conformance against the same operation schemas; no arbitrary native loading
   (#27, #64).
8. **Deployment and comparison proofs.** Generated-data read comparison,
   reproducible deployment, PostgreSQL/object-storage backup/restore and
   clean-room staging isolation (#29, #40, #41).

### Plugin conversion priority

**P1 — service essentials (build first)**
- **Field-service scheduling and customer coordination (top P1 priority; proposal
  PR #109):** recurring preventive maintenance plans (weekly, bi-weekly, monthly,
  quarterly, semi-annual, annual, custom/usage-based), service calls with customer,
  address, equipment, assigned field service representative and PM-vs-repair type,
  technician briefings, disposables/parts due-soon look-ahead ("while we are there"
  additions), customer contact preferences and automated confirmation/reschedule/
  reminder emails, internal dispatcher/technician/customer calendars and replaceable
  Outlook/Microsoft 365, Google Calendar, CalDAV/Apple and ICS adapters with
  free/busy, idempotent sync, revocation, redaction and conflict handling. Related
  existing PRs: #22 (consumables/lifecycle maintenance), #34 (jobs/outbox),
  #45/#46 (notifications/email approvals); no prior PR covered the full workflow.
  Blood foundation started in `blood/plugin-schedules`.
- **Dispatch board and technician availability plugin (top P1; proposal PR #110):**
  standalone removable dispatch plugin for receptionists/dispatchers: at-a-glance
  who-is-available grid by date/time window, quick candidate fit/ranking with
  explainable reasons (skills, territory, workload, travel, parts, calendar
  free/busy), quick assign/reassign/hold/reschedule with conflict prevention,
  customer confirmation handoff and role-minimized receptionist mode. Scheduling
  plugin owns authoritative visits/assignments; dispatch plugin owns board views,
  availability projection and quick-dispatch workflows.
- Inspections: checklist definitions, typed items (PASS_FAIL, NUMERIC, TEXT,
  PHOTO), response validation and history (#8–#10 in the reference PRD).
- Service history/activity: immutable asset/work-order timeline fed by domain events.
- Work-order writes: transition, assign, hold/release, review, cancel, history and
  optimistic concurrency (#4, roadmap section 5).

**P1 — supply chain, finance and operations**
- Inventory foundation (#19, #108): product catalog/units, locations, lots/serials,
  movement ledger, balances, reservations, counts and idempotent intake.
- Expenses foundation (#108): exact decimal money, receipt/reference links,
  allocations to SIP objects, approval state machine and immutable audit.
- Notifications rules (#45): event subscriptions, audiences, cooldowns, ordering,
  replay protection and optional delivery adapters (never mandatory).

**P2 — extension depth**
- Asset relationship graph and component identity (#60, #61), BOM (#21) and
  logistics (#44/#108, after inventory).
- Contract coverage and billing (#90–#93), invoice snapshots and accounting
  adapters (#94–#96).
- SIPmem document ingestion and lexically grounded retrieval (#50–#56), object
  storage (#33), model provider registry (#35/#48) and optional AI diagnostics.
- Infrastructure profiles, reconciliation, temporal views and Redfish read-only
  connector (#58, #60, #61, #65–#71), plus notifications email/approval adapters
  (#46/#47) and Migration Studio/Test Bench/UI adapters.
- Agent distribution adapters (#6–#18, #83–#87) only after #5/#99–#102 prove the
  shared gateway and evidence.

**Deferred / not first work**
- Marketplace/installer/branding/commercial policy (#26, #29, #36–#42, #88–#89)
  except the deployment/security gates that protect core correctness.
- Forecasting/AI-first workflows until inventory, events, authorization and
  source-grounded retrieval exist.

## 2. Current implementation wave

Priority order for the next wave is: finish host-neutral persistence/event/write/
transport contracts, then land the first service and supply-chain plugins on those
contracts while preserving the empty-host and read-only profiles.

### Product principle: trades-first plain language

The installer, marketplace catalog and feature descriptions must be understandable to a
blue-collar worker, shop owner, receptionist or maintenance supervisor without technical
jargon. Every catalog entry needs plain names, what it helps them do, who it is for, what
happens when it is turned off and how easy setup is; technical details live behind an
optional "Details for IT" area. Guided setup asks about the work the business does
(HVAC, apartment maintenance, lawn equipment, auto/diesel, robotics, medical devices,
industrial maintenance, warehouse) and recommends tools in everyday language. Default
business tools are pre-selected but always easy to turn off; core components are
mandatory and never presented as plugins to toggle. See PR #111 for the catalog/installer
proposal and the `installer` package work.

### Core
0. **Plugin catalog, marketplace and installer (PR #111):** authoritative catalog for
   every first-party plugin with `implemented`/`in_development`/`planned` status,
   mandatory core components, default-but-toggleable business plugins, optional plugins,
   profile-based installer with plain-language trades-first UX and explicit optional AI
   configuration. Blood implementation is in `blood/installer` with 22 catalog entries
   and core/default/optional selection planning.
1. `storage` — tenant-scoped transactional storage contract, local durable
   adapter, record versions, migration checksum/registry and isolation tests.
2. `outbox` — durable transactional outbox/event envelope, idempotency,
   retry/backoff/dead-letter, tenant-scoped worker delivery and replay tests.
3. `mutations` — SDK/kernel mutation contract with approval/expected-version/
   idempotency, atomic state+audit+outbox semantics and duplicate/timeout tests.
4. `transport` — versioned HTTP/JSON adapter over kernel dispatch with security,
   rate-limit, error-mapping, pagination and redaction tests.
5. `mcp_gateway` — read-only MCP capability gateway with discovery, bounded
   pagination, evidence and revocation tests.

### Plugins
6. `plugins/schedules` — schedule model, due calculation, deduplication and
   synthetic tick tests.
7. `plugins/inspections` — checklist templates, typed response validation and
   execution/history semantics.
8. `plugins/inventory` — product/unit/location/movement-ledger/balance/reservation
   foundation with idempotency and tenant isolation tests.
9. `plugins/expenses` — exact money, allocations, approval transitions, audit and
   cross-tenant denial tests.
10. `plugins/notifications` — event-rule engine with audiences, cooldown/dedup,
    ordering/replay protection and replaceable delivery adapters.

Every package must stay removable, declare least capabilities, keep domain rules
out of the kernel, use synthetic data only and pass `blood check`, `blood lint`,
native tests and the repository verification without adding shared-file churn.
