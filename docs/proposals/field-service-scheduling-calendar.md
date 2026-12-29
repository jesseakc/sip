# Field Service Scheduling, Customer Coordination and Calendar Integration

Status: proposed implementation specification (planning only; no runtime code in this PR).
Priority: P1 field-service core workflow. This is a first-class SIP capability, not an
afterthought: technicians must be able to schedule service calls, coordinate them with
customers, sync them to calendars, and arrive with the right parts and checklist.

## Goal

Give service organizations a complete field-service scheduling workflow:

1. Plan recurring preventive maintenance (weekly, bi-weekly, monthly, quarterly,
   semi-annual, annual, custom intervals and usage-based triggers).
2. Know which disposables, parts and checklist items belong to each asset, model,
   service contract and maintenance visit.
3. Detect items that are due or will become due soon, and add them opportunistically
   to a visit already scheduled for the same asset ("while we are there").
4. Schedule a service call with the right field service representative, time window,
   customer, service address and equipment.
5. Show the schedule on internal dispatcher/technician calendars and customer-facing
   calendars, with optional synchronization to Microsoft Outlook/Microsoft 365,
   Google Calendar, CalDAV/Apple Calendar and other providers through replaceable
   adapters.
6. Coordinate the appointment with the customer using contact preferences,
   confirmation/reschedule/cancel links, reminders and optional automated email/SMS
   communication without making AI or an external calendar mandatory.
7. Give the technician a concise briefing: customer, address, equipment, service
   type/reason, PM procedure and checklist, required parts/consumables, due-soon
   items, safety notes, history, access instructions and documentation/signature
   requirements.

## Product scenarios

- **Preventive maintenance:** An annual PM for a chiller automatically includes the
  annual filter/dryer replacement and the standard annual inspection checklist.
- **Opportunistic replacement:** The same chiller is booked for a repair. The system
  sees that its 6-month disposable is due within the configured look-ahead window and
  proposes adding that item/part to the visit, subject to technician/parts availability.
- **Weekly/bi-weekly service:** A recurring service contract generates visits on the
  configured cadence, skips duplicates, respects holidays/blackout dates and records
  every generated visit.
- **Customer coordination:** A dispatcher selects a time window; SIP sends the
  customer a confirmation/reschedule/cancel link and reminders, records the response
  and updates the schedule and calendars.
- **Calendar sync:** A technician's events appear in Outlook and Google Calendar; a
  dispatcher can view customer appointments on the internal calendar; customer-facing
  events show only the information the customer is allowed to see.
- **Multi-technician visit:** A large job has a lead technician and crew; each
  technician gets the appropriate calendar event and briefing, while customer-visible
  details are bounded.

## Architectural boundaries

- The field-service scheduling capability belongs in an optional, independently
  removable SIP plugin (or a small family of plugins) with its own manifest,
  permissions, migrations, APIs, events, jobs, UI contributions and tests.
- SIPcore owns generic primitives only where every plugin needs the same guarantee:
  authenticated tenant/actor context, permission enforcement, lifecycle, audit,
  outbox/jobs, event envelope, transport and provider/secret registration.
- Customer/contact data, service addresses and calendar credentials are tenant-scoped
  and minimized. Calendar provider tokens are secrets handled by a replaceable
  provider/secret adapter; never included in logs, events, calendar descriptions or
  AI prompts.
- A calendar adapter is replaceable. Outlook/Microsoft Graph, Google Calendar and
  CalDAV must not be hard-coded into domain logic. A local/internal calendar must
  always work with no external provider configured.
