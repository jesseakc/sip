# Host lifecycle and durable selections

[Run the host](README.md) · [Architecture](SIPCORE.md) · [Plugin contract](PLUGIN-CONTRACT.md) · [Roadmap](ROADMAP.md) · [Development log](DEVLOG.md)

The host owns installation state, per-tenant selections, grants, lifecycle transitions and readiness. A plugin owns its domain rules, migrations and data upgrades. This follows the [placement rule](AGENTS.md): every transport must see the same revocation, disable and removal decisions, and a plugin cannot safely enforce boundaries that govern whether it runs at all.

The kernel holds only pure selection/lifecycle rules and readiness checks. Concrete storage is a replaceable local adapter in [state_store](state_store/lib.blood); it writes one JSON file and can be replaced by another durable store without changing the kernel. The empty and demo compositions use the same runtime in [host](host/lib.blood).

## Three composition profiles

The same host code runs with different explicit compositions:

| Binary | Package | Linked domain packages | Behavior |
| --- | --- | --- | --- |
| `out/sip-host` | [host](host/package.blood) | None | Offline health, empty catalog and unavailable business calls |
| `out/sip-assets` | [asset_host](asset_host/package.blood) | `assets` | Resolves `sip_assets_get`/`A1`; rejects `sip_work_orders_get` |
| `out/sip` | [app](app/package.blood) | `assets`, `orders` | Existing service demo plus demo-only `transitions` and diagnostics |

`out/sip-host` depends only on `sdk`, `kernel`, `manifest` and `state_store`. It does not link the domain plugins, collector or audit adapter, and the demo-only `transitions` command is absent. Inspect the graph from `blood/`:

```sh
blood pkg why kernel   # kernel is reached only through sdk; no storage imports
blood pkg why assets   # assets is reached by asset_host and app, never by host
```

Run the empty host from any directory with no plugin files or services:

```sh
./out/sip-host health    # {"status":"healthy","ready":true,"state":"seeded",...}
./out/sip-host list north # []
./out/sip-host get north sip_assets_get A1  # exits 1, event on stderr
```

## Durable selection snapshot

The local adapter stores `host-state.json` under `$SIP_HOST_STATE_DIR`, defaulting to `.sip-host-state` in the current directory. A snapshot is versioned (`schema_version = 1`) and contains:

- `current`: the active selection state with `revision`, `installation`, `tenants` and `retired`.
- `previous`: the last compatible selection snapshot, used by rollback and never served directly.
- `installation`: one record per selected plugin with ID, version, installation-level `enabled`, approved permissions, capabilities, dependencies and provider requirement IDs.
- `tenants`: per-organization selections (`enabled` plugin IDs) and `grants` (permission names). These are separate from the request's actor session permissions; both must allow a call.
- `retired`: explicit removal decisions with the removed version and `data_preserved` (`true` for preserve, `false` for an explicit purge).

Missing state selects only the composition's explicit seed. That seed never auto-activates an unvalidated plugin from manifest metadata. A corrupt, invalid or tampered snapshot fails closed without being overwritten: the health command reports `unavailable`/`corrupt` and exits 1, discovery returns `[]`, direct calls return the ordinary unavailable refusal and lifecycle mutations reject with `state_corrupt`.

## Lifecycle transitions

All transitions are pure functions in [kernel/lifecycle.blood](kernel/lifecycle.blood) and are persisted by the adapter only after success. Rejected transitions never mutate the last compatible state.

