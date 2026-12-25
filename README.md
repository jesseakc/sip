# SIP

**Service Intelligence Platform** helps teams track physical equipment, parts, work orders and service history.

## SIP in Blood

We’re building the next version of SIP in public on [`blood/plugin-foundation`](https://github.com/jesseakc/sip/tree/blood/plugin-foundation). The first working prototype is a native, read-only CLI. Assets and work orders live in separate plugins. The host checks permissions and dependencies when listing capabilities and again when calling them.

**SIPcore will be written entirely in Blood.** The design keeps business features in removable plugins and allows third-party services to use other languages. The CLI currently runs trusted, linked Blood handlers. WebAssembly and remote execution are planned.

Try the same work order in two synthetic organizations. The north record is `IN_PROGRESS` and the south record is `ON_HOLD`. No database, Docker installation or account is needed for this demo.

With [Blood 0.0.23](https://github.com/anomalyco/blood/releases/tag/v0.0.23), Clang 16+, Git and Python 3.11+ available on Linux, run these commands in a fresh directory.

```sh
git clone --branch blood/plugin-foundation --single-branch https://github.com/jesseakc/sip.git sip-blood
cd sip-blood/blood
./verify.sh
./out/sip list north
./out/sip get north sip_work_orders_get W1
./out/sip get south sip_work_orders_get W1
```

The CLI reads local fixtures. It has no login, HTTP server, persistent storage or write path. Keep customer data and credentials out of the demo.

| To do this | Start here |
| --- | --- |
| Build the CLI and check expected output | [Blood quick start](blood/README.md) |
| See what belongs in the host and what stays replaceable | [SIPcore architecture decision](blood/SIPCORE.md) |
| Compare native, WebAssembly and remote plugins | [Plugin contract plan](blood/PLUGIN-CONTRACT.md) |
| Follow the delivery milestones and acceptance tests | [Engineering roadmap](blood/ROADMAP.md) |
| Prepare a contribution | [Contributor and PR Worker guidance](blood/AGENTS.md) |
| Add a trusted, statically linked plugin | [Plugin walkthrough](blood/README.md#add-a-trusted-read-plugin) |
| Follow test results, disk usage and open questions | [Development log](blood/DEVLOG.md) |
| Find the next engineering milestone | [Progress tracker](docs/PROGRESS.md#blood-prototype) |
| Look up a proposal from the 106-PR review | [Migration register](blood/MIGRATION.md#pr-register) |

## Run the web application

The existing Rust API, Next.js frontend and PostgreSQL database remain available on [`main`](https://github.com/jesseakc/sip/tree/main). Use that stack for the browser interface, scheduling, inspections, Migration Studio and optional AI features.

Follow the [web application quick start](QUICKSTART.md) to run Docker Compose, create the first administrator and import data. Fresh installations start empty and AI is disabled by default.

## Documentation

- [Documentation home](docs/README.md)
- [Architecture and runtime boundaries](docs/architecture.md)
- [Web API specification](docs/openapi.yaml)
- [Plugin development](docs/plugins/overview.md)
- [Development and checks](docs/development.md)
- [Product vision](docs/product-vision.md)

## License

[GNU Affero General Public License v3.0](LICENSE)
