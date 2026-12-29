# Dispatch Board and Technician Availability Plugin

Status: proposed implementation specification (planning only; no runtime code in this PR).
Priority: P1 field-service workflow. Companion to the field-service scheduling, customer
coordination and calendar proposal (PR #109).

## Goal

Give dispatchers and front-office/reception staff a fast, visual dispatch tool that answers
three questions at a glance:

1. **Who is available** on a given date and time window?
2. **Who is the best fit** for this customer, service address, equipment and service type?
3. **How do I assign, reschedule or notify** that field service representative without
   double-booking anyone or losing track of the customer?

The dispatch board is an optional, independently removable SIP plugin. It is designed for a
receptionist or dispatcher at an HVAC/service company who is on the phone with a customer
and needs to make a quick, safe scheduling decision.

## Primary users and jobs to be done

- **Receptionist / front desk:** answer a customer call, find the customer/equipment/service
  history, see who is available at the requested time, offer the earliest realistic window,
  book/assign the call and trigger customer confirmation.
- **Dispatcher / service manager:** balance the board across techs, territories and service
  types; fill gaps from cancellations; reassign overloaded or under-qualified technicians;
  handle urgent/emergency calls and overtime decisions.
- **Field service representative:** see assigned work clearly (via the scheduling/calendar
  plugin), understand preparation requirements and receive updates when dispatch changes.
- **Branch/operations manager:** see utilization, capacity, response windows and bottlenecks
  without reading raw route data or customer-private fields they are not authorized to see.

## Example scenario

An HVAC company receptionist receives a call at 9:15 AM for an annual maintenance visit at a
customer site. The dispatch board opens to today/this week and shows a grid of technicians
and time windows. A technician is already at a nearby site with the right certifications
and the required filter/disposable in stock; another is free later but lacks the
certification. The receptionist selects the available slot, sees the customer address,
equipment and required parts, assigns the technician, and triggers customer confirmation.
The scheduling, calendar and notification plugins handle the visit record, calendar event
and customer communication.

## Architectural boundary: separate dispatch plugin

- The **scheduling plugin** (PR #109) owns service calls, recurring maintenance plans,
  visit appointments, technician/crew assignment records, time windows, plan/checklist
  snapshots, disposables/parts needs and customer coordination contracts.
- The **calendar integration** owns calendar connection/sync/free-busy adapters for
  Outlook/Microsoft 365, Google Calendar, CalDAV/ICS and the internal calendar.
- The **dispatch plugin** owns the dispatcher/reception workspace: availability projection,
  board queries, fit/ranking recommendations, quick-assign workflows, conflict previews,
  dispatcher views/UI and the dispatch-specific assignment commands. Assignment mutations
  are delegated to the scheduling/assignment contract so there is one authoritative writer.
- The **notifications plugin** owns delivery; dispatch only requests approved
  customer/technician notifications through its contract.
- No dispatch UI, technician availability or assignment rules live in SIPcore. Core supplies
  identity/session/tenant enforcement, permissions, audit, outbox/events, durable writes,
  transport and plugin lifecycle.
- If the scheduling plugin is not installed, the dispatch plugin is hidden/disabled except
  for read-only synthetic fixtures/tests. It must not create a second authoritative
  work-order or service-call store.

## Dispatch board experience

### At-a-glance availability board

- **Views:** day, week, multi-day and timeline/agenda; group by technician, crew, territory,
  service type or availability status; filter by branch, skills/certifications, availability,
  shift, overtime, travel zone, parts readiness and service type.
- **Rows and columns:** rows by technician/crew (with avatar/initials, role, territory,
  shift, certifications and current status) and columns/bands by time window; cards show
  customer/account, service address/area, asset/equipment summary, service type (PM vs
  repair/service call), priority and assignment status.
- **Availability states:** available, tentative/hold, assigned, traveling/en-route, on job,
  on break, training/meeting, PTO/holiday, off shift, overtime, unavailable/blackout,
  external-calendar busy, stale/unknown. States are color + text/icon (never color alone)
  with legend and accessible contrast.
- **Freshness:** show last-updated time and data freshness; distinguish live internal state
  from external calendar free/busy that may be stale. Degrade to internal shifts/assignments
  when a calendar provider is unavailable; never claim another tech is free from stale data
  without a warning.
- **Receptionist mode:** simplified board with large type, keyboard shortcuts, search by
  customer/account/phone/address/asset/serial/service request, date/time picker, "next
  available" and "show available now" actions, minimal internal jargon and a clear
  call-handling flow. Contact details are masked unless the role permits viewing them.
- **Dispatcher mode:** denser board, drag/drop quick assignment (with conflict preview),
  bulk selection, hold/unhold, unassign/reassign, priority/emergency lane, overtime and
  territory filters, schedule locks and override-with-reason.
- **Mobile/tablet:** responsive read-and-assign view for managers on the floor; full
  dispatcher board optimized for desktop.
- **Empty/error/degraded states:** clear guidance when no one is available, when calendars
  are disconnected, when state is stale, or when a provider is rate-limited; never spin or
  silently show unavailable as free.

### Quick availability and fit search

For a requested customer/equipment/date/time window, the dispatch plugin computes a bounded,
explainable list of candidate technicians and windows:

- **Hard constraints:** active membership/role, assigned territory/branch, required
  skills/certifications for the asset/service type, working shift, no overlapping assignment,
  no PTO/blackout, required parts/kit readiness (or explicit exception), travel feasibility
  and service-level response window.
- **Soft ranking factors:** earliest arrival/response, proximity/travel-time estimate,
  current workload/overtime balance, continuity with prior technician, customer preference,
  language/communication needs, equipment familiarity, first-time-fix likelihood (from
  deterministic history, not mandatory AI), and cost/overtime indicators.
- **Output:** ranked candidates with reason codes ("available 10:00–12:00", "HVAC cert",
  "already booked 08:00–10:00", "missing part", "outside territory", "external calendar
  busy"). Recommendations are advisory and explainable; dispatcher/receptionist makes the
  final authorized decision. No opaque automatic dispatch for safety-critical or billable
  commitments.
- **Next available:** show earliest feasible slot per technician and overall earliest slot
  with tradeoffs (drive time, overtime, skill, parts). Offer multiple appointment windows
  when customer can choose.

### Quick assignment workflow

1. Search/select customer, service address, equipment and service reason (PM, repair,
   inspection, emergency) or open an existing unassigned service request.
2. Choose date/time window and filters (skills, territory, service type, parts readiness).
3. Board/search shows who is available and fit reasons; select technician/crew or let the
   dispatcher use a candidate.
4. Preview conflicts and impact (double booking, travel buffer, certification, parts,
   overtime, customer promise, calendar availability).
5. Confirm assignment/reassignment/reschedule through the scheduling plugin contract with
   idempotency key and optimistic record version; audit and outbox event commit atomically.
6. Trigger notifications/confirmation via notification plugin; show delivery/confirmation
   status on the board. If notification/calendar sync fails, assignment remains authoritative
   and the failure is visible/retryable.
7. Calendar events update via calendar plugin; external sync failures never roll back or
   duplicate the internal assignment incorrectly.

### Dispatcher controls

- Hold/reserve a slot briefly for a phone call (expiring soft hold with audit; prevents
  double booking but releases automatically on timeout/cancel).
- Assign/unassign/reassign one or multiple technicians/crew; set lead technician.
- Reschedule/cancel with reason and policy checks; emergency/priority override requiring
  elevated permission and reason.
- Request/require approval for overtime, out-of-territory, billable change or restricted
  customer action; approval binding to operation/resource/proposed version/actor/expiry.
- Reorder priority, mark no-show/return-to-service, open customer/asset/work-order/briefing
  details in side panel without losing board position/time window.
- Watch/filters saved per user; board auto-refreshes via bounded events/polling and shows
  conflict warnings before submit; stale board never silently overwrites newer assignment.

## Technician availability model

- **Working hours/shifts:** weekly pattern per technician, time zone, branch/territory,
  effective dates, holidays, exceptions and on-call coverage.
- **Time off/blackouts:** PTO, sick leave, training, meetings, unpaid/light duty, blackout
  dates; manual or imported from approved HR/calendar source with visibility limits.
- **External free/busy:** optional read-only busy intervals from connected Outlook/M365,
  Google or CalDAV calendars via the calendar plugin. The board shows only busy/free or
  opaque provider slots needed for dispatch; it does not copy full external event content
  into SIP unless explicitly authorized and necessary.
- **Skill/certification matrix:** tenant-defined skills, certifications, licenses, expiry
  dates and service-type eligibility; expired/missing certification blocks assignment with
  clear reason and override permission if policy allows.
- **Territory/travel:** branch/service area/geofence membership and optional travel-time
  estimate between jobs or from a base location; unknown travel is shown as unknown, not
  invented. Manual override with reason.
- **Capacity and assignment state:** current job status derived from scheduling/visit API,
  not a separate copy that can drift. Overtime/overnight/on-call eligibility explicit.
- **Availability freshness/staleness:** each source has last_success_at, TTL/expiry and
  status; stale external availability marks affected slots as unknown and requires
  confirmation before promising a customer.

## Data, contracts and events

The dispatch plugin consumes versioned contracts from the scheduling/identity/calendar/
inventory/notification plugins rather than reading their tables or duplicating their data.

- **Availability query contract:** `(tenant, date/time window, timezone, service type,
  skills/certs, territory, branch, include external busy, include tentative/travel) ->
  technician availability intervals + state + source + freshness + reason codes`.
- **Candidate/fit query contract:** requested service/customer/asset/window -> ranked
  candidates with hard-constraint pass/fail and explainable reasons.
- **Assignment contract:** create/reassign/unassign/hold/release/reschedule through the
  scheduling owner with expected version, idempotency key, approval/override binding and
  atomic audit/outbox emission.
- **Board query contract:** time-bounded view of appointments/assignments/tech status/holds
  for the authorized branch/territory, paginated/bounded, field-minimized by role.
- **Events:** `dispatch.board.updated`, `dispatch.hold.created/released/expired`,
  `dispatch.assignment.requested/assigned/reassigned/unassigned`,
  `dispatch.availability.changed`, `dispatch.conflict.detected`,
  `dispatch.override.approved/rejected`, `dispatch.notification.requested`.
  Events use the core envelope, tenant scope, trace/correlation and redaction allowlist.
- **Cache/projection:** read-only availability projection may be materialized for fast
  board queries, but it is disposable and rebuilt from authoritative scheduling/calendar/
  identity state; mutations never rely on a stale projection as authorization. Projection
  includes tenant, branch scope, freshness and version.

## Permissions and security

- Proposed permissions: `dispatch.board.read`, `dispatch.availability.read`,
  `dispatch.assign`, `dispatch.reassign`, `dispatch.hold`, `dispatch.override`,
  `dispatch.overtime.approve`, `dispatch.contact.view`, `dispatch.admin`.
- Role scoping: receptionist can read board/availability and create/assign within granted
  branch/territory limits; dispatcher can reassign/hold/override per policy; branch manager
  can view analytics and approve overtime; technicians see only their own assigned work and
  permitted availability details. Field-level filtering prevents receptionists from seeing
  private HR/PTO notes or unrelated customer records.
- Tenant/operator/branch isolation on every board query, availability query, assignment,
  notification and projection refresh. Cross-tenant or out-of-scope IDs return uniform
  unavailable/not-found without counts or existence leakage.
- Sensitive customer contact/address fields are minimized and masked by role, purpose and
  audit; no contact PII in URLs, logs, events, telemetry labels or calendar descriptions.
- CSRF/XSS-safe UI rendering, strict CSP, no secrets in frontend state/localStorage;
  calendar/notification provider tokens stay in server-side secret storage.
- Rate-limit availability queries and assignment actions; bound board time range, page size,
  candidate count and input sizes; prevent enumeration/timing attacks on phone/email search.
- Stale data and concurrent edits: optimistic record version on every mutation; stale
  assignment returns conflict with fresh board state instead of overwriting; idempotency
  key prevents duplicate assignment/notifications on retries.
- Audit all assignments/reassignments/holds/overrides/contact views and approvals without
  storing sensitive credentials; fail closed if required audit/outbox commit fails.
- Accessibility: keyboard navigation, focus management, screen-reader labels, color +
  text/icon status, large-text receptionist mode, responsive layout.

## Performance and reliability

- Board query for a day/week target: fast interactive p95 with bounded records; paginate or
  virtualize large technician/visit sets; no unbounded scan of all history.
- Availability query must not perform unbounded external calendar calls; use cached
  free/busy with freshness TTL, bounded provider timeouts and per-connection rate limits.
- Board refresh uses incremental events or bounded polling; no tight polling loops; external
  provider failure degrades only affected availability with visible status.
- Offline/synthetic mode for development and tests with recorded/synthetic provider data;
  no real customer data required for tests or demos.
- No mandatory AI: deterministic rule matching/ranking and manual override work completely
  without model access. Optional future AI summaries must be grounded in authorized
  board/scheduling data and never auto-assign or promise arrival times.

## APIs and UI integration points

- `GET /api/v1/dispatch/board?date=&range=&branch=&territory=&skills=&status=`
  (bounded, paginated/time-sliced; role-filtered)
- `GET /api/v1/dispatch/availability?from=&to=&service_type=&skills=&include_external=`
- `POST /api/v1/dispatch/candidates` (requested service/window -> ranked candidates/reasons)
- `POST /api/v1/dispatch/assignments` / `PATCH` reassign / `POST` unassign / `POST` hold /
  `DELETE` hold; each accepts expected version + idempotency key + optional approval/override.
- `POST /api/v1/dispatch/requests` (quick receptionist service request/intake)
- `GET /api/v1/dispatch/connections/status` (calendar/availability source health/freshness)
- UI contribution (hybrid/UI plugin): dispatcher board, receptionist quick-dispatch view,
  availability side panel, conflict dialog, saved filters and mobile manager view. Can be
  hosted by the existing web shell or a Blood UI surface when available; domain logic stays
  in plugin backend/contracts.

## Delivery slices / follow-on PRs

1. **DSH-001 — Plugin scaffold and contracts:** manifest, `sip-dispatch` package,
   permissions, tenant/branch scope, UI contribution registration, scheduling-plugin
   dependency/availability contract, synthetic board/availability data, lifecycle/disable
   tests.
2. **DSH-002 — Availability model and board query:** shifts, PTO/blackouts, skills/certs,
   territories, internal availability projection, freshness/staleness, bounded board query
   and accessible day/week view.
3. **DSH-003 — Fit/ranking and candidate search:** hard constraints, explainable ranking,
   next-available, travel/parts/certification reasons, deterministic rule tests.
4. **DSH-004 — Quick assign/hold/reschedule flows:** optimistic concurrency, idempotency,
   conflict preview, held slots/expiry, override/approval binding, audit/outbox atomicity,
   notification/calendar handoff.
5. **DSH-005 — Receptionist mode:** simplified fast board, search masked contacts, intake
   request, keyboard/accessibility, large-text responsive UI and "next available" flow.
6. **DSH-006 — External calendar availability integration:** consume scheduling/calendar
   plugin free/busy for Outlook/M365, Google, CalDAV with freshness, consent/scope,
   degradation and rate limits; never copy full private event content.
7. **DSH-007 — External notification/confirmation coordination:** connect dispatch actions
   to customer/technician notifications, confirmations, reminder status and retry visibility.
8. **DSH-008 — Manager controls, analytics and hardening:** overtime/territory overrides,
   conflict/exception reporting, utilization/capacity views, load/security/accessibility
   tests, recovery/reconciliation runbooks.

## Acceptance criteria

- An authenticated receptionist/receptionist role in an HVAC company can open the dispatch
  board, see at a glance which technicians are free, busy, traveling, on PTO or off shift
  for a selected date/time window, and search by customer/address/equipment or service type.
- The board shows customer, service address, equipment, service type (PM vs repair/service),
  assigned field service representative, time window and status on a legible day/week
  timeline, with role-appropriate field visibility and no secure/private data leakage.
- A receptionist can select an unassigned request or create a quick request, see ranked
  available technicians with explainable reasons (skills/certs, territory, workload,
  availability, parts readiness, travel, external calendar busy), choose one, see conflicts
  before confirming, assign within a rapid workflow and trigger customer confirmation.
- Double booking, overlapping assignments, PTO/blackouts, missing/expired certifications,
  unavailable required parts, stale external availability and out-of-territory assignments
  are detected or explicitly blocked/overridden with permission and reason; stale updates
  never overwrite a newer assignment.
- Assignments/reassignments/reschedules update the scheduling plugin's authoritative visit
  and calendar events; duplicate submissions/retries produce exactly one assignment and one
  notification request; failed notification or calendar provider does not silently roll
  back or duplicate the dispatch state.
- Internal scheduling/assignment remains usable with all external calendar/notification
  providers disabled or unreachable; stale external availability is visibly marked unknown
  with last-sync status and safe fallback to internal data.
- Two tenants, branches or unauthorized roles cannot view each other's board, availability,
  customer contacts, assignments, projections or notifications; revoked access takes effect
  immediately across board reads, candidate searches, assignments and jobs.
- The dispatch plugin can be installed, disabled or removed without changing SIPcore or
  breaking the scheduling plugin; disabling it removes board navigation/routes/cached
  projections while preserving authoritative scheduling records.
- Accessibility and usability checks pass for keyboard-only dispatch and receptionist flow;
  board performance stays interactive for bounded day/week windows and no AI or external
  provider is required for core dispatch decisions.
