# SIP plugin architecture

The Blood CLI and the web application both read TOML. They use different code to register and run features.

| Question | Blood CLI | Rust and Next.js application |
| --- | --- | --- |
| Where are plugins? | [blood/plugins](../../blood/plugins/) | [plugins](../../plugins/) |
| How are they registered? | The app links handlers and reads two manifests at runtime. | The Rust registry scans a directory and separately registers the core UI. |
| What can I call? | The host exposes eligible, compiled lookups for the fixture actor. | The web API exposes plugin metadata and navigation. The backend registers routes separately. |
| How do I get started? | [Add a trusted read plugin](../../blood/README.md#add-a-trusted-read-plugin) | [UI plugin guide](ui-plugins.md) and [examples](examples.md) |

## Blood plugin lifecycle

These steps describe the native CLI. The [plugin contract plan](../../blood/PLUGIN-CONTRACT.md) covers isolation, remote services, lifecycle transitions and conformance tests. A plugin's role (UI, functional or hybrid) and its execution model are independent choices.

1. The [app](../../blood/app/main.blood) registers a trusted SDK binding with a file path. Adding code requires rebuilding the binary.
2. The reader checks the [shared manifest fields](manifest-reference.md#blood-manifest-subset). Missing or incompatible metadata leaves the binding unavailable.
3. The [host](../../blood/kernel/lib.blood) requires a current fixture session, matching organization, installation and tenant selections, a healthy binding and all required permissions. Duplicate IDs or capability names disqualify the conflicting bindings.
4. The host admits plugins whose dependencies are already available. It repeats until the eligible set stops growing. Missing and cyclic dependencies remain unavailable.
5. Discovery lists eligible capabilities. Invocation repeats the checks before calling a handler. The host passes the organization from the session to the lookup.

A manifest can describe a capability without providing an implementation. For example, `inspect` can read the Migration Studio manifest. This does not give the CLI the ability to import records.

## Web application plugin types

| Type | Role | Example |
| --- | --- | --- |
| `ui` | Navigation, pages and UI contributions | [SIP Core UI](../../plugins/sip-core-ui/plugin.toml) and [Test Bench](../../plugins/sip-test-bench/plugin.toml) |
| `functional` | Declared backend capabilities that need a separately implemented handler | A custom integration |
| `hybrid` | UI and backend declarations together | [Migration Studio](../../plugins/sip-migration-studio/plugin.toml) |

## Lifecycle

The [Rust API startup code](../../crates/sip-api/src/main.rs) reads `SIP_PLUGIN_DIR`, defaulting to `plugins/`. When the plugin system is enabled, the registry looks for a `plugin.toml` in each child directory. It then loads `plugins/sip-core-ui/plugin.toml` separately, with fallback navigation if that file is missing. Disabling the plugin system also selects fallback navigation.

The [registry](../../crates/sip-plugins/src/registry.rs) initializes enablement from `enabled_by_default`. Its validation and enable-list helpers are separate from the startup path. The API does not currently apply `SIP_ENABLED_PLUGINS`. Keep secrets out of manifests and enforce access on each backend route. Hiding a navigation item alone cannot restrict direct calls.

The UI reads `GET /api/v1/ui/navigation` for sidebar entries. The [discovery routes](../../crates/sip-api/src/routes/plugins.rs) expose metadata. Adding a manifest does not install executable code or create a new API route.

## Directory Structure

Place web plugin manifests at `plugins/<plugin-id>/plugin.toml`. See [plugin hosting](../plugin-hosting.md) for UI bundles. Blood packages instead live under `blood/plugins/<package>/` and can have a package name distinct from the plugin ID.

## Reference

- [Manifest fields](manifest-reference.md)
- [Discovery endpoints](api-reference.md)
- [Extension points](extension-points.md)
- [UI examples](examples.md)
- [Blood host tests](../../blood/app/host_tests.blood)
