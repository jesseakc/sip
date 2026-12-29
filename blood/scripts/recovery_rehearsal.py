#!/usr/bin/env python3
"""Backup, clean-room restore and isolation rehearsal for Blood local state.

The prototype's durable local state is limited and synthetic:
  * audit/audit-tenant-1.jsonl  - hash-chained durable audit log (CLI audit-demo)
  * collector/collector-fixture.json - normalized bounded-collector bounds
    (the collector itself is intentionally in-memory only)
  * plugins/*/plugin.toml + selection.json - plugin manifests and the synthetic
    installation/tenant selection fixture

The archive is a deterministic tar.gz with a checksummed manifest. Restore
requires an empty target, verifies every path, size and digest before writing,
and never follows symlinks. `rehearse` (the default) generates fresh synthetic
state, backs it up twice to prove deterministic output, restores to a clean
target, deletes the source, and repeats audit restart/tamper, collector and
tenant permission-denial checks against the restored copy.
"""
import argparse
import gzip
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_BINARY = ROOT / "out/sip"
DEFAULT_SELECTION = ROOT / "tests/fixtures/selection.json"
ARCHIVE_TOP_LEVEL = {"audit", "collector", "plugins", "selection.json"}
MAX_ARCHIVE_BYTES = 8 * 1024 * 1024
CONTROLLED_ENV = (
    "SIP_DEMO_SESSION", "SIP_DEMO_TRACE", "SIP_DIAGNOSTICS", "TRACEPARENT",
    "SIP_REFERENCE_TIME", "SIP_SYNTHETIC_REFERENCE_TIME",
    "SIP_CLOCK_DEGRADED_MS", "SIP_CLOCK_SKEWED_MS",
)


class RehearsalError(AssertionError):
    pass


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def cli_env(extra=None):
    keep = {"PATH", "HOME", "USER", "LOGNAME", "TMPDIR", "TEMP", "TMP", "LANG", "LC_ALL"}
    env = {key: value for key, value in os.environ.items() if key in keep}
    for key in CONTROLLED_ENV:
        env.pop(key, None)
    if extra:
        env.update(extra)
    return env


def run_cli(binary, args, cwd, expect=0, env=None):
    merged = cli_env(env)
    p = subprocess.run(
        [str(binary), *args], cwd=str(cwd), capture_output=True, text=True,
        timeout=30, env=merged,
    )
    if p.returncode != expect:
        raise RehearsalError(
            f"CLI {args} exited {p.returncode}, expected {expect}\n"
            f"stdout={p.stdout!r}\nstderr={p.stderr!r}"
        )
    return p


def parse_event(stderr):
    lines = stderr.splitlines()
    if len(lines) != 1:
        raise RehearsalError(f"expected one diagnostic event, got {lines!r}")
    try:
        return json.loads(lines[0])
    except json.JSONDecodeError as exc:
        raise RehearsalError(f"diagnostic event is not JSON: {lines[0]!r}") from exc


