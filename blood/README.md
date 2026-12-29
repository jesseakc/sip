# SIP in Blood

[Development log](DEVLOG.md) · [Event contract](EVENTS.md) · [Identity boundaries](IDENTITY.md) · [Current runtime](../docs/architecture.md#blood-runtime) · [Roadmap](ROADMAP.md) · [PR register](MIGRATION.md#pr-register)

The [SIPcore decision](SIPCORE.md) puts the host and native SDK entirely in Blood. See the [plugin contract plan](PLUGIN-CONTRACT.md) for execution models and [contributor guidance](AGENTS.md) for the rule on adding features to the core.

This native CLI demonstrates a plugin host with two read-only operations. The same record IDs exist in two synthetic organizations. Changing the organization changes the result. A replaceable [local identity/session adapter](IDENTITY.md) additionally proves active account/membership, roles, session epochs, token purpose, logout and tenant boundaries across dispatch, direct, cached and background-job paths.

**Use synthetic data only.** Anyone running this CLI can select either legacy fixture, and the authenticated `access` command uses synthetic local tokens. It has no production login, database, HTTP server, UI, dynamic loader or write path. The [web application](../QUICKSTART.md) runs separately.

## Build on Linux

Use [Blood 0.0.23](https://github.com/anomalyco/blood/releases/tag/v0.0.23), Clang 16 or newer with a working linker, Git and Python 3.11 or newer. Put `blood`, `clang` and `python3` on your `PATH`. The [workspace](workspace.blood) pins the compiler. The first run fetches the [locked TOML package](package.lock) from GitHub.

For a fresh checkout, run the following commands. If you already have this branch, start in its `blood/` directory and run `./verify.sh`.

```sh
git clone --branch blood/plugin-foundation --single-branch https://github.com/jesseakc/sip.git sip-blood
cd sip-blood/blood
./verify.sh
```

The [verification script](verify.sh) fetches dependencies, checks types and ownership, runs lint and native tests, builds `out/sip` and runs [Python contract tests](tests/contracts.py). Keep the full checkout. Those tests read three existing plugin manifests and the Rust work-order source. They require neither a Rust build nor running services.

## Try the demo

Run from `blood/` so the CLI can find `plugins/assets/plugin.toml` and `plugins/orders/plugin.toml`.

```sh
./out/sip list north
./out/sip get north sip_assets_get A1
./out/sip get north sip_work_orders_get W1
./out/sip get south sip_work_orders_get W1
```

Each command prints one JSON result to standard output. The four expected lines are shown in order.

```jsonl
["sip_assets_get","sip_work_orders_get"]
{"id":"A1","name":"North pump"}
{"data":{"id":"W1","asset_id":"A1","status":"IN_PROGRESS"}}
{"data":{"id":"W1","asset_id":"A1","status":"ON_HOLD"}}
```

Each lookup also emits a [diagnostic event](kernel/telemetry.blood) on standard error. Trace IDs, timestamps and durations vary. The local CLI is an untrusted caller boundary and always emits only the coarse public code (`ok` or `unavailable`); detailed policy reasons require a host-owned trusted diagnostic sink and authorization, not an environment variable, header or request parameter. Asset details are flat. Work orders retain the `data` wrapper from the existing API. Both responses include only a subset of the web application's fields. The synthetic test-only `SIP_DEMO_SESSION` and `SIP_DEMO_TRACE` controls can only narrow access or suppress trace creation; see [the event contract](EVENTS.md).

| Symptom | What to check |
| --- | --- |
| `list` returns `[]` | Check the working directory and asset manifest first. Both lookups depend on the asset binding. |
| Only `sip_assets_get` appears | Check the work-order manifest against [its compiled descriptor](plugins/orders/lib.blood). |
| `get` exits 1 with `unavailable` | The host withheld the operation or found no record. The public event deliberately does not distinguish denial, stale session, missing data or disabled dependency. Check the capability name, policies, permissions, dependencies and manifest; trusted host diagnostics require an authorized host-owned sink. |
| Exit 2 | Check command arguments, the `north` or `south` fixture name, or the file passed to `inspect`. |

Local tools and diagnostics help check compatibility and operations.

```sh
./out/sip inspect ../plugins/sip-migration-studio/plugin.toml
./out/sip transitions
./out/sip clock
./out/sip conform
./out/sip identity-demo
./out/sip access north-admin-access sip_assets_get A1
./out/sip access south-admin-access sip_assets_get A1
./out/sip collector-stress
./out/sip audit-demo /tmp/sip-audit-demo
SIP_SYNTHETIC_REFERENCE_TIME=2026-12-26T18:00:00Z ./out/sip clock
TRACEPARENT=00-0123456789abcdef0123456789abcdef-1111111111111111-01 \
  ./out/sip get north sip_assets_get A1
```

Use `inspect` only on trusted local manifests. It reads [eight fields](../docs/plugins/manifest-reference.md#blood-manifest-subset) without activating the plugin or validating the entire web manifest. The transition command prints all 100 ordered pairs for the ten work-order states, 18 of which are allowed. The [tracing guide](TRACING.md) describes parent/child context propagation and the explicitly synthetic clock-offset report; the [SDK guide](SDK.md) describes plugin telemetry hooks, runtime readiness enforcement and conformance checks; the [identity guide](IDENTITY.md) describes active membership, roles, epoch, token purpose, logout/revocation, origin/trusted-proxy/bootstrap assumptions and tenant-scoped cache/job paths; the [collector guide](COLLECTOR.md) describes bounded in-memory collection, consent, retention and the synthetic stress command; the [audit guide](AUDIT.md) describes fail-closed mutation obligations, stable IDs, hash-chained durable audit records and tenant-scoped access/export.

## How a plugin fits

| Package | Owns | Direct dependencies |
| --- | --- | --- |
| [sdk](sdk/contract.blood) | Descriptor, lookup signature, plugin telemetry/health/error contracts, trace parser and conformance harness | Standard library only |
| [kernel](kernel/lib.blood) | Session and policy checks, dependency resolution, discovery, dispatch, event format, audit obligations and clock classification | sdk |
| [collector](collector/lib.blood) | Replaceable bounded operational telemetry buffer, retention, consent and exporter adapter boundary | sdk, kernel |
| [audit_store](audit_store/lib.blood) | Replaceable durable local security audit chain adapter | sdk, kernel, filesystem (.Fs) |
| [identity](identity/lib.blood) | Replaceable local identity/session adapter: accounts, memberships, RBAC roles, epochs, token purpose, logout/revocation, origin/proxy/bootstrap boundaries and guarded dispatch/direct/cache/job paths | sdk, kernel |
| [manifest](manifest/parse.blood) | Reading the shared fields in TOML | sdk, pinned toml |
| [plugins/assets](plugins/assets/lib.blood) | Synthetic asset lookup | sdk |
| [plugins/orders](plugins/orders/lib.blood) | Synthetic order lookup, status encoding and transitions | sdk |
| [app](app/main.blood) | Registration, files, clocks, trace IDs, identity fixture composition and legacy fixture selection | All workspace packages |

The two plugins declare `enabled_by_default = false`. The demo explicitly selects both in the installation and tenant policies. The host checks that each parsed descriptor matches its compiled binding. Simply changing `false` to `true` breaks that match. A work-order read also requires the asset plugin and its permission. The kernel recomputes availability on each call.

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
