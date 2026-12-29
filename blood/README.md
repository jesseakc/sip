# SIP in Blood

[Development log](DEVLOG.md) · [Build verification](VERIFICATION.md) · [Host lifecycle](LIFECYCLE.md) · [Storage](STORAGE.md) · [Outbox](OUTBOX.md) · [Transport](TRANSPORT.md) · [MCP gateway](MCP.md) · [API engine](API_ENGINE.md) · [AI](AI.md) · [Installer](INSTALLER.md) · [Event contract](EVENTS.md) · [Identity boundaries](IDENTITY.md) · [Trades-first README](../README.md) · [Roadmap](ROADMAP.md) · [PR register](MIGRATION.md#pr-register)

The [SIPcore decision](SIPCORE.md) puts the host and native SDK entirely in Blood. See the [plugin contract plan](PLUGIN-CONTRACT.md) for execution models and [contributor guidance](AGENTS.md) for the rule on adding features to the core.

This workspace is the integrated Blood conversion branch. It contains the SIPcore host and SDK, durable storage/outbox, identity/session boundaries, provider configuration, transport and MCP gateways, the observability/audit stack and removable plugin foundations for service operations, scheduling, inspections, inventory, expenses, notifications and more. The CLI demo links four service plugins in its explicit composition; the other shipped plugins are optional and independently selectable. The same record IDs exist in two synthetic organizations. Changing the organization changes the result.

**Use synthetic data only.** Anyone running this CLI can select either legacy fixture, and the authenticated `access` command uses synthetic local tokens. It has no production login, database, HTTP server, UI, dynamic loader or business write path; lifecycle commands only write the local synthetic selection snapshot. The [web application](../QUICKSTART.md) runs separately.

## Build on Linux

Use [Blood 0.0.23](https://github.com/anomalyco/blood/releases/tag/v0.0.23), Clang 16 or newer with a working linker, Git and Python 3.11 or newer. Put `blood`, `clang` and `python3` on your `PATH`. The [workspace](workspace.blood) pins the compiler. The first run fetches the [locked TOML package](package.lock) from GitHub. On a clean Linux runner, [scripts/install-blood.sh](scripts/install-blood.sh) downloads that exact release and verifies its SHA-256 digest before adding it to `PATH`.

For a fresh checkout, run the following commands. If you already have this branch, run `./blood/verify.sh` from the repository root (or `./verify.sh` from `blood/`).

```sh
git clone --branch blood/plugin-foundation --single-branch https://github.com/jesseakc/sip.git sip-blood
cd sip-blood/blood
./verify.sh
```

The [verification script](verify.sh) checks the pinned toolchain, verifies `package.lock` with `pkg fetch`/`pkg update --dry-run` and leaves it unchanged, runs `--frozen` type/ownership checks, lint, native tests and builds three binaries, then runs [Python contract tests](tests/contracts.py), manifest and permission negative gates, reproducible build identity/artifact verification and a local-state backup/restore rehearsal. Keep the full checkout: those tests validate the existing web plugin manifests, all 17 shipped first-party Blood plugin manifests, and the Rust work-order source, but need neither a Rust build nor running services. See [build verification](VERIFICATION.md) for the clean runner, negative gates, build identity and recovery steps. The [Blood workflow](../.github/workflows/blood-verify.yml) runs this on a clean Linux runner without service credentials; SQL migrations and secret checks remain separate.

| Binary | Linked domain packages | Purpose |
| --- | --- | --- |
| `out/sip` | `assets`, `locations`, `parts`, `orders` | Service demo and demo-only tools |
| `out/sip-assets` | `assets` | Asset-only profile: resolves `A1`, rejects work orders |
| `out/sip-host` | None | Minimal offline host: health, empty catalog, lifecycle runtime |

The minimal `host` package depends only on `sdk`, `kernel`, `manifest` and the replaceable `state_store` adapter. It does not link domain plugins, collector or audit packages, and the demo-only `transitions` command is not part of that build. Run `blood pkg why kernel` and `blood pkg why assets` to inspect the dependency chains.

## Try the empty and asset-only hosts

```sh
./out/sip-host health
./out/sip-host list north
./out/sip-assets list north
./out/sip-assets get north sip_assets_get A1
./out/sip-assets get north sip_work_orders_get W1
```

The empty host starts offline and reports healthy with no providers or plugins, returns `[]` for discovery and exits 1 with the normal unavailable event for a business call. The asset-only host resolves `North pump` and rejects the work-order capability. No plugin manifest is needed by `out/sip-host`; the asset profile expects `plugins/assets/plugin.toml` relative to the working directory.

## Durable selections and lifecycle

Installation and per-tenant selections, grants and lifecycle transitions are durable JSON state managed by the replaceable [state_store](state_store/lib.blood) adapter. The kernel owns pure validation, version compatibility, dependency ordering, rollback and readiness rules; it has no plugin or storage imports. Readiness is recomputed from current compiled bindings, manifests, plugin health and provider probes on every discovery, dispatch and health check rather than cached as a menu. See [LIFECYCLE.md](LIFECYCLE.md) for the schema, rules and limitations.

```sh
export SIP_HOST_STATE_DIR=/tmp/sip-host-state
./out/sip health
./out/sip list north
./out/sip tenant-disable north sip-work-orders
./out/sip list north                      # work orders omitted, including after restart
./out/sip grant north work_order:read
./out/sip revoke north work_order:read
./out/sip remove sip-work-orders preserve # requires an explicit preserve|purge decision
./out/sip rollback
```

Read-only commands do not create state. A missing snapshot uses the explicit composition seed; a corrupt snapshot fails closed and is never overwritten. Mutation commands print `{"ok":...,"code":"applied"|error,"revision":N}`.

## Try the demo

Run from `blood/` so the CLI can find `plugins/assets/plugin.toml`, `plugins/locations/plugin.toml`, `plugins/parts/plugin.toml` and `plugins/orders/plugin.toml`. The other shipped plugins (schedules, inspections, inventory, expenses, notifications, field service, dispatch, knowledge, relationships, contracts, billing, logistics and activity) are available in the workspace but not selected by this four-plugin demo composition.

```sh
./out/sip list north
./out/sip get north sip_assets_get A1
./out/sip get north sip_locations_get L1
./out/sip get north sip_parts_get P1
./out/sip get north sip_work_orders_get W1
./out/sip get south sip_work_orders_get W1
```

Each command prints one JSON result to standard output. The six expected lines are shown in order.

```jsonl
["sip_assets_get","sip_locations_get","sip_parts_get","sip_work_orders_get"]
{"id":"A1","name":"North pump"}
{"data":{"id":"L1","name":"North Depot","type":"SITE","parent_id":null,"latitude":45.5231,"longitude":-122.6765,"metadata":null,"created_at":"2026-01-01T00:00:00Z","updated_at":"2026-01-01T00:00:00Z"}}
{"data":{"id":"P1","name":"North pump seal","part_number":"NP-100","description":"Synthetic seal kit","quantity_on_hand":"12","quantity_minimum":"2","unit":"ea","unit_cost":"48.50","storage_location":"Aisle N1","created_at":"2026-01-01T00:00:00Z","updated_at":"2026-01-01T00:00:00Z"}}
{"data":{"id":"W1","asset_id":"A1","status":"IN_PROGRESS"}}
{"data":{"id":"W1","asset_id":"A1","status":"ON_HOLD"}}
```

Each lookup also emits a [diagnostic event](kernel/telemetry.blood) on standard error. Trace IDs, timestamps and durations vary. The local CLI is an untrusted caller boundary and always emits only the coarse public code (`ok` or `unavailable`); detailed policy reasons require a host-owned trusted diagnostic sink and authorization, not an environment variable, header or request parameter. Asset details are flat. Locations, parts and work orders retain the `data` wrapper from the existing API. Locations reuse the Rust `asset:read` grant; parts use `part:read`. These responses include synthetic subsets of the web application's fields. The synthetic test-only `SIP_DEMO_SESSION` and `SIP_DEMO_TRACE` controls can only narrow access or suppress trace creation; see [the event contract](EVENTS.md).

| Symptom | What to check |
| --- | --- |
| `list` returns `[]` | Check the working directory, plugin manifests, selected session and `SIP_HOST_STATE_DIR`/`.sip-host-state` for a tenant opt-out, disabled installation or corrupt state. Every demo plugin reads its matching manifest, and work orders also require the asset binding. |
| Only `sip_assets_get` appears | Check the work-order, location and part manifests against their compiled descriptors and the durable selection state. |
| `get` exits 1 with `unavailable` | The host withheld the operation or found no record. The public event deliberately does not distinguish denial, stale session, missing data or disabled dependency. Check the capability name, policies, permissions, dependencies and manifest; trusted host diagnostics require an authorized host-owned sink. |
| Exit 2 | Check command arguments, the `north` or `south` fixture name, or the file passed to `inspect`. |

Local tools and diagnostics help check compatibility and operations.

```sh
./out/sip inspect ../plugins/sip-migration-studio/plugin.toml
./out/sip transitions
./out/sip clock
./out/sip conform
./out/sip collector-stress
./out/sip audit-demo /tmp/sip-audit-demo
SIP_SYNTHETIC_REFERENCE_TIME=2026-12-26T18:00:00Z ./out/sip clock
TRACEPARENT=00-0123456789abcdef0123456789abcdef-1111111111111111-01 \
  ./out/sip get north sip_assets_get A1
```

Use `inspect` only on trusted local manifests. It reads [eight fields](../docs/plugins/manifest-reference.md#blood-manifest-subset) without activating the plugin or validating the entire web manifest. The transition command prints all 100 ordered pairs for the ten work-order states, 18 of which are allowed. The [tracing guide](TRACING.md) describes parent/child context propagation and the explicitly synthetic clock-offset report; the [SDK guide](SDK.md) describes plugin telemetry hooks, runtime readiness enforcement and conformance checks; the [collector guide](COLLECTOR.md) describes bounded in-memory collection, consent, retention and the synthetic stress command; the [audit guide](AUDIT.md) describes fail-closed mutation obligations, stable IDs, hash-chained durable audit records and tenant-scoped access/export.

## How a plugin fits

| Package | Owns | Direct dependencies |
| --- | --- | --- |
| [sdk](sdk/contract.blood) | Descriptor, lookup/mutation signatures, telemetry/health/error contracts, trace parser and conformance harness | Standard library only |
| [kernel](kernel/lib.blood) | Session/policy checks, dependency resolution, discovery, dispatch, mutation contract, event format, audit obligations and clock classification | sdk |
| [identity](identity/lib.blood) | Replaceable local identity/session/tenant boundary adapter (roles, epochs, token purpose, revocation, origin/proxy/bootstrap checks) | sdk, kernel |
| [providers](providers/lib.blood) | Provider configuration, precedence, typed secret references, validation and readiness | toml |
| [storage](storage/lib.blood) | Tenant-scoped transactional storage contract, durable local adapter, record versions and migration registry/checksums | std (.Fs) |
| [outbox](outbox/lib.blood) | Durable transactional outbox, versioned event envelope, jobs, retry/backoff/dead-letter and replay protection | sdk, kernel, .Fs |
| [transport](transport/lib.blood) | Versioned HTTP/JSON adapter core: routes, auth context, CORS/TLS/origin/rate limits, bounded responses | sdk, kernel, identity |
| [mcp_gateway](mcp_gateway/lib.blood) | Read-only MCP capability catalog, JSON-RPC tools/list and tools/call with pagination and revocation checks | sdk, kernel |
| [collector](collector/lib.blood) | Replaceable bounded operational telemetry buffer, retention, consent and exporter adapter boundary | sdk, kernel |
| [audit_store](audit_store/lib.blood) | Replaceable durable local security audit chain adapter | sdk, kernel, filesystem (.Fs) |
| [bundle](bundle/lib.blood) | Optional diagnostic support bundles with filtering, bounds, TTL and integrity verification | sdk, kernel, .Fs |
| [diagnostics](diagnostics/lib.blood) | Opt-in tenant-scoped paginated timeline and trace queries | sdk, kernel, audit_store, .Fs |
| [assistant](assistant/lib.blood) | Optional grounded diagnostics assistant with deterministic synthetic provider and citations | sdk, kernel |
| [alerts](alerts/lib.blood) | Optional bounded alerting, grouping/dedup, SIEM/notification adapter boundary | sdk, kernel |
| [viewer](viewer/lib.blood) | Offline diagnostics viewer enforcing expiry, tenant/section access, escaping and bounds | standard only |
| [manifest](manifest/parse.blood) | Reading the shared fields in TOML | sdk, pinned toml |
| [state_store](state_store/lib.blood) | Replaceable durable local selection snapshot adapter | sdk, kernel, filesystem (.Fs) |
| [host](host/lib.blood) | Shared host runtime: readiness, durable selection enforcement, lifecycle CLI and events | sdk, kernel, manifest, state_store |
| [asset_host](asset_host/main.blood) | Asset-only composition using the shared host runtime | sdk, kernel, host, assets |
| [plugins/assets](plugins/assets/lib.blood) | Synthetic asset lookup | sdk |
| [plugins/locations](plugins/locations/lib.blood) | Synthetic location lookup with the API `data` envelope | sdk |
| [plugins/parts](plugins/parts/lib.blood) | Synthetic part lookup with the API `data` envelope | sdk |
| [plugins/orders](plugins/orders/lib.blood) | Synthetic order lookup, status encoding/transitions and work-order transition mutation | sdk |
| [plugins/schedules](plugins/schedules/lib.blood) | Recurring maintenance schedules, due calculation and dedup (foundation) | sdk |
| [plugins/inspections](plugins/inspections/lib.blood) | Checklist templates, typed item validation and inspection transitions (foundation) | sdk |
| [plugins/inventory](plugins/inventory/lib.blood) | Products, units, locations, movement ledger, balances and reservations (foundation) | sdk |
| [plugins/expenses](plugins/expenses/lib.blood) | Exact money, allocations, approvals and cost rollups (foundation) | sdk |
| [plugins/notifications](plugins/notifications/lib.blood) | Event rules, audiences, cooldown/dedup and delivery boundary (foundation) | sdk |
| [api_engine](api_engine/lib.blood) | Unified operation registry, AI/MCP tool metadata and read/mutation execute envelopes | sdk, kernel |
| [ai](ai/lib.blood) | Model-agnostic AI provider/router contracts, explicit profiles/secrets, budgets and deterministic synthetic adapter | providers, sdk |
| [installer](installer/lib.blood) | Plugin catalog/library, profiles, trades-first recommendations and core/default/optional selection plans | embedded catalog |
| [plugins/field_service](plugins/field_service/lib.blood) | Field service visits, PM/disposables, briefings, customer coordination and calendar adapter contracts | sdk |
| [plugins/dispatch](plugins/dispatch/lib.blood) | Dispatch availability board, candidate ranking and quick assignment/conflict controls | sdk |
| [plugins/knowledge](plugins/knowledge/lib.blood) | SIPmem document revisions, lexical retrieval, citations and optional grounded AI contract | sdk |
| [plugins/relationships](plugins/relationships/lib.blood) | Asset relationship graph, component lifecycle history and BOM foundations | sdk |
| [plugins/contracts](plugins/contracts/lib.blood) | Service agreements and deterministic coverage decisions | sdk |
| [plugins/billing](plugins/billing/lib.blood) | Work-order ledger, charges, invoices and replay-safe billing foundations | sdk |
| [plugins/logistics](plugins/logistics/lib.blood) | Shipments, cargo custody, multimodal journeys and observation freshness | sdk |
| [plugins/activity](plugins/activity/lib.blood) | Immutable hash-chained service history/timeline and summaries | sdk |
| [app](app/main.blood) | Demo composition plus demo-only transitions, clocks, trace IDs, conformance, collector, audit, provider reports and identity fixtures | All workspace packages |

The four demo plugins declare `enabled_by_default = false`; all optional shipped plugins are also disabled by default. The demo explicitly seeds the four service plugins in its installation and tenant selections and grants `asset:read`, `part:read` and `work_order:read`. The host checks that each parsed descriptor matches its compiled binding and the durable selection record. Simply changing `false` to `true` breaks that match. A work-order read also requires the asset plugin and its permission. The kernel recomputes availability on each call. The demo-only `transitions` command stays in `app`; `out/sip-host` does not expose it.

Handlers are trusted code linked into one binary. Changing code requires a rebuild. The SDK, kernel and plugins declare empty host capability lists, but in-process code has no sandbox. Keep third-party executables outside this process.

## Add a trusted read plugin

1. Create `blood/plugins/<package>/package.blood` using [assets](plugins/assets/package.blood) as the example. Use a unique package name, `caps: []` and only `sdk` as a direct dependency. The workspace includes `plugins/*`.
2. Add a [manifest](plugins/assets/plugin.toml) with a unique ID, one capability and at least one permission. Set `plugin_type = "functional"`, `sip_version = "0.1.0"` and `enabled_by_default = false`.
3. Export a binding with the same descriptor and a lookup that receives the host-selected organization and record key. Encode typed results as JSON. Return `.None` when the record does not exist in that organization. Supply `telemetry: .Some(...)` with version 1 health, errors, log, metric, trace and separate audit hooks as described in [SDK.md](SDK.md); without it the kernel refuses dispatch.
4. Add the package to the appropriate composition package (for example [app/package.blood](app/package.blood) and `demo_composition()` in [app/main.blood](app/main.blood), or a new profile using [host](host/lib.blood)). Register the binding and manifest path in the composition; the explicit seed selects it and grants its declared permissions to the synthetic fixture tenants. Keep domain rules out of the kernel.
5. Extend the [host tests](app/host_tests.blood) or [lifecycle tests](app/lifecycle_tests.blood) and [CLI checks](tests/contracts.py). Run `sdk.check_conformance` on the binding, test both a permitted call and a denied direct call after discovery, update any affected expected catalogs and run `./verify.sh`. Add new compositions through [host](host/lib.blood) rather than changing the kernel.

## Plugin library, installer and trades-first UX

SIP is designed to be understandable to blue-collar users, shop owners, receptionists
and maintenance supervisors—not only to IT. The plugin catalog and installer work
([proposal PR #111](https://github.com/jesseakc/sip/pull/111)) defines:

- **Mandatory core components** that are never toggleable;
- **Default business plugins** installed by default but easy to turn off (assets,
  locations, parts, work orders, schedules, inspections, field service, dispatch,
  service activity, notifications, inventory, expenses, relationships);
- **Optional plugins** off unless selected (contracts, billing, logistics, knowledge/
  SIPmem, infrastructure, interface/tooling adapters and third-party packages);
- **All first-party plugins listed in the library/marketplace** with plain-language
  names, benefits, setup effort and status (`implemented`, `in_development`, `planned`);
- **Guided profiles and plain questions** ("What work do you do?", "Who goes on service
  calls?", "Do you keep parts on the truck?") that recommend tools in everyday language;
- **Optional AI** with no default model/provider, explicit setup and a complete non-AI
  path.

The Blood `installer` catalog/selection engine is being implemented alongside this work.
See also the [field-service scheduling/calendar proposal](https://github.com/jesseakc/sip/pull/109)
and [dispatch board proposal](https://github.com/jesseakc/sip/pull/110).

## Verify and report compiler issues

Keep the pinned build reproducible. Try upgrades on a separate branch. Record the compiler version and store vintage, OS, architecture, Clang version, exact command, expected and actual output, and whether the issue repeats with a fresh cache. Reduce the example to a synthetic package, check [existing Blood issues](https://github.com/anomalyco/blood/issues) and keep a regression test. Remove credentials, customer records, environment dumps and private paths from public examples.

The [development log](DEVLOG.md) records baseline measurements and the next experiments. The repository's [license](../LICENSE) applies.