def verify_selection(root, binary, fixture):
    plugins = root / "plugins"
    manifests = sorted(plugins.glob("*/plugin.toml"))
    if not manifests:
        raise RehearsalError(f"no plugin manifests under {plugins}")
    manifest_ids = []
    capabilities = set()
    for manifest in manifests:
        inspected = run_cli(binary, ["inspect", manifest], root)
        descriptor = json.loads(inspected.stdout)
        manifest_ids.append(descriptor["id"])
        capabilities.update(descriptor["capabilities"])
    if sorted(manifest_ids) != sorted(fixture["enabled_plugins"]):
        raise RehearsalError(
            f"restored selection plugins {sorted(manifest_ids)} do not match "
            f"fixture {sorted(fixture['enabled_plugins'])}"
        )

    for organization, expected in fixture["tenants"].items():
        listed = run_cli(binary, ["list", organization], root)
        if json.loads(listed.stdout) != expected["capabilities"]:
            raise RehearsalError(
                f"{organization} discovery {listed.stdout.strip()} did not match selection fixture"
            )
        asset = run_cli(binary, ["get", organization, "sip_assets_get", "A1"], root)
        if json.loads(asset.stdout) != expected["asset"]:
            raise RehearsalError(f"{organization} asset read did not match selection fixture")
        order = run_cli(binary, ["get", organization, "sip_work_orders_get", "W1"], root)
        if json.loads(order.stdout).get("data") != expected["order"]:
            raise RehearsalError(f"{organization} work-order read did not match selection fixture")

    # Discovery followed by a denied direct call must never return data.
    north_caps = fixture["tenants"]["north"]["capabilities"]
    if json.loads(run_cli(binary, ["list", "north"], root).stdout) != north_caps:
        raise RehearsalError("pre-denial discovery did not return north capabilities")
    for mode, expected_caps in fixture["sessions"].items():
        listed = run_cli(binary, ["list", "north"], root, env={"SIP_DEMO_SESSION": mode})
        if json.loads(listed.stdout) != expected_caps:
            raise RehearsalError(f"session mode {mode!r} leaked capabilities")
        if mode == "partial":
            continue
        denied = run_cli(
            binary, ["get", "north", "sip_assets_get", "A1"], root,
            expect=1, env={"SIP_DEMO_SESSION": mode},
        )
        if denied.stdout != "":
            raise RehearsalError(f"session mode {mode!r} returned data on direct denial")
        event = parse_event(denied.stderr)
        if event.get("code") != "unavailable":
            raise RehearsalError(f"session mode {mode!r} emitted unexpected code {event!r}")
        for marker in ("North pump", "sip_assets_get"):
            if marker in denied.stderr:
                raise RehearsalError(f"session mode {mode!r} leaked marker {marker}")

    partial_order = run_cli(
        binary, ["get", "north", "sip_work_orders_get", "W1"], root,
        expect=1, env={"SIP_DEMO_SESSION": "partial"},
    )
    if partial_order.stdout != "" or parse_event(partial_order.stderr).get("code") != "unavailable":
        raise RehearsalError("partial session returned work-order data")
    partial_asset = run_cli(
        binary, ["get", "north", "sip_assets_get", "A1"], root,
        env={"SIP_DEMO_SESSION": "partial"},
    )
    if json.loads(partial_asset.stdout) != fixture["tenants"]["north"]["asset"]:
        raise RehearsalError("partial session changed the permitted asset read")

    run_cli(binary, ["list", "unknown"], root, expect=2)
    if capabilities != set(north_caps):
        raise RehearsalError("manifest capabilities do not match tenant selection")


def normalized_collector(binary, cwd):
    proc = run_cli(binary, ["collector-stress"], cwd)
    reports = json.loads(proc.stdout)
    if [item["volume"] for item in reports] != [50, 200, 500, 1000]:
        raise RehearsalError("collector stress volumes changed")
    fields = (
        "schema_version", "volume", "occupancy_events", "occupancy_bytes",
        "max_events", "max_bytes", "accepted", "evicted", "exported",
        "dropped_total", "remaining_events",
    )
    normalized = []
    for item in reports:
        if item["schema_version"] != 1:
            raise RehearsalError("collector fixture schema version changed")
        if item["occupancy_events"] > item["max_events"] or item["occupancy_bytes"] > item["max_bytes"]:
            raise RehearsalError("collector exceeded its configured bounds")
        if item["accepted"] != item["volume"]:
            raise RehearsalError("collector accepted count mismatch")
        if item["accepted"] != item["exported"] + item["evicted"] + item["remaining_events"]:
            raise RehearsalError("collector accounting mismatch")
        if item["remaining_events"] != 0 or item["dropped_total"] < item["evicted"]:
            raise RehearsalError("collector shutdown accounting mismatch")
        normalized.append({key: item[key] for key in fields})
    return normalized


