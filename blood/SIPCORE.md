# SIPcore architecture decision

**Accepted on 25 December 2026 for the Blood implementation.** [Working prototype](README.md) · [Plugin contract](PLUGIN-CONTRACT.md) · [Delivery plan](ROADMAP.md) · [Contributor guidance](AGENTS.md)

**Implement SIPcore entirely in Blood. Keep every business feature removable.** A minimal installation must be able to start with zero business plugins, report its health and return an empty capability catalog. No cloud account, AI model, business database or user interface is required for that profile.

The existing Rust and Next.js application remains the reference for behavior and rollback. Work on new host features belongs in Blood. Keep the reference available for compatibility fixes and migration checks. The decision applies to the host and native SDK. It leaves room for independent test tools, SQL migrations and external services written in other languages.

## What exists today

The [workspace](workspace.blood) contains the Blood core packages and removable plugin foundations: SDK, kernel, manifest reader, provider configuration, replaceable collector, local audit adapter, support bundles, opt-in diagnostics reader, optional diagnostics assistant, optional alert provider, optional offline viewer, durable selection adapter, tenant-scoped storage, transactional outbox/jobs, versioned transport adapter, read-only MCP gateway, unified API engine, AI provider/router contracts, plugin catalog/installer engine, identity/session boundary adapter, shared host runtime, asset-only profile, first-party plugins (assets, locations, parts, work orders, schedules, inspections, inventory, expenses, notifications, field service, dispatch, knowledge, relationships, contracts, billing, logistics, activity) and the demo application. The [kernel](kernel/lib.blood) and [SDK](sdk/contract.blood) have no concrete plugin, storage, collector, diagnostics, assistant, alert, viewer, transport or MCP imports; pure lifecycle rules, readiness and mutation policy live in the kernel while replaceable adapters own persistence, identity, providers, transport and external services. The [minimal host](host/main.blood) links no domain package and starts offline with health, an empty catalog and unavailable business calls. The [asset-only profile](asset_host/main.blood) and the [demo application](app/main.blood) use the same [host runtime](host/lib.blood) with different explicit compositions; the demo retains concrete registrations and demo-only tools such as `transitions`. Installation/tenant selections, grants, lifecycle transitions, rollback and readiness probes are described in [LIFECYCLE.md](LIFECYCLE.md); storage/outbox/transport/MCP boundary docs are in [STORAGE.md](STORAGE.md), [OUTBOX.md](OUTBOX.md), [TRANSPORT.md](TRANSPORT.md) and [MCP.md](MCP.md). The plugin catalog/marketplace and complete installer are specified in [PR #111](https://github.com/jesseakc/sip/pull/111); field-service scheduling/calendar and dispatch are specified in [PR #109](https://github.com/jesseakc/sip/pull/109) and [PR #110](https://github.com/jesseakc/sip/pull/110), with the Blood `installer` catalog/selection engine implemented in `blood/installer` and integration continuing.

Only trusted, statically linked handlers run today. The prototype has no production authentication, database connection, network listener, WebAssembly runtime or remote plugin transport. See the [development log](DEVLOG.md) for the measured baseline.

## What belongs in SIPcore

| Host responsibility | SIPcore owns | A plugin or provider owns |
| --- | --- | --- |
| Registry and lifecycle | Identity, version checks, dependency ordering, readiness, activation and revocation | Implementation, setup, shutdown, data upgrades and recovery steps |
| Discovery and API routing | Operation names, schema selection, conflict checks and authorized dispatch | HTTP, CLI, MCP, UI and other transport bindings |
| Tenant and permission policy | Trusted request context, current membership, scopes and approval checks on each operation | Identity verification, directory integration and domain-specific eligibility rules |
| Configuration | Typed settings, precedence, required services, secret references and redacted diagnostics | Provider clients, credentials and deployment-specific storage |
| Event bus | Versioned event envelope, delivery obligations, routing and subscription policy | Durable storage, broker, retry worker and business subscribers |
| Observability and audit | Required event fields, outcome codes, redaction and audit obligations | Collectors, retention, alerting, audit storage and viewers |
| Native SDK | Shared types, lifecycle calls, error semantics and conformance tests | Domain schemas, UI contributions and client-specific bindings |

The host decides whether an actor may request a transition. The work-order plugin decides whether that transition is legal from the current state. Both checks must pass. Changing the rules for reopening a closed order should touch only the work-order plugin and its tests.

## Dependency boundaries

```mermaid
flowchart TD
    A["Deployment selects implementations"] --> B["Blood host"]
    A --> C["Trusted Blood plugins"]
    A --> D["Providers and adapters"]
    B --> E["Blood SDK"]
    C --> E
    D --> E
    D --> F["Versioned external contracts"]
    F --> G["Isolated WebAssembly modules"]
    F --> H["Remote services"]
```

This is the target dependency structure. The application selects concrete packages. The kernel depends on the SDK. Plugin packages depend on contracts and request another plugin's capabilities through the host. They never import each other's implementations, read each other's tables or bypass policy through a shared database client.

Build first-party domain plugins in Blood wherever practical. If an integration requires another runtime, expose it behind a documented provider or remote contract. Changing a database driver, identity provider or inference service must preserve the host's authorization behavior.

## Plugin ownership

| Family | Independently selectable capabilities |
| --- | --- |
| Service | Locations, assets, parts, work orders, scheduling, inspections and service history |
| Supply chain | Inventory, serialized intake, BOM, component genealogy, preventive maintenance, logistics and forecasting |
| Knowledge | Documents, object storage, search, SIPmem, embeddings, model routing and inference |
| Finance | Expenses, service agreements, coverage decisions, invoicing, accounting and operator subscriptions |
| Operations | Infrastructure profiles, read-only connectors, notifications, delivery channels, diagnostics and exports |
| Interfaces | Web, desktop, CLI, Migration Studio, Test Bench, MCP gateway and individual agent integrations |
| Infrastructure providers | Identity, PostgreSQL, local storage, clocks, durable jobs, event delivery and telemetry sinks |

Each business plugin owns its rules, migrations, events, permissions, tests and UI contributions. Choose those capabilities independently subject to declared dependencies. For example, work orders require assets in the current demo. Inventory can operate without billing, forecasting or AI.

## Deployment profiles

| Target profile | Explicit selections | What must remain possible |
| --- | --- | --- |
| Empty host | Local diagnostics and host policy only | Start offline with an empty catalog and no exposed business endpoint |
| Field service | Identity, persistence, assets, locations and work orders | Add scheduling, inspections, parts and a web interface independently |
| Warehouse | Identity, persistence and inventory | Receive and reconcile stock without service billing or SIPmem |
| Dedicated organization | A separate instance, database, storage namespace, keys and chosen plugins | Restore one organization independently while retaining checks on every request and job |
| Shared hosted service | Explicit tenant membership and isolated provider contexts | Prove isolation under connection reuse, cache hits, retries, exports and background processing before adoption |

A profile requiring identity, audit or persistence cannot serve protected work when those requirements fail. An empty installation confers no access rights. A missing optional service disables only the operations that need it.

## Rule for changing the core

> Every proposed addition to SIPcore must explain why a plugin cannot reasonably implement it.

A proposal identifies the invariant the host must guarantee, the smallest shared contract that can enforce it, and a test showing what fails if the host delegates it. Prefer a plugin if removing a single feature eliminates the need for the change.

| Proposal | Decision | Reason |
| --- | --- | --- |
| Prevent direct calls after a permission is revoked | Host | Every transport must apply the same decision. |
| Send an email when maintenance is overdue | Notification plugin | The email policy and delivery channel can be removed together. |
| Add a database-specific connection pool | Provider | The host needs a scoped transaction interface. Pooling belongs to the driver. |
| Add a mandatory trace field | SDK and host | A consistent field must survive every dispatch. |
| Store a vendor-specific trace format | Export plugin | Deployments can select a different collector or none at all. |

## Tradeoffs and review triggers

One host language reduces duplicate policy implementations. It also ties the host to a fast-changing toolchain. Pin compiler and package versions, run compatibility tests before upgrades and retain a working fallback. Keep the native trust boundary small. A new native binding requires a rebuild and executes in the host process.

Revisit the decision if a required permission boundary cannot be enforced, a compiler defect prevents a correct build or comparable workloads show an unacceptable resource cost. Record a reproducer, measurements and the affected capability in the [development log](DEVLOG.md). Evaluate an isolated adapter before widening the kernel.
