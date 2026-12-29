# Blood build verification and recovery rehearsal

[Run the prototype](README.md) · [Roadmap](ROADMAP.md) · [Development log](DEVLOG.md) · [Contributor checklist](AGENTS.md)

This page defines the reproducible Blood build checks for roadmap section 2
([#57](https://github.com/jesseakc/sip/pull/57)) and the prototype-scale
deployment/recovery pieces from [#29](https://github.com/jesseakc/sip/pull/29),
[#40](https://github.com/jesseakc/sip/pull/40) and
[#41](https://github.com/jesseakc/sip/pull/41).

The Blood checks are independent of the SQL migration suite
([migration-integrity.yml](../.github/workflows/migration-integrity.yml)) and
of secret scanning. They run on a clean Linux runner with `permissions:
contents: read`, no repository secrets and no database/object-storage/cloud
service credentials. The workflow is
[blood-verify.yml](../.github/workflows/blood-verify.yml).

## Pinned toolchain and lockfile

- [workspace.blood](workspace.blood) pins Blood `0.0.23`.
- [package.lock](package.lock) locks `toml` `0.1.0` at tag `v0.0.23`, commit
  `f3fc22cb0beab5bef698feaf274a7d472deb61af`, hash
  `blake3:8544f6e7adf1b4ea304352f605ac062907ce7dd3cbe77fc09ad2acaf732c179c`.
- [scripts/install-blood.sh](scripts/install-blood.sh) installs that exact
  release from its fixed GitHub release URL and verifies the SHA-256 digest
  before extraction:
  - `blood-0.0.23-linux-x86_64.tar.gz`: `22bc7b4896607dfc0d69dab91db54416b94367b81646e77d12054f682866ec9a`
  - `blood-0.0.23-linux-arm64.tar.gz`: `d91624e00ac7560d213b17b6e0e44bd147710971a15a4fbd6985bf6efb506d7e`
  It refuses to install if `workspace.blood` pins a different version, rejects
  absolute/traversal/non-regular archive entries, smoke-tests the staged
  `blood --version`, and adds the toolchain directory to `GITHUB_PATH` on
  Actions.
- [verify.sh](verify.sh) checks that `blood --version` matches the
  `workspace.blood` pin, runs `blood pkg fetch`, requires
  `blood pkg update --dry-run --json` to report no pending change, hashes
  `package.lock` before and after verification, and uses `--frozen` for lint,
  native tests and the build.

### Clean runner steps

On Ubuntu with Clang 16 or newer, Python 3.11 or newer, Git and network access
only to the fixed Blood release/package commit:

```sh
./blood/scripts/install-blood.sh
export PATH="${RUNNER_TEMP:-/tmp}/blood-toolchain/v0.0.23:$PATH"  # if not using GITHUB_PATH
./blood/verify.sh
cat blood/out/build-identity.json
python3 blood/tests/build_checks.py verify-artifact \
  --identity blood/out/build-identity.json --binary blood/out/sip
```

Local development can use an already installed Blood 0.0.23 on `PATH`; the
first line of `verify.sh` fails if another version is resolved. No Rust build,
Node.js, database, collector endpoint, cloud account or credential is needed.

## Negative gates

`verify.sh` runs [tests/build_checks.py](tests/build_checks.py):

- `manifests` parses every shipped `plugins/*/plugin.toml` with Python TOML,
  compares it with `out/sip inspect`, and runs discovery plus fixture reads to
  prove each manifest matches its compiled binding. A missing manifest for a
  plugin package, malformed TOML, invalid field or drift in permission,
  capability or enablement fails verification.
- `negative-manifest` copies the shipped manifests to temporary roots and
  proves the gate rejects malformed TOML, permission drift, enablement drift,
  capability drift, a missing required field and a missing plugin manifest.
  Each case must make the manifest gate exit non-zero.
- `negative-permission` copies the Blood workspace, makes
  `kernel.includes` accept missing grants, and runs the targeted native test
  `revoked permission and denied dependency both fail closed`. The test must be
  picked and fail (`picked=1 passed=0 failed=1`) and the command must exit
  non-zero. The working tree is never modified.

Existing [contract tests](tests/contracts.py) remain part of the same script
and cover the positive reads, direct denial after discovery, indistinguishable
public refusals, redaction, tracing, collector bounds and durable audit
tampering failures.

## Build identity and artifact verification

`tests/build_checks.py build-identity` writes `out/build-identity.json`
(ignored by Git) and performs a second `blood --frozen build` to a temporary
path, requiring the rebuilt binary to be byte-identical. The record contains:

| Section | Contents |
| --- | --- |
| `artifact` | relative artifact path, byte size and SHA-256 of `out/sip` |
| `toolchain` | workspace pin, exact `blood --version`, compiler commit, Clang version, architecture |
| `lockfile` | `package.lock` SHA-256 and parsed locked dependency commit/ref/hash |
| `source` | deterministic SHA-256 over Blood source, workspace and lockfile, plus Git revision/dirty flag when available |
| `build` | exact frozen build command and the reproducible rebuild hash/size |

`verify-artifact` recomputes the artifact, lockfile, source and toolchain
identity and fails if any recorded value drifts or if the rebuild was not
byte-identical. The artifact path is recorded relative to `blood/` and the
build output path is not embedded, so the same source, lockfile and toolchain
produce the same recorded identity on a clean cache. Upgrading Blood requires
a deliberate update to `workspace.blood`, `install-blood.sh` digests and
`package.lock` on a separate branch.

## Backup, clean-room restore and isolation rehearsal

[scripts/recovery_rehearsal.py](scripts/recovery_rehearsal.py) operates on the
Blood prototype's synthetic local state artifacts:

- `audit/audit-tenant-1.jsonl`: hash-chained durable audit records created by
  `out/sip audit-demo DIR` (two records in the rehearsal).
- `collector/collector-fixture.json`: normalized bounded-collector stress
  bounds. The collector itself is intentionally in-memory only; this fixture is
  its deployment configuration/observation artifact, not a claim of durable
  spool support.
- `plugins/*/plugin.toml` and `selection.json`: shipped plugin manifests and
  the synthetic [selection fixture](tests/fixtures/selection.json) describing
  installation enablement and per-tenant discovery/read expectations.

Operator commands:

```sh
python3 blood/scripts/recovery_rehearsal.py --binary blood/out/sip
python3 blood/scripts/recovery_rehearsal.py backup SOURCE_DIR backup.tar.gz
python3 blood/scripts/recovery_rehearsal.py restore backup.tar.gz EMPTY_TARGET
```

`rehearse` is the default and runs locally and in CI:

1. Creates fresh synthetic audit, collector and selection state and verifies
   the fixture against the CLI.
2. Writes a deterministic tar.gz: sorted entries, zero mtimes, normalized
   ownership/permissions, a JSON manifest with SHA-256 and byte size for every
   artifact. Backing up the same state twice must yield identical bytes.
3. Restores into an empty clean-room target, verifying every path, size and
   digest in memory before writing. Restore rejects non-empty targets,
   tampered archives, symlinks, duplicates and parent traversal entries.
4. Deletes the source before running restored processes, proving the restored
   target does not depend on the original path. It checks that no restored
   text file embeds the source path.
5. Restarts audit against the restored directory (a fresh process appends a
   third record to the existing chain), verifies tamper detection remains
   fail-closed on a copy, and confirms only `audit-tenant-1.jsonl` exists (no
   unselected tenant file is created).
6. Re-runs collector stress and checks the restored fixture still matches the
   bounded accounting invariants.
7. Runs restored selection/manifests from the clean target: north and south
   keep distinct reads, denied/partial/stale/inactive/foreign/unknown session
   modes fail closed, and a direct call after discovery returns no data.

### Remaining deployment limits

- This rehearses Blood prototype local artifacts only. It does not back up or
  restore the Rust/PostgreSQL application, object storage, provider
  configuration or production deployments. SQL migration recovery remains
  [migration-recovery.md](../docs/deployment/migration-recovery.md) and the
  separate migration workflow.
- The collector has no durable spool; selection data is still a synthetic
  fixture compiled into the demo rather than a durable installation/tenant
  store (roadmap items [#64](https://github.com/jesseakc/sip/pull/64) and
  [#100](https://github.com/jesseakc/sip/pull/100)).
- The audit adapter is single-writer local storage and the CLI exposes only
  tenant reference 1 for `audit-demo`; multi-tenant restore and cross-tenant
  audit access are covered by native tests, not by a multi-tenant CLI fixture.
- No claim is made for isolated staging/production deployment, plugin upgrade
  compatibility or multi-writer recovery.
- The Workflow pins the Blood release archive and lockfile by digest. The
  Ubuntu runner's Clang package is verified as version 16+ and recorded in
  build identity, but is not independently SHA-256 pinned.