def create_source_state(source, binary, selection_fixture):
    source.mkdir(parents=True)
    audit_dir = source / "audit"
    first = json.loads(run_cli(binary, ["audit-demo", str(audit_dir)], source).stdout)
    second = json.loads(run_cli(binary, ["audit-demo", str(audit_dir)], source).stdout)
    if first != {
        "schema_version": 1, "status": "committed", "committed": True,
        "mutated": True, "records": 1, "verified": True,
    }:
        raise RehearsalError(f"unexpected first audit result: {first}")
    if second != {
        "schema_version": 1, "status": "committed", "committed": True,
        "mutated": True, "records": 2, "verified": True,
    }:
        raise RehearsalError(f"unexpected second audit result: {second}")
    audit_file = audit_dir / "audit-tenant-1.jsonl"
    lines = audit_file.read_text().splitlines()
    if len(lines) != 2:
        raise RehearsalError("audit source state does not contain two records")
    records = [json.loads(line) for line in lines]
    if [r["event_id"] for r in records] != ["audit:1:1", "audit:1:2"]:
        raise RehearsalError("audit source event IDs are not contiguous")
    if records[1]["prev_hash"] != records[0]["record_hash"]:
        raise RehearsalError("audit source chain link is broken")

    collector_dir = source / "collector"
    collector_dir.mkdir()
    collector_fixture = normalized_collector(binary, source)
    (collector_dir / "collector-fixture.json").write_text(
        json.dumps(collector_fixture, indent=2, sort_keys=True) + "\n"
    )

    fixture = json.loads(selection_fixture.read_text())
    enabled_ids = set(fixture["enabled_plugins"])
    for manifest in sorted((ROOT / "plugins").glob("*/plugin.toml")):
        data = tomllib.loads(manifest.read_text())
        if data.get("id") not in enabled_ids:
            continue
        destination = source / "plugins" / manifest.parent.name / "plugin.toml"
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(manifest, destination)
    shutil.copyfile(selection_fixture, source / "selection.json")
    verify_selection(source, binary, fixture)
    return fixture


def source_files(source):
    files = {}
    for path in sorted(source.rglob("*")):
        if path.is_symlink():
            raise RehearsalError(f"refusing to back up symlink: {path}")
        if path.is_dir():
            continue
        if not path.is_file():
            raise RehearsalError(f"refusing to back up non-regular file: {path}")
        relative = path.relative_to(source).as_posix()
        if relative == "manifest.json":
            raise RehearsalError("source contains reserved manifest.json path")
        if PurePosixPath(relative).parts[0] not in ARCHIVE_TOP_LEVEL:
            raise RehearsalError(f"unexpected artifact path outside backup layout: {relative}")
        files[relative] = path.read_bytes()
    if not files:
        raise RehearsalError(f"no artifacts found to back up under {source}")
    return files


def archive_manifest(files):
    return {
        "schema_version": 1,
        "kind": "sip-blood-local-state",
        "artifacts": {
            name: {"bytes": len(data), "sha256": sha256_bytes(data)}
            for name, data in sorted(files.items())
        },
    }


def _write_deterministic_tar(entries, archive):
    tar_buffer = io.BytesIO()
    with tarfile.open(fileobj=tar_buffer, mode="w", format=tarfile.GNU_FORMAT) as tar:
        for name, data in sorted(entries.items()):
            info = tarfile.TarInfo(name)
            info.size = len(data)
            info.mtime = 0
            info.mode = 0o644
            info.uid = 0
            info.gid = 0
            info.uname = ""
            info.gname = ""
            info.type = tarfile.REGTYPE
            tar.addfile(info, io.BytesIO(data))
    archive = Path(archive)
    archive.parent.mkdir(parents=True, exist_ok=True)
    with open(archive, "wb") as stream:
        with gzip.GzipFile(filename="", mode="wb", fileobj=stream, mtime=0, compresslevel=9) as gz:
            gz.write(tar_buffer.getvalue())


