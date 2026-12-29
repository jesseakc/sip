# SIP in Blood

[Development log](DEVLOG.md) · [Build verification](VERIFICATION.md) · [Event contract](EVENTS.md) · [Current runtime](../docs/architecture.md#blood-runtime) · [Roadmap](ROADMAP.md) · [PR register](MIGRATION.md#pr-register)

The [SIPcore decision](SIPCORE.md) puts the host and native SDK entirely in Blood. See the [plugin contract plan](PLUGIN-CONTRACT.md) for execution models and [contributor guidance](AGENTS.md) for the rule on adding features to the core.

This native CLI demonstrates a plugin host with four read-only service operations: assets, locations, parts and work orders. The same record IDs exist in two synthetic organizations. Changing the organization changes the result.

**Use synthetic data only.** Anyone running this CLI can select either fixture. It has no login, database, HTTP server, UI, dynamic loader or write path. The [web application](../QUICKSTART.md) runs separately.

## Build on Linux

Use [Blood 0.0.23](https://github.com/anomalyco/blood/releases/tag/v0.0.23), Clang 16 or newer with a working linker, Git and Python 3.11 or newer. Put `blood`, `clang` and `python3` on your `PATH`. The [workspace](workspace.blood) pins the compiler. The first run fetches the [locked TOML package](package.lock) from GitHub. On a clean Linux runner, [scripts/install-blood.sh](scripts/install-blood.sh) downloads that exact release and verifies its SHA-256 digest before adding it to `PATH`.

For a fresh checkout, run the following commands. If you already have this branch, run `./blood/verify.sh` from the repository root (or `./verify.sh` from `blood/`).

```sh
git clone --branch blood/plugin-foundation --single-branch https://github.com/jesseakc/sip.git sip-blood
cd sip-blood/blood
./verify.sh
```

The [verification script](verify.sh) checks the pinned toolchain, verifies `package.lock` with `pkg fetch`/`pkg update --dry-run` and leaves it unchanged, runs `--frozen` type/ownership checks, lint, native tests and the build, then runs [Python contract tests](tests/contracts.py), manifest and permission negative gates, reproducible build identity/artifact verification and a local-state backup/restore rehearsal. Keep the full checkout: those tests read the existing web plugin manifests, the four service plugin manifests and the Rust work-order source, but need neither a Rust build nor running services. See [build verification](VERIFICATION.md) for the clean runner, negative gates, build identity and recovery steps. The [Blood workflow](../.github/workflows/blood-verify.yml) runs this on a clean Linux runner without service credentials; SQL migrations and secret checks remain separate.

## Try the demo

Run from `blood/` so the CLI can find `plugins/assets/plugin.toml`, `plugins/locations/plugin.toml`, `plugins/parts/plugin.toml` and `plugins/orders/plugin.toml`.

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
| `list` returns `[]` | Check the working directory, plugin manifests and selected session. Every demo plugin reads its matching manifest, and work orders also require the asset binding. |
| Only `sip_assets_get` appears | Check the work-order, location and part manifests against their compiled descriptors. |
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
| [sdk](sdk/contract.blood) | Descriptor, lookup signature, plugin telemetry/health/error contracts, trace parser and conformance harness | Standard library only |
| [kernel](kernel/lib.blood) | Session and policy checks, dependency resolution, discovery, dispatch, event format, audit obligations and clock classification | sdk |
| [collector](collector/lib.blood) | Replaceable bounded operational telemetry buffer, retention, consent and exporter adapter boundary | sdk, kernel |
| [audit_store](audit_store/lib.blood) | Replaceable durable local security audit chain adapter | sdk, kernel, filesystem (.Fs) |
| [manifest](manifest/parse.blood) | Reading the shared fields in TOML | sdk, pinned toml |
| [plugins/assets](plugins/assets/lib.blood) | Synthetic asset lookup | sdk |
| [plugins/locations](plugins/locations/lib.blood) | Synthetic location lookup with the API `data` envelope | sdk |
| [plugins/parts](plugins/parts/lib.blood) | Synthetic part lookup with the API `data` envelope | sdk |
| [plugins/orders](plugins/orders/lib.blood) | Synthetic order lookup, status encoding and transitions | sdk |
| [app](app/main.blood) | Registration, files, clocks, trace IDs, fixture selection and optional demo composition | All workspace packages |

All four plugins declare `enabled_by_default = false`. The demo explicitly selects all four in the installation and tenant policies, and grants `asset:read`, `part:read` and `work_order:read`. The host checks that each parsed descriptor matches its compiled binding. Simply changing `false` to `true` breaks that match. A work-order read also requires the asset plugin and its permission. The kernel recomputes availability on each call.

Handlers are trusted code linked into one binary. Changing code requires a rebuild. The SDK, kernel and plugins declare empty host capability lists, but in-process code has no sandbox. Keep third-party executables outside this process.

## Add a trusted read plugin

1. Create `blood/plugins/<package>/package.blood` using [assets](plugins/assets/package.blood) as the example. Use a unique package name, `caps: []` and only `sdk` as a direct dependency. The workspace includes `plugins/*`.
2. Add a [manifest](plugins/assets/plugin.toml) with a unique ID, one capability and at least one permission. Set `plugin_type = "functional"`, `sip_version = "0.1.0"` and `enabled_by_default = false`.
3. Export a binding with the same descriptor and a lookup that receives the host-selected organization and record key. Encode typed results as JSON. Return `.None` when the record does not exist in that organization. Supply `telemetry: .Some(...)` with version 1 health, errors, log, metric, trace and separate audit hooks as described in [SDK.md](SDK.md); without it the kernel refuses dispatch.
4. Add the package to [app/package.blood](app/package.blood). Register the binding and file path in `demo()`, update the installation and tenant selections, and grant the fixture actor the needed permission in [app/main.blood](app/main.blood). Keep domain rules out of the kernel.
5. Extend the [host tests](app/host_tests.blood) and [CLI checks](tests/contracts.py). Run `sdk.check_conformance` on the binding, test both a permitted call and a denied direct call after discovery, update any affected expected catalogs and run `./verify.sh`.

## Verify and report compiler issues

Keep the pinned build reproducible. Try upgrades on a separate branch. Record the compiler version and store vintage, OS, architecture, Clang version, exact command, expected and actual output, and whether the issue repeats with a fresh cache. Reduce the example to a synthetic package, check [existing Blood issues](https://github.com/anomalyco/blood/issues) and keep a regression test. Remove credentials, customer records, environment dumps and private paths from public examples.

The [development log](DEVLOG.md) records baseline measurements and the next experiments. The repository's [license](../LICENSE) applies.
