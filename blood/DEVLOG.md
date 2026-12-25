# SIP Blood development log

[Run the prototype](README.md) · [Roadmap](ROADMAP.md) · [Current status](../docs/PROGRESS.md#blood-prototype)

## 25 December 2026 · SIPcore design decision

We chose Blood for the entire host and native SDK. The test for putting a feature in the core is whether a plugin could reasonably implement it. For example, an order's state transition belongs in the orders plugin. Checking that a revoked caller cannot invoke any handler belongs in the host.

The [decision record](SIPCORE.md) defines the boundary. The [execution plan](PLUGIN-CONTRACT.md) keeps the door open to other languages. The separate empty build, WebAssembly runtime and remote service adapter remain planned. This entry records a design decision and makes no change to the executable.

## 25 December 2026 · First public build

[Commit 769a5b1](https://github.com/jesseakc/sip/commit/769a5b17a0b8e89949499b11ce8ae303051a7786) added a native CLI, two linked plugins and a shared host. The first question was whether a work-order lookup could depend on assets without importing asset code.

The work-order plugin declares `sip-assets` in its [manifest](plugins/orders/plugin.toml). Its only direct package dependency is the [SDK](plugins/orders/package.blood). The host checks that the asset binding is available to the caller before exposing work orders. With only the asset manifest present, the caller can still read assets. A direct work-order call returns `unavailable`.

### What we tested

A fresh clone of the public branch passed `./verify.sh` on Linux x86-64 with Blood 0.0.23 and Clang 19.1.7. The compiler reported zero lint findings.

| Evidence | Result |
| --- | --- |
| [Host tests](app/host_tests.blood) and [manifest tests](manifest/parse_tests.blood) | 18 native tests passed, including stale grants, disabled dependencies, collisions and cycles |
| [Contract tests](tests/contracts.py) | Seven checks passed against the built executable, including all three existing manifests and all 100 work-order status pairs |
| [Migration integrity on GitHub](https://github.com/jesseakc/sip/actions/runs/51820443295) | The separate SQL migration suite passed on the first public commit |

The contract tests compare against source definitions and synthetic records. They do not establish database isolation, live HTTP compatibility or production readiness. The GitHub workflow currently covers SQL migrations. Contributors need to run the Blood verification script locally.

### How much disk did it use?

The executable was 606,008 bytes. The compiler cache occupied about 240 MiB immediately after the first full verification. Tracking the executable alone would miss most of the development footprint.

| Baseline run | Result |
| --- | ---: |
| Extracted Blood toolchain, excluding Clang | 245.2 MiB |
| First verification with empty cache, including package fetch | 42.1 s |
| Repeat verification with warm cache | 1.7 s |
| Blood cache after first verification | 240.1 MiB |
| Blood cache after five changed builds | 244.8 MiB |
| Blood cache after restoring the source and verifying | 245.5 MiB |

The [original measurement notes](MIGRATION.md#disk-and-build-measurements) describe the five edits. To record your own run, start in `blood/` and keep the toolchain and build profile fixed. The following Linux commands record the commit, tool versions, total verification time, executable bytes and cache allocation in KiB.

```sh
git rev-parse HEAD
blood --version
clang --version
time ./verify.sh
stat -c %s out/sip
du -sk "${XDG_CACHE_HOME:-$HOME/.cache}/blood"
```

Use an isolated environment for a cold run and repeat from the same directory for a warm run. Record any custom package cache separately. No shared caches need to be deleted. For a worktree comparison, measure the total across worktrees and count shared cache paths once. This experiment covers a small CLI. A comparable Rust workload has yet to be measured.

### Next experiment

Pass a trace across a process boundary for one permitted and one denied lookup. Verify that the trace links the operations, the codes distinguish outcomes and the events omit lookup keys and record contents. Track the contract in [#74](https://github.com/jesseakc/sip/pull/74), propagation in [#72](https://github.com/jesseakc/sip/pull/72) and plugin conformance in [#73](https://github.com/jesseakc/sip/pull/73).

### Reporting Blood issues

No upstream defect is claimed by this baseline. For a suspected compiler or library problem, follow the [reproduction guide](README.md#verify-and-report-compiler-issues). Future entries should link the tested SIP commit, list the toolchain and commands, and distinguish a local observation from a confirmed upstream issue or fix.