def backup(source, archive):
    source = Path(source)
    if not source.is_dir():
        raise RehearsalError(f"backup source is not a directory: {source}")
    files = source_files(source)
    manifest = archive_manifest(files)
    manifest_bytes = (json.dumps(manifest, indent=2, sort_keys=True) + "\n").encode()
    entries = dict(files)
    entries["manifest.json"] = manifest_bytes
    _write_deterministic_tar(entries, archive)
    return manifest


def safe_member_name(name):
    if not name or name.startswith("/") or "\\" in name:
        raise RehearsalError(f"archive contains unsafe member: {name!r}")
    parts = PurePosixPath(name).parts
    if any(part in ("", ".", "..") for part in parts):
        raise RehearsalError(f"archive contains unsafe member: {name!r}")
    if str(PurePosixPath(name)) != name:
        raise RehearsalError(f"archive member is not normalized: {name!r}")
    return name


def read_archive(archive):
    archive = Path(archive)
    entries = {}
    total = 0
    try:
        with tarfile.open(archive, mode="r:gz") as tar:
            for member in tar.getmembers():
                name = safe_member_name(member.name)
                if not member.isfile() or member.issym() or member.islnk():
                    raise RehearsalError(f"archive contains a non-regular entry: {name!r}")
                if name in entries:
                    raise RehearsalError(f"archive contains duplicate entry: {name!r}")
                if member.size < 0 or member.size > MAX_ARCHIVE_BYTES:
                    raise RehearsalError(f"archive entry is too large: {name!r}")
                stream = tar.extractfile(member)
                if stream is None:
                    raise RehearsalError(f"cannot read archive entry: {name!r}")
                data = stream.read(member.size + 1)
                if len(data) != member.size:
                    raise RehearsalError(f"archive entry length mismatch: {name!r}")
                total += len(data)
                if total > MAX_ARCHIVE_BYTES:
                    raise RehearsalError("archive exceeds the local-state size limit")
                entries[name] = data
    except (tarfile.TarError, OSError, EOFError) as exc:
        raise RehearsalError(f"invalid backup archive {archive}: {exc}") from exc

    if "manifest.json" not in entries:
        raise RehearsalError("backup archive has no manifest.json")
    try:
        manifest = json.loads(entries.pop("manifest.json").decode())
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise RehearsalError(f"backup manifest is not valid JSON: {exc}") from exc
    if manifest.get("schema_version") != 1 or manifest.get("kind") != "sip-blood-local-state":
        raise RehearsalError("backup manifest has an unexpected schema or kind")
    artifacts = manifest.get("artifacts")
    if not isinstance(artifacts, dict) or set(artifacts) != set(entries):
        raise RehearsalError("backup manifest artifact list does not match archive entries")
    for name, data in entries.items():
        expected = artifacts[name]
        if not isinstance(expected, dict):
            raise RehearsalError(f"invalid manifest entry for {name}")
        if expected.get("bytes") != len(data) or expected.get("sha256") != sha256_bytes(data):
            raise RehearsalError(f"checksum mismatch for restored artifact: {name}")
    return manifest, entries


def restore(archive, target):
    target = Path(target)
    if target.is_symlink():
        raise RehearsalError(f"restore target must not be a symlink: {target}")
    if target.exists():
        if not target.is_dir():
            raise RehearsalError(f"restore target is not a directory: {target}")
        if any(target.iterdir()):
            raise RehearsalError(f"restore target is not empty (clean-room required): {target}")
    # Validate the whole archive in memory before creating or writing anything.
    manifest, entries = read_archive(archive)
    if not target.exists():
        target.mkdir(parents=True)
    for name, data in sorted(entries.items()):
        relative = PurePosixPath(name)
        if relative.parts[0] not in ARCHIVE_TOP_LEVEL:
            raise RehearsalError(f"unexpected artifact path in backup: {name}")
        destination = target.joinpath(*relative.parts)
        if any(parent.is_symlink() for parent in (target, *destination.parents)):
            raise RehearsalError(f"refusing to restore through symlink: {destination}")
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(data)
        destination.chmod(0o644)
    return manifest


