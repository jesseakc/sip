# Plugin Catalog, Marketplace Library and Complete Installer

Status: proposed implementation specification (planning only; no runtime code in this PR).
Priority: P1 onboarding and plugin ecosystem foundation.

## Goal

Make SIP easy to install and configure for both a small repair shop and a large
enterprise operator while keeping SIPcore secure and minimal. Every first-party plugin
must appear in one authoritative plugin library/marketplace catalog with clear status,
dependencies, permissions and default-selection behavior. The installer must present all
plugins, let the operator choose deployment profile and toggle plugins on/off, keep core
components mandatory, include sensible default business plugins, and clearly separate
implemented plugins from in-development/planned listings.

This proposal consolidates and updates the earlier installer/marketplace concepts in
[#26](https://github.com/jesseakc/sip/pull/26),
[#38](https://github.com/jesseakc/sip/pull/38),
[#49](https://github.com/jesseakc/sip/pull/49) and
[#58](https://github.com/jesseakc/sip/pull/58) with the actual Blood plugin catalog and
recent scheduling/dispatch proposals
[#109](https://github.com/jesseakc/sip/pull/109) and
[#110](https://github.com/jesseakc/sip/pull/110).

## Trades-first, plain-language product principle

**This is the most important requirement for the catalog and installer: a blue-collar
worker must understand it immediately.** A technician, shop owner, receptionist, HVAC
installer, diesel mechanic, grounds crew lead or apartment maintenance supervisor should
not need to know what a plugin, manifest, capability, permission, outbox, migration or
runtime is. They should see plain answers to:

1. **What is this?** One short sentence in everyday trade language.
2. **What will it help me do?** Concrete daily benefits.
3. **Should I turn it on?** A simple recommendation based on the work they do.
4. **What happens if I turn it off?** Clear consequences in plain words.
5. **How hard is it to set up?** "Works out of the box", "Connect your email", or
   "Needs IT help".

### Language rules

- Lead with the job, not the technology. Say **"Track parts on your truck and in the shop"**
  instead of "inventory domain with movement ledger and reservations".
- Say **"See who is free right now"** instead of "availability projection and projection
  freshness".
- Say **"Schedule repeat maintenance so nothing gets missed"** instead of "recurring PM
  plan with cron due projection".
- Say **"Send the customer a confirmation and reminder"** instead of "notification rules
  and idempotent adapter".
- Say **"Save work orders and invoices"**, not "persistence provider and transactional
  outbox".
- Avoid jargon in customer-facing catalog/installer text: plugin, manifest, capability,
  permission, schema, API, MCP, tenant, RLS, outbox, migration, webhook, OIDC, JSON,
  runtime. Keep those terms in an optional **"Advanced / IT settings"** area for technical
  administrators, never on the main path.
- Use short sentences, plain verbs, familiar examples, icons and the customer's own
  trade terms (HVAC, appliance repair, lawn equipment, auto/diesel, robotics, medical
  devices).
- Explain every switch with plain labels: **ON = you will use this**, **OFF = hide it for
  now**; nothing scary, nothing permanent, can be changed later without losing records.

### Guided setup for real businesses

Instead of asking the user to choose from a technical list, the installer starts with a
short plain-language conversation (skippable for advanced users):

- What kind of work do you do? (HVAC, plumbing, appliance repair, apartment maintenance,
  landscaping/lawn equipment, auto/diesel repair, robotics, medical devices, industrial
  maintenance, warehouse/parts, other)
- How many people go out on service calls? (just me / 2–5 / 6–20 / 20+)
- Do you schedule repeat maintenance or inspections? (yes/no/not sure)
- Do you send technicians to customer sites? (yes/no)
- Do you keep parts or supplies on trucks/in a stockroom? (yes/no)
- Do you send estimates, invoices or take payment? (yes/no/not yet)
- Do you want reminders/confirmations sent to customers? (yes/no/not yet)
- Do you use Outlook, Google Calendar or paper calendars? (simple choices)

Based on those answers, show a **"Recommended for your business"** screen with big,
friendly cards:

> **Schedules — recommended**
> Plan repeat maintenance so nothing gets missed.
> Good for: HVAC tune-ups, apartment filter changes, mower service, fleet checks.
> [ON] Use this   [OFF] Not now

> **Dispatch board — recommended**
> See who is free right now and give them the next job in a couple of clicks.
> Good for: receptionists and dispatchers answering customer calls.
> [ON] Use this   [OFF] Not now

> **Parts & inventory — recommended**
> Know what parts are in the shop or on the truck before you promise a repair.
> [ON] Use this   [OFF] Not now

Every default plugin is pre-selected with a plain explanation and can be turned off with
one click. Optional plugins appear under **"More tools for your business"** with the same
plain language. In-development/planned items are clearly marked **"Coming soon"** and
cannot be mistaken for working features. A technician or office manager can finish setup
on a phone or tablet during a lunch break without a manual.

### Plain-language catalog fields

Every catalog entry must include, alongside its technical references:

- `plain_name` — everyday name (e.g. "Jobs & Work Orders", "Who's Free?" dispatch board);
- `what_it_helps_you_do` — one sentence a shop owner immediately understands;
- `benefits` — 2–4 concrete daily wins;
- `typical_for` — trades/business types where it helps most;
- `when_to_turn_on` — simple guidance;
- `when_off` — what the user will not see/do if turned off;
- `setup_effort` — "Works out of the box", "Connect email/calendar", "Needs IT help";
- `advanced_notes` — technical details shown only in the IT/admin section.

The plugin library/marketplace uses these plain fields as the primary UI and keeps
technical metadata available behind an expandable "Details for IT" drawer. Search accepts
trade words ("mower", "dishwasher", "semi truck", "filter change", "on call") not only
technical IDs.

### Installer UX acceptance criteria (in addition to the technical criteria below)

- A non-technical user can complete a recommended setup without seeing the words plugin,
  manifest, capability, permission, schema, API, tenant, outbox or migration.
- A small HVAC office manager, apartment maintenance lead, lawn-care owner, diesel shop
  owner or industrial maintenance supervisor can identify which tools help their job from
  the plain descriptions alone and toggle any default tool off/on with confidence.
- Each recommended card states what the tool does, who it is good for, and what turning it
  off means; advanced technical details are hidden behind an explicit "Details for IT"
  action.
- The three default profiles produce a working set of tools immediately; a user can
  finish setup without understanding the underlying architecture and change choices later
  without losing records.
- All plain-language content is tested for readability and checked to avoid unexplained
  technical jargon on the primary install path.

## Core versus plugins

### Mandatory SIPcore components (never selectable plugins)

These are always installed; the installer cannot turn them off:

- Blood host runtime and lifecycle (`host`, `kernel`, `sdk`, `manifest`);
- security boundaries (`identity`, tenant/session policy, permission enforcement);
- provider/configuration and secret references (`providers`);
- persistence primitives (`state_store`, `storage`, migrations registry);
- durable events/jobs (`outbox`);
- security audit and operational observability (`audit_store`, `collector`,
  telemetry/events);
- API engine/transport and MCP gateway (`transport`, `mcp_gateway`, `api_engine`);
- plugin catalog/lifecycle and local recovery/verification tooling.

An empty host remains valid: core starts offline with health, an empty capability catalog
and no exposed business operations if no business plugins are selected.

### Default business plugins (installed by default, toggleable)

"Default" does **not** mean mandatory. The installer enables these by default for
service-business profiles, but the operator can turn any of them off during installation
or later:

- `sip-assets` — assets and equipment;
- `sip-locations` — locations/service sites;
- `sip-parts` — parts catalog;
- `sip-work-orders` — work orders (depends on `sip-assets`);
- `sip-schedules` — recurring maintenance schedules;
- `sip-inspections` — checklist templates and inspections;
- `sip-field-service` — service calls, preventive maintenance plans, disposables and
  due-soon recommendations, technician briefings, customer coordination and calendar
  contracts (PR #109; in development, default when available);
- `sip-dispatch` — receptionist/dispatcher availability board and quick assignment
  (PR #110; in development, default when available);
- `sip-activity` — immutable service history/timeline (in development);
- `sip-notifications` — notification rules and optional delivery adapters;
- `sip-inventory` — products, locations, movement ledger, balances and reservations;
- `sip-expenses` — expenses and cost allocation foundation;
- `sip-relationships` — asset relationships, components and BOM foundations.

The exact default set is profile-driven and every default item has `default_selected:
true` and `disableable: true` in the catalog. Disabling a default plugin must not break
unrelated plugins or core. If another selected plugin depends on it, the installer must
show the dependency impact and require enabling the dependency, choosing a dependent
plugin off, or explicitly choosing a profile without that capability.

### Optional / specialist plugins (off by default, opt-in)

- `sip-contracts` — service agreements and deterministic coverage decisions;
- `sip-billing` — work-order financial ledger, charges and invoices;
- `sip-logistics` — shipments, cargo, custody and multimodal journeys;
- `sip-knowledge` — SIPmem document ingestion, revisions, lexical retrieval and
  citations;
- `sip-infrastructure` — optional data-center/energy infrastructure profile and
  connectors (planned, PR #58/#65/#67);
- `sip-core-ui` — official browser web interface when using the web shell;
- `sip-migration-studio` — migration/import tooling;
- `sip-test-bench` — plugin/sandbox testing UI;
- third-party/community catalog plugins — trust-verified and explicitly selected only.

AI features are optional regardless of plugin selection: no default model or provider
is preselected; the installer asks whether AI is enabled, requires complete explicit
configuration only when enabled, and allows skipping AI entirely. Deterministic
templates/lexical retrieval/manual workflows work with AI disabled.

### Plugin validation status

Each catalog entry carries a status:

- `implemented` — tested against the current host/API contract;
- `in_development` — listed in the library/marketplace and previewable, but the installer
  must not enable it as a production default until it passes conformance;
- `planned` — roadmap item, visible with no install/claim of functionality;
- `external` — third-party package subject to origin/signature/compatibility checks.

The library must never present planned or in-development work as implemented.

## Plugin catalog / marketplace library

Create one authoritative machine-readable catalog (for example
`catalog/plugins.json` or `blood/plugins/catalog.json`) generated/managed alongside plugin
manifests. Every plugin package must have an entry and every entry must validate against
its manifest.

### Catalog entry fields

- Identity: `id`, `name`, `plain_name`, `version`, `sip_version`, `status`,
  `description`, `what_it_helps_you_do`, `benefits`, `typical_for`, `when_to_turn_on`,
  `when_off`, `setup_effort`, `author`, `license`, `homepage`/documentation reference.
- Marketplace metadata: `category` (service, supply-chain, finance, operations,
  knowledge, infrastructure, interface, integration, tooling), `tags`, `icon`, `tier`
  (`default` or `optional`), `default_selected`, `disableable`, `minimum_plan`,
  `verticals` (HVAC, property maintenance, automotive/diesel, robotics, medical devices,
  landscaping, warehouse, industrial, etc.).
- Contracts: `plugin_type`, `permissions`, `capabilities`, `dependencies`,
  `optional_dependencies`, `provides`/`requires` extension points, `api_schema_versions`,
  `migrations`/data owner, `lifecycle`/health requirements.
- Trust/packaging: source/origin, checksums/signatures, offline package availability,
  compatibility range, review/security status, deprecation/upgrade notes.
- Default/profile matrix: which deployment profiles select the entry by default and
  whether the user may disable it. Core components are listed separately as mandatory
  platform components and cannot be toggled like business plugins.

### Library/marketplace behavior

- Search/filter by category, status, vertical, capability, default/optional, installed/
  available/update.
- Show exact permissions, dependencies, data/migration retention and compatibility before
  install/enable; a catalog entry or manifest request never grants runtime permission.
- Disabled and uninstalled plugins are absent from discovery/catalog exposure except the
  operator's marketplace view; disabling removes navigation/routes/handlers/cached tools
  but preserves data for authorized recovery/uninstall.
- Installed/update state is tenant-specific, with explicit preserve/purge removal
  decisions and rollback/upgrade checks.
- Third-party marketplace registries are opt-in; signatures/origin/offline install and
  compatibility checks follow #38; installer UX follows #26; AI step follows #49.

## Installer wizard

### Deployment paths

Support the same plugin selection model across all paths (see #26):

- signed native binary/package;
- source build;
- container/Compose/Kubernetes-style deployment;
- browser wizard, terminal/TUI wizard and headless/non-interactive flags/config file.

### Installer flow

1. **Welcome and environment check:** detect deployment profile, existing install/upgrade,
   permissions, required toolchain/services; keep production demo mode off.
2. **Core components (mandatory):** show core components as required/installed and not
   toggleable; verify health and data store/migration prerequisites.
3. **Profile selection:** Empty host, Small service shop, HVAC/field service, Property
   maintenance, Warehouse/inventory, Enterprise/industrial, or Custom. Profiles only
   choose defaults; every default business plugin remains toggleable.
4. **Plugin selection:** show all catalog entries grouped by category and status, with
   default-selected plugins pre-checked, optional plugins unchecked, and in-development/
   planned entries clearly labeled (not enabled by default). Support select all/none,
   per-category toggles, search, and display of permissions/dependencies.
5. **Dependency and impact resolution:** validate selected set, show dependency graph,
   auto-suggest required dependencies, block/confirm incompatible selections, show which
   default plugins were turned off and what capabilities disappear, preview migrations and
   data-retention choices.
6. **Identity/security:** create first administrator/bootstrap securely (no demo accounts),
   configure HTTPS/origin/proxy/trusted setup or defer with safe local defaults, review
   generated secrets (never printed/echoed).
7. **AI (optional):** explicit skip or enable with provider settings/secrets/readiness
   probe/test; no preselected model/provider; failure must not fabricate credentials or
   silently enable AI.
8. **Calendar/notification connectors (optional):** configure later or now; disabled
   adapters/degraded providers must not block core scheduling.
9. **Plan preview:** show exact selected core + plugin set, versions, permissions,
   capabilities, migrations, default-on plugins toggled off, optional plugins toggled on,
   and rollback/disable behavior.
10. **Install/activate:** run reviewed migrations, install/activate selected plugins,
    validate manifests/descriptors, run health/readiness probes, emit audit events, and
    fail safely with rollback/repair guidance.
11. **Finish/verification:** print/serve health, catalog and next-step instructions;
    verify UI navigation and APIs only expose selected healthy plugins.
12. **Later changes:** ongoing configuration manager/marketplace can enable/disable/update
    plugins with the same dependency/impact preview and preserve data by default.

### Non-interactive/automation contract

Expose a deterministic install plan/manifest input (JSON/TOML/CLI flags) so package
managers/CI can reproduce installations with the same core/default/optional semantics.
Outputs include selected plugin IDs, version constraints, disabled defaults, dependency
closure, permissions summary, migration plan and dry-run result. No hidden defaults that
differ between wizard and headless paths.

## Profiles and target organizations

Default profile examples (all business plugins remain toggleable):

- **Small service shop / handyman / landscaping / small-engine repair:** assets, locations,
  parts, work-orders, schedules, inspections, field-service, dispatch, activity,
  notifications, inventory, expenses, relationships.
- **HVAC / property maintenance / apartment appliance repair:** same field-service set plus
  customer coordination/calendar (#109), dispatch board (#110), notifications, inventory,
  expenses, service history; logistics/contracts optional.
- **Automotive / diesel / semi repair:** assets, locations, parts, work-orders, schedules,
  inspections, field-service, dispatch, activity, inventory, expenses, relationships;
  contracts/billing optional.
- **Medical/robotics/industrial enterprise:** service essentials plus relationships,
  inspections, contracts, billing, knowledge, infrastructure, notifications and optional
  identity/storage providers; only selected plugins become visible.
- **Warehouse / parts room:** assets, locations, parts, inventory, logistics (optional),
  work-orders (optional), expenses (optional), relationships (optional).
- **Empty host:** no business plugins; core health/catalog lifecycle only.

## Security and correctness requirements

- Core components cannot be disabled in the installer; default plugins are disableable
  and must be individually testable in disabled state.
- Disabling/removing a plugin must invalidate discovery, handlers, routes, scheduled jobs,
  queued subscriptions and cached grants, while preserving data unless explicit purge.
- Dependency resolution is fail-closed; no default profile may select a plugin whose
  dependency is disabled; in-development/planned plugins are never enabled by default.
- No catalog entry/manifest can grant runtime permissions or auto-enable an unapproved
  source; permissions shown in installer come from reviewed manifests and host grants.
- Secrets/AI credentials/connector tokens are never displayed in plan previews, logs,
  events or generated config examples; redaction tests required.
- Offline/signed/verified package checks and compatibility/version constraints must pass
  before activation; rollback on failed install/migration preserves last compatible state.
- Tenant/operator/brand isolation: one tenant's plugin selection never leaks into another
  tenant's catalog/navigation/API tools; catalog visibility is role-filtered.
- Accessibility/localization in wizard UIs; keyboard and headless operation supported.
- All catalog entries/libraries include license and data-retention notes; AGPL notices
  retained.

## Delivery slices / follow-on PRs

1. **INS-001 — Catalog schema and registry:** authoritative machine-readable catalog of
   core components + all first-party implemented/in-development/planned plugins, manifest
   validation gate, library/marketplace listing metadata and status rules.
2. **INS-002 — Installer plan/selection engine (Blood):** deterministic core/default/
   optional/toggle/dependency/profile resolution, disable/require impact checks, dry-run
   plan JSON and non-interactive flags; tests for default toggles/core immutability/
   dependency cycles/planned entries.
3. **INS-003 — Installer wizard UX:** browser/terminal/headless flows, profile selection,
   plugin toggles, permissions/dependency preview, first-admin bootstrap and health
   verification; accessibility and localization.
4. **INS-004 — AI/connectors step:** optional explicit AI provider/profile/secrets/probe,
   skip path, calendar/notification connector setup/defer, no default model.
5. **INS-005 — Lifecycle/marketplace actions:** enable/disable/update/install/remove with
   data preserve/purge, migration plan/rollback and tenant-scoped state; signed/offline
   catalog trust checks (#38), marketplace browse/search/filter.
6. **INS-006 — Deployment templates and verification:** profiles across binary/source/
   container/Compose, clean-room installs for small/field-service/warehouse/enterprise,
   recovery/restore/security tests and docs.

## Acceptance criteria

- The plugin library/marketplace lists **every** first-party plugin with accurate status,
  category/vertical tags, version, permissions, dependencies, tier/default selection and
  documentation; planned/in-development entries are clearly distinguished from
  implemented ones and never enabled as production defaults.
- Core components are shown as mandatory and cannot be turned off; no business plugin is
  secretly mandatory. Disabling any default business plugin succeeds when dependency
  constraints allow and removes its capabilities/routes/tools without breaking core or
  unrelated plugins.
- The installer works in browser, terminal and headless modes and lets the operator
  choose a profile, see all plugins, toggle defaults off, opt into optional plugins, review
  dependencies/permissions/migrations and preview the exact install plan before applying.
- A small HVAC/receptionist or apartment-maintenance profile defaults to field-service
  scheduling, dispatch, assets, locations, parts, work orders, schedules, inspections,
  activity, notifications, inventory, expenses and relationships; turning off e.g.
  dispatch or inventory hides those capabilities cleanly and does not break remaining
  plugins.
- AI is optional: installer can explicitly skip it; no model/provider is preselected; if
  enabled, missing/failed configuration blocks AI activation with redacted guidance, and
  all non-AI workflows remain usable.
- Headless install from a plan file produces the same selected/disabled/optional plugin set
  as the interactive wizard; invalid/cyclic/incompatible/planned selections fail closed
  with actionable errors before any mutation.
- Install/upgrade/disable/remove preserve data by default, require explicit purge, emit
  audit events, support rollback/restore and pass clean-room verification for empty,
  small-shop and enterprise profiles.