| Transition | Rules | Failure examples |
| --- | --- | --- |
| `install` | Validate descriptor and URI/API version; require installed dependencies; reject cycles; start disabled | `incompatible_version`, `invalid_descriptor`, `dependency_missing`, `dependency_cycle`, `already_installed` |
| `enable` | Require installed plugin and installed+enabled dependencies | `dependency_disabled`, `already_enabled` |
| `disable` | Keep the plugin record and data; readiness recomputation hides dependants | `not_installed`, `not_enabled` |
| `upgrade` | Require compatible version progression, installed dependencies, no cycle, unchanged capabilities and no new permissions without approval | `incompatible_version`, `permission_expansion`, `capability_changed`, `dependency_missing`, `dependency_cycle` |
| `rollback` | Restore `previous` only when present and valid | `no_backup`, `invalid_state` |
| `remove` | Refuse while another installed plugin depends on it; require an explicit `preserve` or `purge` data decision; remove tenant selections and record the decision | `dependency_in_use`, `not_installed` |
| `tenant-enable` / `tenant-disable` | Select or deselect a plugin for one organization; dependencies must be selected first; isolation between organizations | `dependency_missing`, `not_selected`, `dependency_in_use` |
| `grant` / `revoke` | Change one tenant's permission grants immediately | `invalid_grant`, `grant_missing` |

Version compatibility accepts exact `sip_version = 0.1.0`. Pre-1.0 plugin upgrades require the same minor line and a non-decreasing patch; post-1.0 upgrades require the same major with non-decreasing minor/patch. Adding a permission or changing a capability requires explicit review rather than silently riding along with a version bump.

## Readiness is computed, not cached

Discovery, dispatch and `health` recompute readiness from the current compiled bindings, parsed manifest descriptors, plugin telemetry health, provider probes, durable installation/tenant selections, tenant grants and request-session permissions. No menu, catalog or probe result is cached.

- A changed or invalid manifest descriptor, selected version or selected permission hides the plugin.
- A selected plugin with no linked handler is reported as `handler_missing` and cannot serve.
- Optional provider outage hides only operations requiring that provider; unrelated capabilities remain available.
- A failed required provider makes host readiness `unavailable` and hides all business capabilities.
- A disabled or removed plugin, revoked grant, stale session, inactive actor or cross-tenant policy denies direct calls without executing a handler.

The `health` command prints `schema_version`, `status`, `ready`, state source (`seeded`, `loaded` or `corrupt`), provider probe results and plugin readiness reasons. It exits 0 when ready and 1 when unavailable.

## Lifecycle CLI

The host runtime commands work in every composition; only linked plugins can be selected by an entry point.

```sh
export SIP_HOST_STATE_DIR=/tmp/sip-host-state
./out/sip health
./out/sip state
./out/sip list north
./out/sip get north sip_work_orders_get W1
./out/sip disable sip-work-orders
./out/sip enable sip-work-orders
./out/sip tenant-disable north sip-work-orders
./out/sip tenant-enable north sip-work-orders
./out/sip revoke north work_order:read
./out/sip grant north work_order:read
./out/sip upgrade sip-work-orders 0.1.1
./out/sip rollback
./out/sip remove sip-work-orders preserve
./out/sip remove sip-work-orders purge
```

Mutation commands print `{"ok":true|false,"code":"applied"|error,"revision":N}` and exit 0 when applied or 1 when rejected. `rollback` restores the previous snapshot. Removing a plugin requires the explicit final argument; omitting it returns `data_decision_required`.

## Proof and limitations

Host tests in [app/lifecycle_tests.blood](app/lifecycle_tests.blood) and adapter tests in [state_store/state_tests.blood](state_store/state_tests.blood) cover the empty host, restart restoration, incompatible versions, cycles, missing dependencies, failed upgrade/rollback, permission expansion, grant changes, provider probes, plugin removal, manifest/permission drift and corrupt state. [Python contract tests](tests/contracts.py) exercise the three built binaries and cross-process durable state.

Remaining limits: handlers are still trusted statically linked Blood code with no sandbox, remote transport or dynamic loader. The local file adapter is a single-writer reference without locking, encryption or SQL/RLS storage; `purge` records the operator's data decision but no plugin data store exists yet to delete. Provider probes are in-process function pointers. Production identity, OIDC, database migrations, live upgrade of linked code and tenant row-level security remain planned.