def write_tampered_archive(source_archive, target_archive):
    with tarfile.open(source_archive, mode="r:gz") as tar:
        entries = {}
        for member in tar.getmembers():
            stream = tar.extractfile(member)
            entries[member.name] = stream.read() if stream is not None else b""
    name = "audit/audit-tenant-1.jsonl"
    if name not in entries:
        raise RehearsalError("tamper fixture missing audit artifact")
    entries[name] = entries[name].replace(b'"outcome":"committed"', b'"outcome":"allowed"', 1)
    _write_deterministic_tar(entries, target_archive)


def write_traversal_archive(target_archive):
    manifest = {
        "schema_version": 1,
        "kind": "sip-blood-local-state",
        "artifacts": {"../outside.txt": {"bytes": 1, "sha256": sha256_bytes(b"x")}},
    }
    entries = {
        "../outside.txt": b"x",
        "manifest.json": (json.dumps(manifest, sort_keys=True) + "\n").encode(),
    }
    _write_deterministic_tar(entries, target_archive)


def expect_restore_failure(archive, target, label, allow_existing=False):
    try:
        restore(archive, target)
    except RehearsalError:
        if not allow_existing and target.exists() and any(target.iterdir()):
            raise RehearsalError(f"{label}: failed restore left files behind")
        return
    raise RehearsalError(f"{label}: restore unexpectedly succeeded")


def freeze_files(files):
    return {name: bytes(data) for name, data in files.items()}


def compare_tree(expected, target):
    actual = source_files(target)
    if set(actual) != set(expected):
        raise RehearsalError(
            f"restored artifact set mismatch: expected {sorted(expected)}, got {sorted(actual)}"
        )
    for name, data in expected.items():
        if actual[name] != data:
            raise RehearsalError(f"restored artifact differs from backup: {name}")


