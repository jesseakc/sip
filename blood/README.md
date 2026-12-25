# SIP Blood starter

A native, read-only command-line prototype for two synthetic organizations. It runs independently of Cargo, Node, PostgreSQL and the existing SIP service. It does not authenticate people, serve HTTP, run third-party code or write customer data. The tenant selector is a fixture switch, never an authorization mechanism.

See [the migration review](MIGRATION.md) for the code baseline, the disposition of all 106 PRs and the rollout plan. The repository's [license](../LICENSE) applies.

## Build on Linux

Use [Blood 0.0.23](https://github.com/anomalyco/blood/releases/tag/v0.0.23), Clang 16 or newer with a working linker, Git and Python 3.11 or newer. The pinned toolchain and package lock must match. The first fetch needs access to the official Blood repository for the TOML dependency. Python is used only for independent contract tests.

From the SIP repository root run the following commands.

```sh
cd blood
./verify.sh
./out/sip inspect ../plugins/sip-migration-studio/plugin.toml
./out/sip list north
./out/sip get north sip_assets_get A1
./out/sip get north sip_work_orders_get W1
./out/sip get south sip_work_orders_get W1
```

Run the binary from this directory. The relative manifest paths are intentional. Running elsewhere without the plugin files yields an empty catalog. The north order is IN_PROGRESS and the south order is ON_HOLD. The reads are minimal projections. Asset details are flat and order details use a data envelope. The same local keys identify different records in each fixture. Results go to stdout. A versioned diagnostic event goes to stderr on each lookup. Missing or inaccessible reads exit 1, invalid command or inspection input exits 2.

`inspect` is a local operator tool for trusted files. It prints just the eight discovery fields covered by the adapter. It neither validates a full legacy manifest nor enables anything. Do not expose it as a public endpoint. `transitions` emits the 100 state pairs used by the independent test against the Rust reference.

## How a plugin fits

| Package | Owns | Permitted dependencies |
| --- | --- | --- |
| sdk | Descriptor and lookup signature | Blood standard library |
| kernel | Installation and tenant policy, dependency resolution, discovery, dispatch, event format | sdk |
| manifest | Projection from existing TOML | sdk, pinned toml |
| plugins/assets | A synthetic asset lookup | sdk |
| plugins/orders | A synthetic order lookup, status encoding and transitions | sdk |
| app | Composition, local files, time, trace IDs, CLI and fixture selection | All five packages |

The host and plugin packages declare empty Blood host capability lists. The CLI gets the limited host services it uses. These compiler settings narrow dependencies. In-process packages are trusted code and do not provide a security sandbox. No module name, code path, URL or command is executed from TOML.

### Add a trusted read plugin

1. Create a package under `plugins/` with a unique name, `caps: []` and only `sdk` as a direct dependency. The workspace includes that directory automatically.
2. Add a disabled-by-default `plugin.toml` with one capability and at least one permission. Pin the version and the current SIP contract version. Use stable IDs for required dependencies.
3. Export a binding that pins the expected metadata and an organization-scoped lookup function. Avoid raw JSON string interpolation. Use the standard JSON encoder on a typed record.
4. Add the package to `app/package.blood` and wire the binding and manifest path in the composition root. Explicitly allow the plugin for the demo installation and selected tenant. Grant the test actor the required permission. Leave the kernel and sibling packages unchanged.
5. Verify the plugin with and without dependencies, health, permissions and tenant access. Test direct invocation after discovery has gone stale. Re-run `./verify.sh` and add a parity test for any legacy behavior.

Changing a linked implementation requires a rebuild. A missing or incompatible optional manifest disables that binding without breaking independent features. Policy is recalculated on each call using in-memory values. The demo authorizes exact permission names and requires access to dependencies too. It does not expand the Rust administrator wildcard. There is no durable enablement, automatic remote loading, wildcard admin, dynamic package installation or real session verification.

### Verify and report compiler issues

Keep the pinned release working. Test an upgrade on a separate branch with a fresh package lock. Record Blood version and store vintage, OS, architecture, Clang version, exact command, expected result, actual result, first failing revision and whether a fresh cache reproduces it. Reduce to one small synthetic package, remove application data and rerun. Check existing upstream issues before proposing a report. Retain a local regression test. Publish only after review, with no environment dumps, customer data or service credentials.

To measure storage, record the binary size and both the workspace and global Blood cache before and after the same build sequence. On this Linux run, Blood stored the bulk of the data under `~/.cache/blood/v1/ws/`. Inspect `blood cache prune --dry-run` before considering removal. Do not equate executable size with total disk usage.