- Notifications/email/SMS are delivered through the notification provider/plugin
  contracts (#45/#46 and the core outbox/jobs work). AI is optional; deterministic
  templates and manual scheduling must remain fully usable with AI disabled.
- The existing Rust/Next.js implementation remains the behavioral reference during
  migration; do not add scheduling/calendar tables or domain rules to the Blood kernel.

## Domain model (proposed)

### Customer and service location

- **Customer/account:** tenant-local ID, display name, billing/service contacts,
  communication preferences (email/SMS/phone, language, opt-in/out), time zone.
- **Contact:** name, role, email, phone, preferred channel, notification consent.
- **Service address:** structured address, access notes, gate/parking/site contact,
  geocode optional, time zone; may reference an existing SIP location.
- **Equipment/asset:** existing SIP asset ID plus model, serial, nameplate data,
  installed_at, warranty/contract, criticality, parent/component relationships.
- **Coverage/entitlement:** optional contract/service agreement reference for SLA,
  covered PM, billable vs non-billable, response windows.

### Maintenance plan and procedures

- **MaintenancePlan:** asset or asset-group scope, service type (preventive,
  inspection, calibration, consumable replacement, statutory, repair), frequency rule
  (calendar interval such as weekly/bi-weekly/every-2-weeks/monthly/quarterly/
  semi-annual/annual/custom, cron-like rule, seasonal window, or usage/meter trigger),
  anchor date/time zone, lead time, scheduling window, grace period, estimated
  duration, required skills/certifications, checklist template, version/effective
  dates.
- **PlanDisposable / PlanPart:** required item for a plan/service, quantity,
  unit, interval override, kit, optional/required, source (manufacturer procedure,
  customer contract, service policy), lead time/orderability.
- **MaintenanceChecklist:** versioned tasks/checks with types PASS_FAIL, NUMERIC with
  units/ranges, TEXT, PHOTO, SIGNATURE, MEASUREMENT; safety prerequisites; instructions
  and reference manual/document links. A plan/visit snapshots the checklist version so
  later edits never rewrite history.
- **Consumable/Disposable registry:** product/part identity, replacement interval,
  last replaced at (from work order/visit), next due, quantity, lot/serial tracking,
  warranty/recall status, compatible asset models.
- **Due projection:** next due for each plan/consumable from last completion,
  interval/usage, grace period, skipped/cancelled visit rules and calendar/time zone;
  never silently marks an item replaced without an authorized work-order completion.

### Service call and visit

- **ServiceCall / Appointment:** tenant, customer, service address, asset(s), service
  type (preventive maintenance vs repair/maintenance/service call), reason/code,
  priority/severity, requested/offered/confirmed time window, time zone, duration,
  status (requested, offered, confirmed, dispatched, en_route, in_progress, completed,
  cancelled, no_show), assigned technician(s)/crew and lead, customer contact,
  confirmation/reminder state, linked work order(s), source (manual, plan, request,
  integration), created/updated timestamps and record version.
- **Technician/Representative:** tenant member/employee with roles, skills,
  certifications, service territories, shift/working hours, PTO/blackout times,
  vehicle/equipment, capacity and travel-time assumptions; calendar availability and
  external calendar connection metadata (not raw tokens).
- **Schedule/assignment:** reservation of technician/time/asset with conflict and
  double-booking prevention, optimistic version/concurrency, time-window semantics,
  travel buffer and on-call/priority override. Technician availability can be
  imported from external calendar free/busy where authorized.
- **Visit plan:** ordered tasks/checklist + parts/consumables to bring/replace + tools/
  safety docs + notes and customer history. Generated at scheduling from the plan and
  asset state, then editable only with permission/authorized override and audit.

### Events

- `service_call.requested`, `service_call.scheduled`, `service_call.rescheduled`,
  `service_call.confirmed`, `service_call.cancelled`, `service_call.completed`,
  `service_call.no_show`
- `maintenance_plan.due`, `maintenance_plan.generated`,
  `disposable.due_soon`, `disposable.replaced`, `maintenance_plan.changed`
- `calendar.event.created`, `calendar.event.updated`, `calendar.event.cancelled`,
  `calendar.sync.failed`, `calendar.conflict.detected`
- `customer.notification.requested`, `customer.notification.delivered`,
  `customer.confirmation.received`, `customer.reschedule.requested`
- All events use the core versioned event envelope, tenant scope, correlation/trace
  context, idempotency key and safe payload allowlists.

## Core behaviors

### 1. Recurring maintenance planning

- Create/version maintenance plans per asset/model/contract with a time zone.
- Generate due occurrences deterministically from anchor date and cadence:
  weekly, bi-weekly (every 2 weeks), monthly (calendar-month aware, handle month-end),
  quarterly, semi-annual, annual, custom interval, and optional usage-based triggers.
- Respect grace periods, lead times, holidays/blackout dates, skipped visits and
  plan version effective dates without rewriting historical occurrences.
- Deduplicate generation by `(tenant, plan_id, due_window_id)` so repeated ticks,
  retries or duplicate job delivery create at most one visit/work-order proposal.
- Show due/overdue and next service date per asset, customer and plan; support manual
  schedule overrides with reason and audit.

### 2. Disposables and "while we are there" recommendations

- Each plan/asset model can declare disposables/parts and replacement intervals; the
  system tracks last replacement from completed work orders/visits and computes next
  due using interval/time/usage rules.
- When a visit is created or rescheduled, compute a bounded **due-soon look-ahead**
  (configurable per tenant/plan, e.g. 14/30/60 days) and surface:
  - already-due items,
  - due-soon items that can be added to this visit,
  - required parts/kits and quantities,
  - conflicts (not compatible, out of stock/not orderable, requires certification,
    already replaced, recalled, or customer not entitled).
- Recommendations are deterministic and explainable ("last replaced 2025-11-02,
  12-month interval, due 2026-11-02, within 30-day look-ahead"). A technician/
  dispatcher must approve adding optional items; high-risk/customer-billable changes
  require authorization and audit.
- Include parts reservation/pick-list handoff to inventory; never silently mutate
  stock when scheduling. Completion records actual installed parts/lots/serials and
  updates the disposable history transactionally.

### 3. Scheduling and dispatch calendar

- Internal dispatcher calendar: day/week/month/agenda by technician, crew, territory
  or customer; color/labels for preventive vs repair/service, priority, status and
  parts readiness; drag/reschedule with conflict checks and optimistic concurrency.
- Technician calendar: mobile-friendly agenda with visit details, route/address
  link, time window, customer contact, equipment, PM checklist, due-soon replacements,
  parts to bring, safety/access notes, history and documentation requirements.
- Customer-facing calendar/appointment view: appointment status, time window,
  technician/company branding (where appropriate), service address and what to
  expect; hide internal notes, other customers, internal diagnostics and sensitive
  fields by explicit field allowlist.
- Time zones and DST are explicit: store UTC instants plus customer/service time zone;
  render in viewer time zone; time-window appointments display "between 8:00–12:00"
  rather than a false exact time.
- Conflict detection: overlapping technician/crew, travel-time buffer, skills/
  certifications, asset unavailability, parts not ready, blackout/holiday, customer
  preferences and duplicate callbacks.
- Concurrency: optimistic record versions, idempotency keys for create/reschedule/
  cancel and atomic audit/outbox events; stale updates return conflict without
  partial calendar changes.

### 4. Technician briefing

Every scheduled visit produces a bounded, permission-filtered briefing containing:

- customer/account, site contact and contact preferences, service address,
  access/parking/safety notes, time window and time zone;
- equipment: asset ID/name, model, serial/nameplate, location/hierarchy, criticality,
  warranty/contract coverage, recent history and open issues;
- service reason/type (preventive maintenance vs repair/maintenance/service), plan
  version, due date and priority;
- PM procedure + checklist snapshot (what to inspect/test/replace) with instructions
  and reference documents;
- parts/consumables/disposables to bring/replace, quantities, kit/pick list,
  due-soon items included opportunistically, serial/lot requirements and core
  exchange/warranty notes;
- required certifications/PPE/special tools, permits or shutdown windows;
- prior work-order findings, known faults, customer preferences and required
  documentation/signature/photo evidence;
- "Do not perform / escalate if …" safety rules.
- Briefing data is tenant-authorized, minimized, shown on a need-to-know basis, and
  never includes secrets or unrestricted customer data in external calendar descriptions.

### 5. Customer coordination

- Capture customer contact points and preferences; explicit consent/opt-out for
  email/SMS; quiet hours and localization.
- Dispatcher can propose time-window options; system sends an appointment offer or
  confirmation via notification adapter (email/SMS/portal link), with signed,
  expiring, single-purpose tokens bound to tenant + appointment + action.
- Customer can confirm, request reschedule, propose another time, cancel (subject to
  policy) or add access notes; every action is authenticated/rate-limited, audited
  and produces idempotent events.
- Reminder schedule (e.g., 48h/24h/2h before, configurable/deterministic) with retry,
  dead-letter and no duplicates on redelivery; optional "technician on the way" event
  only if explicitly enabled and privacy-approved.
- Templates are versioned and deterministic with AI disabled; optional AI drafts must
  be grounded in visit/asset data and require a human to approve before sending.
- Customer-facing confirmation page/calendar `.ics` can be provided as an adapter,
  with strict field filtering and expiration.
- Communication failure never silently confirms a visit; expose delivery status and
  allow dispatcher follow-up. No automatic promise of arrival time without a confirmed
  schedule.

### 6. Calendar provider integration

Define one replaceable calendar provider contract with capability declarations:

- **Internal/SIP calendar:** always available; canonical source of truth for visit
  scheduling and internal visibility.
- **Microsoft Outlook / Microsoft 365:** Microsoft Graph calendar events/free-busy
  with OAuth/OIDC tenant-scoped connection, incremental sync tokens, webhook/change
  notification or bounded polling, event ID mapping and revocation.
- **Google Calendar:** Google Calendar API events/free-busy with OAuth, incremental
  sync tokens, watch channels/renewal or bounded polling, event ID mapping and
  revocation.
- **CalDAV/Apple Calendar and others:** standards-based CalDAV adapter or ICS
  subscription/export fallback; future providers (e.g., generic webcal) remain
  adapter work, not domain changes.

Provider contract requirements:

- Per-tenant/per-user connection records, encrypted/redacted secret references,
  token refresh, revocation, health/readiness probe and least-scope permissions.
- Explicit mapping of SIP visit fields to provider event fields with per-audience
  redaction: technician calendar may include internal briefing link/notes summary;
  customer calendar contains only customer-approved fields (no internal notes,
  no other assets/customers, no confidential diagnostics).
- Deterministic idempotency via external event ID mapping; create/update/cancel
  are replay-safe and reconcile after failures. No duplicate events on retries.
- Read free/busy for scheduling conflicts only when authorized; do not copy full
  external calendar content into SIP.
- Two-way changes: provider event time change/cancellation can create a scheduling
  change request that is conflict-checked and authorized; last-writer-wins is not
  allowed for conflicts. Expose conflict for dispatcher/technician resolution.
- Sync failures/degraded providers never block internal scheduling or customer
  notifications; queue retry/dead-letter and report status per connection.
- Calendar descriptions/briefings have bounded length; no raw credentials, tokens,
  internal policy reasons or unnecessary personal data.
- ICS export/subscription fallback is available without OAuth for offline/personal
  calendar use, with revocable scoped URLs.

## APIs and permissions (proposed)

- **Service calls:** create/update/reschedule/cancel/confirm/complete; list/filter
  by date range, technician, customer, asset, status; availability query; conflict
  dry-run.
- **Maintenance plans:** CRUD/version plans, pause/resume, due projection, generate
  occurrences, simulate schedule changes.
- **Disposables:** list due/due-soon per asset/customer, compute visit additions,
  approve/skip with reason, record replacement from completed work order.
- **Briefings:** get permission-filtered briefing per visit/technician; printable/
  mobile view; document links are separately authorized and short-lived.
- **Customer portal/links:** confirm/reschedule/cancel/access-note endpoints using
  expiring signed action tokens; rate-limited and audited.
- **Calendar connections:** connect/disconnect/status; list external calendars;
  sync now; resolve conflicts; export/subscribe ICS.
- **Permissions:** `schedule:read`, `schedule:write`, `service_call:read`,
  `service_call:write`, `service_call:dispatch`, `maintenance_plan:read/write`,
  `disposable:read/write`, `visit:briefing.read`, `customer:contact.read`,
  `customer:notify`, `calendar:connect`, `calendar:sync`, `calendar:admin`.
  Permissions are enforced on reads, writes, exports, jobs, calendar sync and
  customer links; tenant/assignment scope is revalidated on every operation.

## Security, privacy and correctness

- Strict tenant/operator isolation for customers, contacts, addresses, assets,
  appointments, briefings, calendar connections, tokens, exports and notifications.
- Minimize PII/contact/address exposure: field allowlists in calendar events,
  events, notifications and logs; no secrets/tokens in diagnostics or calendar text.
- Origin/HTTPS/proxy/bootstrap/rate-limit controls for customer action links and
  calendar callbacks; signed expiring tokens bound to action/tenant/record/actor.
- Approval and audit for dispatch overrides, billable/no-charge decisions, optional
  visit additions, customer-visible promises and privileged cancellation.
- Idempotency and optimistic concurrency for schedule mutations; failed audit/outbox
  blocks mutation; calendar updates reconcile after partial failure.
- No autonomous scheduling/dispatch decisions that bypasss human authorization for
  safety-critical or billable commitments; recommendations are explainable and
  overridable. AI may summarize/draft but never grants access or confirms a visit.
- Time-zone/DST correctness; interval/usage calculations deterministic and bounded;
  no loss of historical plan/checklist/visit snapshots.

## Delivery slices / follow-on PRs

1. **SCH-001 — Plugin scaffold and contracts:** manifest, capability registration,
   permissions, migrations, tenant scope, lifecycle/removal tests, core extension
   points only if missing.
2. **SCH-002 — Maintenance plans and procedures:** recurring/usage plans,
   versioning, due projection, checklist snapshots, determinism/tick dedup.
3. **SCH-003 — Disposables and opportunistic recommendations:** consumable registry,
   due-soon look-ahead, visit additions, inventory/parts handoff, approvals/audit.
4. **SCH-004 — Service calls, dispatch and internal calendar:** scheduling,
   time windows/time zones, availability/conflicts, assignment/crew, optimistic
   concurrency, dispatcher/technician views.
5. **SCH-005 — Technician briefing and visit execution:** filtered briefing, parts/
   checklist/evidence, completion updates disposable/work-order history.
6. **SCH-006 — Customer coordination:** contacts/preferences, confirmations,
   reschedule/cancel links, reminders, templates, delivery status/retries.
7. **SCH-007 — Calendar provider contract and internal adapter:** canonical internal
   sync, event mapping, idempotency, redaction, ICS fallback.
8. **SCH-008 — Outlook/Microsoft Graph adapter:** OAuth connection, incremental sync,
   free/busy, change/cancel handling, revocation, failure isolation.
9. **SCH-009 — Google Calendar adapter:** OAuth connection, incremental sync,
   free/busy, change/cancel handling, revocation, failure isolation.
10. **SCH-010 — CalDAV/other adapters and two-way conflict UX:** standards adapter,
    conflict detection/resolution, subscriptions, observability/runbooks.
11. **SCH-011 — Reporting, accessibility and end-to-end evaluation:** dispatcher/
    technician/customer analytics, localization/time zones, synthetic end-to-end
    scenarios, migration/backfill from existing work orders/schedules.

## Acceptance criteria

- A tenant can create weekly, bi-weekly, monthly, quarterly, semi-annual and annual
  plans; repeated ticks/retries produce at most one occurrence per due window;
  DST/month-end/blackout/skip behavior is tested.
- A planned visit automatically includes the correct checklist snapshot, disposables,
  parts/kits and technician briefing; edits to a plan do not rewrite past visits.
- When booking a repair for an asset, due-soon disposables within the configured
  look-ahead are surfaced with exact reason/quantities and can be approved into the
  visit; out-of-stock/incompatible/unentitled items are rejected or escalated with
  no stock mutation until completion.
- A dispatcher can schedule/reschedule/cancel a service call with customer, address,
  equipment, technician, service type and time window; conflicts (double booking,
  travel buffer, missing certification, parts not ready) are prevented; stale updates
  conflict without partial changes.
- Internal dispatcher, technician and customer calendar views show the right
  fields for each audience, including customer, service address, equipment, assigned
  field service representative, service type (PM vs repair), time window and
  briefing/parts summary; internal notes/secrets never leak to customers.
- Outlook/Microsoft 365, Google Calendar and CalDAV/ICS adapters can be disabled
  independently; internal scheduling and customer coordination still work offline.
  Create/update/cancel sync is idempotent, retries/dead-letters safely, handles
  revocation/token expiry, and does not duplicate events after replay; external
  free/busy is used only when authorized.
- Customer confirmation/reschedule/cancel flow is tenant-scoped and permission/
  token bound; automated emails/SMS are deterministic with AI disabled, retried
  safely without duplicates, and reflect actual delivery state; opt-out/consent is
  honored.
- Two tenants cannot read, schedule, reschedule, export, notify or sync each
  other's customers, contacts, addresses, assets, visits, briefings, calendars or
  tokens; revocation and assignment removal take effect immediately across reads,
  jobs, links and calendars.
- All calendar/communication secrets and sensitive customer data are absent from
  logs, events, diagnostics, calendar descriptions and AI prompts; failed audit or
  outbox commit blocks protected mutations; recovery/reconciliation is tested.
- Existing SIP deployments continue to work with the scheduling plugin disabled;
  installing/removing it does not break core or unrelated plugins, and retained data
  follows explicit preserve/purge rules.