def rehearse(binary, selection_fixture):
    binary = Path(binary).resolve()
    if not binary.is_file() or not os.access(binary, os.X_OK):
        raise RehearsalError(f"built CLI is missing or not executable: {binary}")
    if not Path(selection_fixture).is_file():
        raise RehearsalError(f"selection fixture missing: {selection_fixture}")

    with tempfile.TemporaryDirectory(prefix="sip-recovery-rehearsal-") as tmp:
        base = Path(tmp)
        source = base / "source"
        fixture = create_source_state(source, binary, Path(selection_fixture))
        expected = freeze_files(source_files(source))
        source_path_text = str(source.resolve())

        archive_a = base / "backup-a.tar.gz"
        archive_b = base / "backup-b.tar.gz"
        backup(source, archive_a)
        backup(source, archive_b)
        if archive_a.read_bytes() != archive_b.read_bytes():
            raise RehearsalError("backup archive is not deterministic for identical source state")
        print(f"PASS deterministic backup {sha256_bytes(archive_a.read_bytes())} "
              f"({len(expected)} artifacts)")

        target = base / "clean-room"
        restore(archive_a, target)
        compare_tree(expected, target)
        # The source is now removed before any restored process runs.
        shutil.rmtree(source)
        print("PASS restore into empty target matches source (source removed before rehearsal)")

        for path in target.rglob("*"):
            if not path.is_file():
                continue
            try:
                text = path.read_text()
            except UnicodeDecodeError:
                continue
            if source_path_text in text:
                raise RehearsalError(f"restored artifact leaks source path: {path.relative_to(target)}")

        # Audit restart: a fresh process appends a third record to the restored chain.
        audit_dir = target / "audit"
        audit_result = json.loads(run_cli(binary, ["audit-demo", str(audit_dir)], target).stdout)
        if audit_result != {
            "schema_version": 1, "status": "committed", "committed": True,
            "mutated": True, "records": 3, "verified": True,
        }:
            raise RehearsalError(f"restored audit chain did not resume: {audit_result}")
        audit_files = sorted(path.name for path in audit_dir.iterdir())
        if audit_files != ["audit-tenant-1.jsonl"]:
            raise RehearsalError(f"audit directory leaked other tenant state: {audit_files}")
        if (audit_dir / "audit-tenant-2.jsonl").exists():
            raise RehearsalError("restore created an unselected tenant audit file")
        log_text = (audit_dir / "audit-tenant-1.jsonl").read_text()
        if len(log_text.splitlines()) != 3:
            raise RehearsalError("restored audit chain did not retain/appending records correctly")

        # Tamper copy remains fail-closed and is not modified by a blocked call.
        tampered_dir = base / "tampered-audit"
        tampered_dir.mkdir()
        tampered_log = tampered_dir / "audit-tenant-1.jsonl"
        tampered_text = log_text.replace('"outcome":"committed"', '"outcome":"allowed"', 1)
        tampered_log.write_text(tampered_text)
        blocked = json.loads(run_cli(binary, ["audit-demo", str(tampered_dir)], target).stdout)
        if blocked != {
            "schema_version": 1, "status": "audit_unavailable", "committed": False,
            "mutated": False, "records": 0, "verified": False,
        }:
            raise RehearsalError(f"tampered restored audit was not refused: {blocked}")
        if tampered_log.read_text() != tampered_text:
            raise RehearsalError("blocked audit call modified tampered evidence")
        print("PASS restored audit restart and tenant-scoped fail-closed tamper check")

        # Collector fixture round-trips and still matches a fresh bounded run.
        restored_collector = (target / "collector/collector-fixture.json").read_text()
        if json.loads(restored_collector) != normalized_collector(binary, target):
            raise RehearsalError("restored collector fixture no longer matches current bounds")
        print("PASS restored collector fixture matches fresh bounded collector run")

        # Selection + plugin manifests survive clean-room restart and keep denials.
        verify_selection(target, binary, fixture)
        print("PASS restored selection/manifests keep tenant discovery, reads and denials")

        # Restore refuses dirty targets, tampered contents and traversal entries.
        dirty = base / "dirty"
        dirty.mkdir()
        sentinel = dirty / "keep.txt"
        sentinel.write_text("sentinel")
        expect_restore_failure(archive_a, dirty, "non-empty target", allow_existing=True)
        if sentinel.read_text() != "sentinel" or sorted(p.name for p in dirty.iterdir()) != ["keep.txt"]:
            raise RehearsalError("restore modified a non-empty target")
        tampered_archive = base / "tampered.tar.gz"
        write_tampered_archive(archive_a, tampered_archive)
        expect_restore_failure(tampered_archive, base / "tampered-target", "tampered archive")
        traversal_archive = base / "traversal.tar.gz"
        write_traversal_archive(traversal_archive)
        expect_restore_failure(traversal_archive, base / "traversal-target", "parent traversal archive")
        if (base / "outside.txt").exists():
            raise RehearsalError("unsafe archive wrote outside the restore target")
        print("PASS restore rejects non-empty targets, tampered archives and path traversal")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=DEFAULT_BINARY)
    parser.add_argument("--selection-fixture", type=Path, default=DEFAULT_SELECTION)
    sub = parser.add_subparsers(dest="command")
    sub.add_parser("rehearse", help="run the full backup/restore/isolation rehearsal")
    backup_parser = sub.add_parser("backup", help="create a deterministic backup archive")
    backup_parser.add_argument("source", type=Path)
    backup_parser.add_argument("archive", type=Path)
    restore_parser = sub.add_parser("restore", help="restore a backup to an empty target")
    restore_parser.add_argument("archive", type=Path)
    restore_parser.add_argument("target", type=Path)

    args = parser.parse_args(sys.argv[1:] if argv is None else argv)
    try:
        if args.command == "backup":
            manifest = backup(args.source, args.archive)
            print(f"backup: {len(manifest['artifacts'])} artifacts -> {args.archive}")
        elif args.command == "restore":
            manifest = restore(args.archive, args.target)
            print(f"restore: {len(manifest['artifacts'])} artifacts -> {args.target}")
        else:
            rehearse(args.binary, args.selection_fixture)
    except RehearsalError as exc:
        print(f"FAIL {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
