# SIP — Service Intelligence Platform

**SIP** is an open-source platform for tracking physical equipment, parts, work orders, preventive maintenance and field service. It is designed for **any organization that installs, maintains, repairs or services physical things** — from a one-person repair shop or apartment maintenance team to a multi-site industrial operator.

SIP keeps business features in removable plugins around a small, secure host (`SIPcore`). AI and external providers are optional. The next-generation host and SDK are written in [Blood](blood/README.md); the existing Rust API, Next.js web application and PostgreSQL reference remain available on [`main`](https://github.com/jesseakc/sip/tree/main).

## Who SIP is for

| Segment | Example organizations and workflows |
| --- | --- |
| **Industrial and enterprise** | Manufacturing plants, utilities, energy facilities, data centers, facilities teams and OEM service organizations maintaining machinery, production equipment and distributed assets. |
| **Field service and trades** | HVAC, plumbing, electrical, refrigeration, appliance repair and property-maintenance companies dispatching technicians to customer sites. |
| **Property and multi-family housing** | Apartment complexes and housing authorities tracking appliances (dishwashers, washers/dryers, water heaters), maintenance requests, parts and recurring inspections. |
| **Landscaping and small-engine repair** | Lawn care, grounds and equipment-rental businesses tracking mowers, trimmers and small equipment service, parts and preventive maintenance. |
| **Automotive and diesel** | Independent auto shops, dealership service departments, diesel/semi-truck repair shops and fleet maintenance teams managing vehicles, parts, jobs and service history. |
| **Robotics and automation** | Robotics companies, integrators and automation repair teams maintaining robots, controllers, sensors and production cells. |
| **Medical and laboratory devices** | Biomedical and medical-device service teams tracking installs, preventive maintenance, inspections, parts, documents and service history (with organization-specific compliance controls). |
| **Warehouses, inventory and logistics** | Parts rooms, spare-parts inventories, warehouses, equipment rental and mobile/vessel cargo operations. |

The same core works at different scales: a small shop can turn on only assets and work orders; a large operator can add inventory, dispatch, contracts, knowledge retrieval, infrastructure/telemetry and enterprise identity.

## Built for people who turn wrenches

SIP should feel obvious to the people doing the work—not just to IT. Setup is designed around plain questions and trade language: **"What work do you do?"**, **"Who goes out on service calls?"**, **"Do you keep parts on the truck?"** The installer then recommends the right tools in everyday words and lets anyone turn a tool off without losing records.

Examples of the plain-language approach:

| Plain name | What it helps you do |
| --- | --- |
| **Jobs & Work Orders** | Track a repair from the first customer call to "job done." |
| **Who's Free? Dispatch Board** | See at a glance who can take the next call and give them the job. |
| **Schedules** | Set up repeat maintenance so tune-ups, filter changes and service visits are never missed. |
| **Inspections** | Give technicians simple checklists on a phone or tablet. |
| **Parts on the Truck** | Know what parts are in the shop or on the truck before promising a repair. |
| **Service History** | Look up what was fixed, when, and which parts were used. |
| **Customer Updates** | Send confirmations, reminders and "we're on the way" messages without extra busywork. |
| **Invoices & Costs** | Turn completed work into charges, invoices and job-cost records. |

Technical details stay available under an optional **Details for IT** area. A technician, receptionist, shop owner or maintenance supervisor should never need to know what a plugin manifest, capability, permission, outbox or migration is to get their job done. See [PR #111](https://github.com/jesseakc/sip/pull/111) for the trades-first catalog and installer design.

## Key features

### Service operations and assets

- **Assets and equipment registry** — equipment identity, model/serial/nameplate, hierarchy and location tracking.
- **Locations** — sites, buildings, floors, rooms, zones, bins and service addresses.
- **Parts and inventory** — parts catalog, stock, lots/serials, movements, balances, reservations and replacements.
- **Work orders** — ten canonical statuses, the complete transition matrix, assignments and history (with a privileged review/cancellation approval path).
- **Preventive maintenance** — weekly, bi-weekly, monthly, quarterly, semi-annual, annual, custom and usage-based plans, due projection, deduplication and generated service visits.
- **Disposables and recurring replacements** — asset/model/plan-specific filters, belts, seals and consumables with replacement intervals and last-replaced history.
- **Inspections** — versioned checklists with pass/fail, numeric, text, photo/signature/evidence items, required checks and completion history.
- **Service history** — durable activity/audit history linked to assets, work orders, parts and customers.

### Scheduling, dispatch and customers

- **Field-service scheduling and customer coordination ([proposal PR #109](https://github.com/jesseakc/sip/pull/109))** — service calls with customer, service address, equipment, assigned field service representative, preventive-maintenance vs repair/service type, time windows and time zones.
- **Technician briefings** — customer/address/access notes, equipment, service reason, checklist/procedure, parts and disposables to bring, safety requirements, history and documentation.
- **“While we are there” recommendations** — detect disposables or parts due soon for equipment already being visited and propose adding them to the visit with approval and parts readiness.
- **Dispatch board ([proposal PR #110](https://github.com/jesseakc/sip/pull/110))** — receptionist/dispatcher at-a-glance view of who is available by date/time; availability, skills/certifications, territory, shifts, PTO, workload and conflict checks; quick assign/reassign/hold/reschedule.
- **Customer coordination** — contact preferences, confirmation/reschedule/cancel links, reminders and deterministic email/SMS templates (AI optional).
- **Calendar integration ([proposal PR #109](https://github.com/jesseakc/sip/pull/109))** — internal calendar plus replaceable Microsoft Outlook/Microsoft 365, Google Calendar, CalDAV/Apple and ICS adapters with free/busy, idempotent sync, revocation, privacy filtering and conflict handling.

### Inventory, finance and operations

- **Inventory plugin foundation ([proposal #108](https://github.com/jesseakc/sip/pull/108), PRs #19/#43)** — products, SKUs/GTIN checks, exact units/pack conversions, hierarchical/mobile locations, lots/serials, FEFO/FIFO, immutable movement ledger, balances, reservations and idempotent intake.
- **Expenses and service cost intelligence ([proposal #108](https://github.com/jesseakc/sip/pull/108), PR #59)** — exact minor-unit money, currency-rate provenance, receipt/evidence metadata, allocations to assets/work orders/customers, approval workflows and cost rollups.
- **Logistics ([proposal #108](https://github.com/jesseakc/sip/pull/108), #44)** — cargo visibility, containers/manifests, custody, mobile/vessel assets and service dispatch.
- **Service agreements, billing and invoices ([proposals #90–#96](https://github.com/jesseakc/sip/pull/90))** — contract coverage decisions, work-order financial ledger, invoices, accounting export and profitability analytics.
- **Notifications and customer communication ([PRs #45–#47](https://github.com/jesseakc/sip/pull/45))** — event rules, audiences, cooldowns/dedup, email/SMS delivery, approvals and optional grounded AI drafts.
- **Infrastructure and data-center operations ([PRs #58–#71](https://github.com/jesseakc/sip/pull/58))** — asset relationship graph, component lifecycle/history, data-center profiles, read-only Redfish connector, identity reconciliation, digital-twin history, provenance/quality and capacity planning.

### Knowledge, AI and agent access

- **SIPmem knowledge platform ([PRs #48–#56](https://github.com/jesseakc/sip/pull/48))** — document ingestion, object storage, knowledge versions/ACLs, technical manuals and temporal graph, authorized lexical/structured retrieval, connectors and optional grounded AI.
- **Optional AI** — model/provider configuration is explicit and tenant-scoped; deterministic/manual workflows remain fully usable with AI disabled. Evidence-grounded diagnostics and citations are bounded to authorized sources ([OBS assistant](blood/ASSISTANT.md)).
- **MCP and agent gateway ([PR #5](https://github.com/jesseakc/sip/pull/5), [PRs #97–#103](https://github.com/jesseakc/sip/pull/97))** — read-only capability discovery/tools, scoped evidence, pagination, revocation rechecks and conformance flows for agent clients such as OpenCode, Claude Code, Codex/ChatGPT, Cursor, Gemini CLI, Copilot, Windsurf, Cline/Kilo and others ([agent adapters #6–#18](https://github.com/jesseakc/sip/pull/6)).

### Platform, security and operations

- **Plugin architecture** — removable trusted plugins with manifests, capability/permission/dependency contracts, lifecycle install/enable/disable/upgrade/removal, rollback and tenant selections ([lifecycle guide](blood/LIFECYCLE.md)).
- **Tenant and identity boundaries** — local identity/session adapter with active accounts/memberships, roles, session epochs, access/refresh token purpose, logout/revocation, origin/proxy/bootstrap checks and tenant-scoped caches/jobs ([identity guide](blood/IDENTITY.md)); production OIDC/Entra and PostgreSQL RLS are planned ([#30](https://github.com/jesseakc/sip/pull/30), [#31](https://github.com/jesseakc/sip/pull/31), [#32](https://github.com/jesseakc/sip/pull/32)).
- **Durable core primitives** — storage with tenant-scoped transactions, optimistic versions and migration checksums ([storage](blood/STORAGE.md)); durable outbox/jobs/events with retries, idempotency and dead-lettering ([outbox](blood/OUTBOX.md)); host-enforced mutation contract with atomic state/audit/outbox hooks; versioned HTTP/JSON transport ([transport](blood/TRANSPORT.md)); read-only MCP gateway ([MCP](blood/MCP.md)).
- **Observability and audit** — versioned events, W3C trace propagation, monotonic durations, bounded telemetry collector, durable hash-chained security audit, support bundles, scoped diagnostics/trace explorer, grounded assistant, alerting/SIEM adapters and offline viewer ([events](blood/EVENTS.md), [diagnostics](blood/DIAGNOSTICS.md), [bundles](blood/BUNDLES.md), [alerts](blood/ALERTS.md), [viewer](blood/VIEWER.md)).
- **Provider configuration** — local/remote/disabled modes, precedence, typed secret references, required/optional readiness, no silent fallback and redacted diagnostics ([providers guide](blood/PROVIDERS.md)).
- **Build and recovery** — pinned Blood toolchain/lockfile, frozen checks, negative manifest/permission gates, reproducible build identity and local-state backup/restore rehearsal ([verification guide](blood/VERIFICATION.md)).

## Current implementation status

### Blood prototype (`blood/`)

The Blood workspace is the active next-generation SIPcore effort. The integrated conversion branch currently contains:

- **Core packages:** `sdk`, `kernel`, `manifest`, `providers`, `collector`, `assistant`, `identity`, `audit_store`, `alerts`, `bundle`, `diagnostics`, `viewer`, `state_store`, `storage`, `outbox`, `transport`, `mcp_gateway`, `api_engine`, `ai`, `installer`, `host`, `asset_host`, `app`.
- **Plugin foundations:** `plugins/assets`, `plugins/locations`, `plugins/parts`, `plugins/orders`, `plugins/schedules`, `plugins/inspections`, `plugins/inventory`, `plugins/expenses`, `plugins/notifications`, `plugins/field_service`, `plugins/dispatch`, `plugins/knowledge`, `plugins/relationships`, `plugins/contracts`, `plugins/billing`, `plugins/logistics`, `plugins/activity`.
- **Installer/catalog:** `blood/installer` includes a 22-entry plain-language plugin library (core mandatory components + implemented/in-development/planned/external plugins), business profiles, core/default/optional toggle selection, dependency planning, trades-question recommendations and explicit optional AI configuration.
- **Verification:** `./blood/verify.sh` — physical/logical checks, **395 native tests**, **34 contract tests**, three binaries, manifest/permission negative gates, reproducible build identity and recovery rehearsal.

The newly integrated plugin and core packages are working foundations with synthetic fixtures and native domain tests; common write/UI/provider workflows are being built in the priority plan ([blood/NEXT-PRIORITIES.md](blood/NEXT-PRIORITIES.md)) and the proposals below.

### Existing web application (`main`)

The Rust API, Next.js frontend and PostgreSQL schema remain the working browser reference for assets, work orders, locations, parts, inspections, schedules, documents, AI chat and Migration Studio. See the [web quick start](QUICKSTART.md) and [architecture guide](docs/architecture.md).

### High-priority proposals in flight

| Proposal | What it adds | Status |
| --- | --- | --- |
| **[PR #109](https://github.com/jesseakc/sip/pull/109)** | Field-service scheduling, recurring maintenance plans, disposables/due-soon recommendations, technician briefings, customer confirmation/email coordination and Outlook/Google/CalDAV calendar integration | Open draft |
| **[PR #110](https://github.com/jesseakc/sip/pull/110)** | Dispatch board and technician availability plugin for receptionists/dispatchers: at-a-glance availability, quick assignment, conflict prevention and customer handoff | Open draft |
| **[PR #111](https://github.com/jesseakc/sip/pull/111)** | Plugin catalog/marketplace library and installer: mandatory core, toggleable default business plugins, optional/planned listings, profiles by trade/business and plain-language trades-first setup | Open draft |
| **[PR #108](https://github.com/jesseakc/sip/pull/108)** | Inventory, logistics and expenses/service-cost plugin specifications | Merged planning docs; implementation foundations started |
| **[PRs #72–#81](https://github.com/jesseakc/sip/pull/72)** | Observability: events/tracing, SDK conformance, collector, audit, bundles, diagnostics, assistant, alerts and viewer | Implemented in Blood prototype |
| **[PRs #5–#18](https://github.com/jesseakc/sip/pull/5)** | Shared MCP gateway and individual agent-client integration proposals | Open drafts; MCP gateway core started |
| **[PRs #48–#56](https://github.com/jesseakc/sip/pull/48)** | SIPmem knowledge, document ingestion, retrieval, temporal graph, connectors and structured retrieval | Open drafts |
| **[PRs #90–#96](https://github.com/jesseakc/sip/pull/90)** | Service agreements, coverage rules, billing ledger, invoices and accounting analytics | Open drafts |
| **[PRs #58–#71](https://github.com/jesseakc/sip/pull/58)** | Infrastructure profile, asset relationships, component lifecycle, Redfish connector, reconciliation, digital twin and capacity planning | Open drafts |

See [blood/NEXT-PRIORITIES.md](blood/NEXT-PRIORITIES.md) for the full conversion review and priority queue.

## Run and verify

### Blood prototype

With [Blood 0.0.23](https://github.com/anomalyco/blood/releases/tag/v0.0.23), Clang 16+, Git and Python 3.11+ on Linux:

```sh
cd blood
./verify.sh
```

If you are starting from a clean clone, use the active Blood branch or your integrated conversion branch (the original public prototype is on `blood/plugin-foundation`). The CLI needs only synthetic fixtures and no Docker, database or cloud account. Keep customer data and credentials out of local demos.

### Web application

```sh
# from the repository root; see QUICKSTART.md for details
docker compose up --build
```

Fresh installations start empty, with AI disabled by default. See [QUICKSTART.md](QUICKSTART.md), [docs/development.md](docs/development.md) and [docs/deployment](docs/deployment) for configuration and provider setup.

## Documentation

- [Blood quick start and plugin walkthrough](blood/README.md)
- [SIPcore architecture decision](blood/SIPCORE.md)
- [Plugin contract and execution models](blood/PLUGIN-CONTRACT.md)
- [Engineering roadmap](blood/ROADMAP.md)
- [Conversion review and priority plan](blood/NEXT-PRIORITIES.md)
- [Development log](blood/DEVLOG.md)
- [106-PR migration register](blood/MIGRATION.md)
- [Progress tracker](docs/PROGRESS.md)
- [Architecture and runtime boundaries](docs/architecture.md)
- [Web API specification](docs/openapi.yaml)
- [Plugin development](docs/plugins/overview.md)
- [Product vision](docs/product-vision.md)

## Pull request roadmap and index

The repository has **109 pull requests** across planning, implementation and agent proposals: **6 merged, 5 closed and 98 open drafts**. Many open drafts are specifications and should be treated as requirements until an implementation PR lands; see the [migration register](blood/MIGRATION.md) for the review notes and disposition of the original 106-PR set.

### Key PR themes

- **#1, #25, #104, #105, #107, #108** — merged reference behavior, provider configuration, auth UI, migration fixtures and domain specifications.
- **#2–#4** — frontend upgrade, session/workflow authorization and work-order data-contract fixes in the Rust reference.
- **#5–#18** — shared read-only MCP gateway and per-client agent adapters.
- **#19–#24, #43, #44, #59, #108** — inventory foundation, serialized intake, engineering BOM, maintenance policies, fleet forecasting, logistics and expenses.
- **#26–#42, #57, #58, #64, #83–#89** — installer/marketplace, provider/tenant/security controls, identity providers, object storage, jobs/outbox, AI providers, distribution, deployment profiles and plugin capability contracts.
- **#45–#47** — notifications rules, email/approvals and grounded communications.
- **#48–#56** — SIPmem model registry, document ingestion, knowledge versions, manuals/temporal graph, routing/benchmarks, connectors and structured retrieval.
- **#60–#71** — infrastructure relationships, components, documents/evidence, data-center profiles, incidents, read-only Redfish, reconciliation, digital twin, provenance and capacity.
- **#72–#81** — observability contracts and implementations (events, clocks/tracing, SDK, collector, audit, bundles, diagnostics, assistant, alerts, viewer).
- **#90–#96** — service agreements, coverage decisions, work-order financial ledger, invoices, contract extraction, accounting and analytics.
- **#97–#103** — agent readiness, golden intent benchmarks, tool contracts, capability discovery, workflows, directory readiness and metrics.
- **#109–#110** — field-service scheduling/customer coordination/calendar integration and the dispatch board/availability plugin.
- **#111** — plugin catalog, marketplace library and complete installer with mandatory core, toggleable default plugins, optional plugins and trades-first plain-language UX.

<details>
<summary><strong>Complete pull request index</strong></summary>

### Current behavior, fixes and build checks
| PR | Status | Title |
| --- | --- | --- |
| [#1](https://github.com/jesseakc/sip/pull/1) | Merged | Preserve enum-backed columns and fix demo cleanup |
| [#2](https://github.com/jesseakc/sip/pull/2) | Open draft | Upgrade frontend dependencies and add an audit/build gate |
| [#3](https://github.com/jesseakc/sip/pull/3) | Open draft | Reject inactive and revoked sessions and enforce privileged workflow actions |
| [#4](https://github.com/jesseakc/sip/pull/4) | Open draft | Persist canonical work-order statuses and unwrap detail responses |

### Agent clients and shared MCP gateway
| PR | Status | Title |
| --- | --- | --- |
| [#5](https://github.com/jesseakc/sip/pull/5) | Open draft | [RFC] Propose a shared MCP gateway and AI client compatibility contract |
| [#6](https://github.com/jesseakc/sip/pull/6) | Open draft | [RFC] Propose a SIP integration for OpenAI Dots |
| [#7](https://github.com/jesseakc/sip/pull/7) | Open draft | [RFC] Propose a SIP connector and workflows for Grok Bot |
| [#8](https://github.com/jesseakc/sip/pull/8) | Open draft | [RFC] Propose a Claude Code plugin for SIP |
| [#9](https://github.com/jesseakc/sip/pull/9) | Open draft | [RFC] Propose a Hermes Agent plugin for SIP |
| [#10](https://github.com/jesseakc/sip/pull/10) | Open draft | [RFC] Propose an OpenClaw plugin bundle for SIP |
| [#11](https://github.com/jesseakc/sip/pull/11) | Open draft | [RFC] Propose a SIP plugin for Codex and ChatGPT |
| [#12](https://github.com/jesseakc/sip/pull/12) | Open draft | [RFC] Propose versioned OpenCode integration packages for SIP |
| [#13](https://github.com/jesseakc/sip/pull/13) | Open draft | [RFC] Propose a Cursor plugin and MCP setup for SIP |
| [#14](https://github.com/jesseakc/sip/pull/14) | Open draft | [RFC] Propose a Gemini CLI extension for SIP |
| [#15](https://github.com/jesseakc/sip/pull/15) | Open draft | [RFC] Propose SIP integrations for Copilot CLI, VS Code, and cloud agents |
| [#16](https://github.com/jesseakc/sip/pull/16) | Open draft | [RFC] Propose a SIP MCP integration for Windsurf and Devin Desktop |
| [#17](https://github.com/jesseakc/sip/pull/17) | Open draft | [RFC] Propose SIP integration packages for Cline and Kilo Code |
| [#18](https://github.com/jesseakc/sip/pull/18) | Open draft | [RFC] Propose SIP adapters for Goose, Amp, Kiro, and Pi |

### Inventory, engineering and maintenance
| PR | Status | Title |
| --- | --- | --- |
| [#19](https://github.com/jesseakc/sip/pull/19) | Open draft | Proposal: Inventory foundation and serialized bulk intake |
| [#20](https://github.com/jesseakc/sip/pull/20) | Open draft | Proposal: AI-assisted inventory intake and evidence repository |
| [#21](https://github.com/jesseakc/sip/pull/21) | Open draft | Proposal: Engineering BOM and serialized component replacement genealogy |
| [#22](https://github.com/jesseakc/sip/pull/22) | Open draft | Proposal: Consumables and lifecycle-based preventive maintenance engine |
| [#23](https://github.com/jesseakc/sip/pull/23) | Open draft | Proposal: Fleet maintenance intelligence and inventory forecasting |
| [#24](https://github.com/jesseakc/sip/pull/24) | Open draft | Proposal: Complete inventory and engineering documentation after PRs #19–#23 |

### Deployment, configuration, identity and security
| PR | Status | Title |
| --- | --- | --- |
| [#25](https://github.com/jesseakc/sip/pull/25) | Merged | docs: simplify README and organize documentation |
| [#26](https://github.com/jesseakc/sip/pull/26) | Open draft | [RFC] Standalone SIP installation wizard and plugin marketplace |
| [#27](https://github.com/jesseakc/sip/pull/27) | Open draft | [P0] Proposal: Plugin capability contracts and lifecycle |
| [#28](https://github.com/jesseakc/sip/pull/28) | Closed | [P0] Proposal: Provider selection and configuration resolution |
| [#29](https://github.com/jesseakc/sip/pull/29) | Open draft | [P0] Proposal: Reproducible commercial SIP operator distribution |
| [#30](https://github.com/jesseakc/sip/pull/30) | Open draft | [P0] Proposal: Operator, tenant and brand isolation |
| [#31](https://github.com/jesseakc/sip/pull/31) | Open draft | [P0] Proposal: Production deployment security hardening |
| [#32](https://github.com/jesseakc/sip/pull/32) | Open draft | [P1] Proposal: Pluggable identity, OIDC and SSO |
| [#33](https://github.com/jesseakc/sip/pull/33) | Open draft | [P1] Proposal: Pluggable object storage providers |
| [#34](https://github.com/jesseakc/sip/pull/34) | Open draft | [P1] Proposal: Background jobs, outbox and notification providers |
| [#35](https://github.com/jesseakc/sip/pull/35) | Open draft | [P1] Proposal: Pluggable AI inference and embeddings |
| [#36](https://github.com/jesseakc/sip/pull/36) | Closed | [P1] Proposal: SIP family-of-brands distribution framework |
| [#37](https://github.com/jesseakc/sip/pull/37) | Open draft | [P1] Proposal: Optional operator billing and subscriptions |
| [#38](https://github.com/jesseakc/sip/pull/38) | Open draft | [P1] Proposal: Federated plugin marketplace and installer |
| [#39](https://github.com/jesseakc/sip/pull/39) | Open draft | [P2] Proposal: Optional observability and operator control plane |
| [#40](https://github.com/jesseakc/sip/pull/40) | Open draft | [P2] Proposal: Backup, restore and provider portability |
| [#41](https://github.com/jesseakc/sip/pull/41) | Open draft | [P2] Proposal: Multi-provider deployment contract and security matrix |
| [#42](https://github.com/jesseakc/sip/pull/42) | Open draft | [P0] Proposal: AGPL licensing, trademarks, white-labeling and commercial distribution |
| [#57](https://github.com/jesseakc/sip/pull/57) | Open draft | CI, Dependabot, security policy, and pinned Actions |
| [#58](https://github.com/jesseakc/sip/pull/58) | Open draft | INF-006: Scaffold optional SIP Infrastructure hybrid plugin |
| [#88](https://github.com/jesseakc/sip/pull/88) | Open draft | docs: define portable SaaS and customer-controlled deployment architecture |
| [#89](https://github.com/jesseakc/sip/pull/89) | Open draft | docs: audit deployment gaps and sequence existing PR Worker work |

### Operational plugins, notifications and knowledge
| PR | Status | Title |
| --- | --- | --- |
| [#43](https://github.com/jesseakc/sip/pull/43) | Closed | Proposal: universal SIP Inventory plugin for retail, warehouses, service and cargo |
| [#44](https://github.com/jesseakc/sip/pull/44) | Closed | Proposal: SIP Logistics plugin for cargo visibility, mobile assets and service dispatch |
| [#45](https://github.com/jesseakc/sip/pull/45) | Open draft | docs: propose standalone notifications event and rules plugin |
| [#46](https://github.com/jesseakc/sip/pull/46) | Open draft | docs: propose notification email delivery and human approvals |
| [#47](https://github.com/jesseakc/sip/pull/47) | Open draft | docs: propose grounded AI stakeholder communications |
| [#48](https://github.com/jesseakc/sip/pull/48) | Open draft | docs(proposal): SIPmem 01 - Model-Agnostic AI Provider Registry |
| [#49](https://github.com/jesseakc/sip/pull/49) | Open draft | docs(proposal): SIPmem 02 - Installer Wizard: Mandatory AI Configuration |
| [#50](https://github.com/jesseakc/sip/pull/50) | Open draft | docs(proposal): SIPmem 03 - SIPmem Runtime Integration and Retrieval Baseline |
| [#51](https://github.com/jesseakc/sip/pull/51) | Open draft | docs(proposal): SIPmem 04 - Document Ingestion and Object Storage |
| [#52](https://github.com/jesseakc/sip/pull/52) | Open draft | docs(proposal): SIPmem 05 - Knowledge Base Management, Version Control and Diagnostic Records |
| [#53](https://github.com/jesseakc/sip/pull/53) | Open draft | docs(proposal): SIPmem 06 - Technical Manual Intelligence and Temporal Graph |
| [#54](https://github.com/jesseakc/sip/pull/54) | Open draft | docs(proposal): SIPmem 07 - System 1 Router and Model Benchmark Harness |
| [#55](https://github.com/jesseakc/sip/pull/55) | Open draft | docs(proposal): SIPmem 08 - Knowledge Connectors and Portability |
| [#56](https://github.com/jesseakc/sip/pull/56) | Open draft | docs(proposal): SIPmem 09 - SIPmem Structure-Aware Retrieval (STAIR-Inspired) |

### Infrastructure and data-center operations
| PR | Status | Title |
| --- | --- | --- |
| [#59](https://github.com/jesseakc/sip/pull/59) | Closed | [EXP-001–006] SIP Expenses plugin and Service Cost Intelligence architecture |
| [#60](https://github.com/jesseakc/sip/pull/60) | Open draft | INF-001: Typed asset relationships and dependency traversal (implementation proposal) |
| [#61](https://github.com/jesseakc/sip/pull/61) | Open draft | INF-002: Replaceable component identity and lifecycle history (implementation proposal) |
| [#62](https://github.com/jesseakc/sip/pull/62) | Open draft | INF-003: Secure document ingestion, revision control and applicability (implementation proposal) |
| [#63](https://github.com/jesseakc/sip/pull/63) | Open draft | INF-004: Wire SIPmem evidence pipeline and durable indexing (implementation proposal) |
| [#64](https://github.com/jesseakc/sip/pull/64) | Open draft | INF-005: Enforce plugin lifecycle, dependencies and permissions (implementation proposal) |
| [#65](https://github.com/jesseakc/sip/pull/65) | Open draft | INF-007: Data center asset profiles, topology and operational views (implementation proposal) |
| [#66](https://github.com/jesseakc/sip/pull/66) | Open draft | INF-008: Infrastructure incidents, maintenance and impact workflows (implementation proposal) |
| [#67](https://github.com/jesseakc/sip/pull/67) | Open draft | INF-009: Read-only Redfish discovery and hardware health connector (implementation proposal) |
| [#68](https://github.com/jesseakc/sip/pull/68) | Open draft | INF-013: Infrastructure identity resolution and source reconciliation (implementation proposal) |
| [#69](https://github.com/jesseakc/sip/pull/69) | Open draft | INF-014: Infrastructure digital twin and historical state (implementation proposal) |
| [#70](https://github.com/jesseakc/sip/pull/70) | Open draft | INF-015: Data provenance, quality and desired-versus-observed state (implementation proposal) |
| [#71](https://github.com/jesseakc/sip/pull/71) | Open draft | INF-016: Infrastructure capacity, headroom and utilization planning (implementation proposal) |

### Observability
| PR | Status | Title |
| --- | --- | --- |
| [#72](https://github.com/jesseakc/sip/pull/72) | Open draft | OBS-002: Time synchronization and distributed trace propagation [PR WORKER P0] |
| [#73](https://github.com/jesseakc/sip/pull/73) | Open draft | OBS-003: Plugin telemetry SDK and conformance checks [PR WORKER P0] |
| [#74](https://github.com/jesseakc/sip/pull/74) | Open draft | OBS-001: SIPcore telemetry contracts and Rust instrumentation [PR WORKER P0] |
| [#75](https://github.com/jesseakc/sip/pull/75) | Open draft | OBS-004: Telemetry collector and retention adapters [PR WORKER P0] |
| [#76](https://github.com/jesseakc/sip/pull/76) | Open draft | OBS-005: Security audit integrity and authorization [PR WORKER P0] |
| [#77](https://github.com/jesseakc/sip/pull/77) | Open draft | OBS-006: Diagnostic artifacts and support bundles [PR WORKER P0] |
| [#78](https://github.com/jesseakc/sip/pull/78) | Open draft | OBS-007: Diagnostics APIs and trace explorer [PR WORKER P0] |
| [#79](https://github.com/jesseakc/sip/pull/79) | Open draft | OBS-008: SIPmem evidence-grounded AI diagnostics [PR WORKER P0] |
| [#80](https://github.com/jesseakc/sip/pull/80) | Open draft | OBS-009: Anomaly detection, alerting and SIEM export [PR WORKER P0] |
| [#81](https://github.com/jesseakc/sip/pull/81) | Open draft | OBS-010: Offline diagnostics viewer plugin [PR WORKER P0] |

### Distribution, hosting and marketplace
| PR | Status | Title |
| --- | --- | --- |
| [#83](https://github.com/jesseakc/sip/pull/83) | Open draft | [RFC] DIST-001: MCP Registry and ten-channel distribution readiness |
| [#84](https://github.com/jesseakc/sip/pull/84) | Open draft | [RFC] DIST-002: Google Connected Apps distribution for Gemini and Search |
| [#85](https://github.com/jesseakc/sip/pull/85) | Open draft | [RFC] DIST-003: Microsoft 365 Copilot Agent Store publishing |
| [#86](https://github.com/jesseakc/sip/pull/86) | Open draft | [RFC] DIST-004: AWS Marketplace and Salesforce AgentExchange MCP listings |
| [#87](https://github.com/jesseakc/sip/pull/87) | Open draft | [RFC] DIST-005: Meta Muse and Grok catalog eligibility and release paths |

### Service contracts and finance
| PR | Status | Title |
| --- | --- | --- |
| [#90](https://github.com/jesseakc/sip/pull/90) | Open draft | [P1] CON-001: Service agreements and asset entitlement schema (implementation proposal) |
| [#91](https://github.com/jesseakc/sip/pull/91) | Open draft | [P1] CON-002: Deterministic contract coverage decision engine (implementation proposal) |
| [#92](https://github.com/jesseakc/sip/pull/92) | Open draft | [P1] BILL-001: Work-order financial ledger and charge calculation (implementation proposal) |
| [#93](https://github.com/jesseakc/sip/pull/93) | Open draft | [P1] BILL-002: Generate and attach approved work-order invoices (implementation proposal) |
| [#94](https://github.com/jesseakc/sip/pull/94) | Open draft | [P2] CON-003: AI-assisted contract extraction and exception review (implementation proposal) |
| [#95](https://github.com/jesseakc/sip/pull/95) | Open draft | [P2] BILL-003: Accounting export and payment reconciliation adapters (implementation proposal) |
| [#96](https://github.com/jesseakc/sip/pull/96) | Open draft | [P2] CON-004: Renewal, utilization and contract profitability analytics (implementation proposal) |

### Agent evaluation and readiness
| PR | Status | Title |
| --- | --- | --- |
| [#97](https://github.com/jesseakc/sip/pull/97) | Open draft | [ATO-001][P1] Agent-facing architecture and MCP readiness audit |
| [#98](https://github.com/jesseakc/sip/pull/98) | Open draft | [ATO-002][P1] Golden agent-intent benchmark and evaluation fixtures |
| [#99](https://github.com/jesseakc/sip/pull/99) | Open draft | [ATO-003][P1] MCP metadata and tool contract standards |
| [#100](https://github.com/jesseakc/sip/pull/100) | Open draft | [ATO-004][P1] Progressive capability discovery and plugin manifests |
| [#101](https://github.com/jesseakc/sip/pull/101) | Open draft | [ATO-005][P2] End-to-end agent workflow evaluation |
| [#102](https://github.com/jesseakc/sip/pull/102) | Open draft | [ATO-006][P2] Agent directory readiness and public documentation |
| [#103](https://github.com/jesseakc/sip/pull/103) | Open draft | [ATO-007][P2] ATO observability, reporting and recurring optimization |

### Recent merges, integration and new priorities
| PR | Status | Title |
| --- | --- | --- |
| [#104](https://github.com/jesseakc/sip/pull/104) | Merged | feat: provider selection, validation, diagnostics and secret resolution |
| [#105](https://github.com/jesseakc/sip/pull/105) | Merged | fix(login): disable submit while signing in; remove demo credential hint |
| [#107](https://github.com/jesseakc/sip/pull/107) | Merged | Test demo cleanup with independent migration fixtures |
| [#108](https://github.com/jesseakc/sip/pull/108) | Merged | Document proposed inventory, logistics and expense plugins |
| [#109](https://github.com/jesseakc/sip/pull/109) | Open draft | Proposal: Field service scheduling, customer coordination and calendar integration |
| [#110](https://github.com/jesseakc/sip/pull/110) | Open draft | Proposal: Dispatch board and technician availability plugin |
| [#111](https://github.com/jesseakc/sip/pull/111) | Open draft | Proposal: Plugin catalog, marketplace library and complete installer |

</details>

## License

[GNU Affero General Public License v3.0](LICENSE)
