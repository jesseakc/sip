#!/usr/bin/env python3
"""Build verification gates for the Blood workspace.

These checks are intentionally independent of the Rust web application and
need only Python 3.11+, the pinned Blood toolchain and the built CLI. They run
from verify.sh locally and from .github/workflows/blood-verify.yml on a clean
Linux runner with no service credentials.
"""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BLOOD_DIRS = (
    "app", "kernel", "sdk", "collector", "audit_store", "manifest", "plugins",
)
BLOOD_FILES = ("workspace.blood", "package.lock")
MANIFEST_FIELDS = (
    "id", "version", "sip_version", "plugin_type", "enabled_by_default",
)
MANIFEST_LIST_FIELDS = ("permissions", "capabilities", "dependencies")


class CheckError(AssertionError):
    pass


def run(cmd, cwd=ROOT, env=None, timeout=180, check=True):
    merged = os.environ.copy()
    if env:
        merged.update(env)
    p = subprocess.run(
        [str(part) for part in cmd], cwd=str(cwd), capture_output=True,
        text=True, timeout=timeout, env=merged,
    )
    if check and p.returncode != 0:
        raise CheckError(
            f"command failed ({p.returncode}): {' '.join(map(str, cmd))}\n"
            f"stdout:\n{p.stdout}\nstderr:\n{p.stderr}"
        )
    return p


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, "rb") as stream:
        for chunk in iter(lambda: stream.read(131072), b""):
            digest.update(chunk)
    return digest.hexdigest()


def clean_cli_env(extra=None):
    keep = {
        "PATH", "HOME", "USER", "LOGNAME", "TMPDIR", "TEMP", "TMP",
        "LANG", "LC_ALL", "BLOOD_TOOLCHAIN", "BLOOD_TOOLCHAIN_AUTO",
        "BLOOD_CACHE_DIR", "XDG_CACHE_HOME", "BLOOD_NO_VERDICT_CACHE",
    }
    env = {key: value for key, value in os.environ.items() if key in keep}
    if extra:
        env.update(extra)
    return env


def workspace_pin(root):
    source = (root / "workspace.blood").read_text()
    match = re.search(r'toolchain:\s*"([^"]+)"', source)
    if not match:
        raise CheckError("workspace.blood does not pin a toolchain")
    return match.group(1)


def validate_manifest(path, data):
    if not isinstance(data, dict):
        raise CheckError(f"manifest is not a TOML table: {path}")
    for field in MANIFEST_FIELDS:
        if field not in data:
            raise CheckError(f"manifest missing {field}: {path}")
    for field in ("id", "version", "sip_version"):
        if not isinstance(data[field], str) or not data[field].strip():
            raise CheckError(f"manifest {field} is not a non-empty string: {path}")
    if data["plugin_type"] not in ("functional", "ui", "hybrid"):
        raise CheckError(f"manifest plugin_type is unsupported: {path}")
    if not isinstance(data["enabled_by_default"], bool):
        raise CheckError(f"manifest enabled_by_default is not boolean: {path}")
    for field in MANIFEST_LIST_FIELDS:
        value = data.get(field, [])
        if not isinstance(value, list):
            raise CheckError(f"manifest {field} is not an array: {path}")
        if any(not isinstance(item, str) or not item.strip() for item in value):
            raise CheckError(f"manifest {field} has an invalid entry: {path}")
        if len(set(value)) != len(value):
            raise CheckError(f"manifest {field} has duplicate entries: {path}")
    if not data.get("permissions"):
        raise CheckError(f"manifest declares no permissions: {path}")
    if not data.get("capabilities"):
        raise CheckError(f"manifest declares no capabilities: {path}")
    return {
        field: data[field] for field in MANIFEST_FIELDS
    } | {field: data.get(field, []) for field in MANIFEST_LIST_FIELDS}


def check_manifests(root, binary):
    plugins = root / "plugins"
    if not plugins.is_dir():
        raise CheckError(f"missing plugins directory: {plugins}")
    plugin_dirs = sorted(path for path in plugins.iterdir() if path.is_dir())
    if not plugin_dirs:
        raise CheckError(f"no plugin packages found in {plugins}")
    manifests = []
    for directory in plugin_dirs:
        manifest = directory / "plugin.toml"
        package = directory / "package.blood"
        if package.exists() and not manifest.is_file():
            raise CheckError(f"plugin package has no manifest: {directory.name}")
        if manifest.is_file():
            manifests.append(manifest)
    if not manifests:
        raise CheckError(f"no plugin manifests found in {plugins}")

    descriptors = []
    ids = set()
    capabilities = set()
    for path in manifests:
        try:
            data = tomllib.loads(path.read_text())
        except (UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
            raise CheckError(f"invalid manifest TOML {path}: {exc}") from exc
        expected = validate_manifest(path, data)
        if expected["id"] in ids:
            raise CheckError(f"duplicate manifest id: {expected['id']}")
        ids.add(expected["id"])
        capabilities.update(expected["capabilities"])
        inspected = run(
            [binary, "inspect", path], cwd=root, env=clean_cli_env(), timeout=30
        )
        try:
            actual = json.loads(inspected.stdout)
        except json.JSONDecodeError as exc:
            raise CheckError(f"inspect did not emit JSON for {path}: {inspected.stdout!r}") from exc
        if actual != expected:
            raise CheckError(
                f"inspect output differs from manifest {path}:\n"
                f"expected={expected}\nactual={actual}"
            )
        descriptors.append(expected)

    # Optional plugins may be shipped without being linked into the demo
    # composition. Validate every manifest above, then require discovery to match
    # the explicit demo selection fixture (selected manifest IDs/capabilities).
    selection = json.loads((root / "tests/fixtures/selection.json").read_text())
    enabled_ids = set(selection["enabled_plugins"])
    selected_caps = set()
    for path in manifests:
        data = tomllib.loads(path.read_text())
        if data["id"] in enabled_ids:
            selected_caps.update(data.get("capabilities", []))
    expected_list = sorted(selected_caps)
    for organization in ("north", "south"):
        listed = run(
            [binary, "list", organization], cwd=root, env=clean_cli_env(), timeout=30
        )
        try:
            actual_list = json.loads(listed.stdout)
        except json.JSONDecodeError as exc:
            raise CheckError(f"list did not emit JSON: {listed.stdout!r}") from exc
        if actual_list != expected_list:
            raise CheckError(
                f"{organization} discovery {actual_list} does not match selected manifests {expected_list}; "
                "a selected manifest may not match its compiled binding"
            )

    # Positive reads prove the parsed manifests match the compiled handlers.
    asset = json.loads(run(
        [binary, "get", "north", "sip_assets_get", "A1"],
        cwd=root, env=clean_cli_env(), timeout=30,
    ).stdout)
    order = json.loads(run(
        [binary, "get", "north", "sip_work_orders_get", "W1"],
        cwd=root, env=clean_cli_env(), timeout=30,
    ).stdout)["data"]
    if asset != {"id": "A1", "name": "North pump"}:
        raise CheckError(f"unexpected asset read after manifest check: {asset}")
    if order != {"id": "W1", "asset_id": "A1", "status": "IN_PROGRESS"}:
        raise CheckError(f"unexpected work-order read after manifest check: {order}")
    return len(manifests), expected_list


def check_manifest_gate(root, binary):
    count, caps = check_manifests(root, binary)
    print(f"PASS manifest gate verified {count} shipped manifests: {', '.join(caps)}")


def negative_manifest_gate(root, binary):
    good_assets = (root / "plugins/assets/plugin.toml").read_text()
    good_orders = (root / "plugins/orders/plugin.toml").read_text()
    assert "asset:read" in good_assets and "sip_assets_get" in good_assets
    assert "sip_work_orders_get" in good_orders
    cases = [
        ("malformed TOML", "assets", "["),
        ("permission drift", "assets", good_assets.replace("asset:read", "asset:write")),
        ("enablement drift", "assets", good_assets.replace("enabled_by_default = false", "enabled_by_default = true")),
        ("capability drift", "assets", good_assets.replace("sip_assets_get", "sip_assets_admin")),
        ("missing required field", "assets", "\n".join(
            line for line in good_assets.splitlines() if not line.startswith("version =")) + "\n"),
        ("missing plugin manifest", "orders", None),
    ]
    for name, plugin, content in cases:
        with tempfile.TemporaryDirectory(prefix="sip-manifest-negative-") as tmp:
            temp_root = Path(tmp)
            shutil.copytree(root / "plugins", temp_root / "plugins")
            manifest = temp_root / "plugins" / plugin / "plugin.toml"
            if content is None:
                manifest.unlink()
            else:
                manifest.write_text(content)
            p = run(
                [sys.executable, __file__, "manifests", "--root", temp_root, "--binary", binary],
                cwd=root, env=clean_cli_env(), timeout=60, check=False,
            )
            if p.returncode == 0:
                raise CheckError(f"broken manifest case unexpectedly passed: {name}")
            if "PASS manifest gate" in p.stdout:
                raise CheckError(f"broken manifest gate reported success: {name}")
        print(f"PASS broken manifest rejected by verification: {name}")


def negative_permission_gate(root, blood):
    with tempfile.TemporaryDirectory(prefix="sip-permission-negative-") as tmp:
        copy = Path(tmp) / "blood"
        shutil.copytree(
            root, copy,
            ignore=shutil.ignore_patterns("out", ".blood", "__pycache__", "*.pyc"),
        )
        kernel = copy / "kernel/lib.blood"
        source = kernel.read_text()
        old = (
            "priv fn includes(grants: Vec<str>, required: Vec<str>) -> bool {\n"
            "    for key in required {\n"
            "        if !grants.contains(key) { return false }\n"
            "    }\n"
            "    true\n"
            "}"
        )
        new = (
            "priv fn includes(grants: Vec<str>, required: Vec<str>) -> bool {\n"
            "    let _ = grants;\n"
            "    let _ = required;\n"
            "    true\n"
            "}"
        )
        if source.count(old) != 1:
            raise CheckError("permission mutation fixture no longer matches kernel/lib.blood")
        kernel.write_text(source.replace(old, new))
        # The package cache is shared, but a fresh workspace copy has its own
        # workspace store; fetch verifies the lockfile before testing.
        run([blood, "pkg", "fetch"], cwd=copy, env=clean_cli_env(), timeout=180)
        result = run(
            [blood, "test", "--engine", "native", "-k",
             "revoked permission and denied dependency both fail closed"],
            cwd=copy,
            env=clean_cli_env({"BLOOD_NO_VERDICT_CACHE": "1"}),
            timeout=180, check=False,
        )
        combined = result.stdout + "\n" + result.stderr
        if result.returncode == 0:
            raise CheckError(
                "permission regression was not caught by the native permission test\n" + combined
            )
        if "picked=1" not in combined or "failed=1" not in combined or "passed=0" not in combined:
            raise CheckError(
                "permission mutation did not fail the targeted permission test\n" + combined
            )
    print("PASS permission regression failed the native permission test "
          "(picked=1 passed=0 failed=1) and exited non-zero")


def source_digest(root):
    digest = hashlib.sha256()
    paths = []
    for name in BLOOD_DIRS:
        base = root / name
        if base.exists():
            paths.extend(sorted(path for path in base.rglob("*") if path.is_file()))
    for name in BLOOD_FILES:
        path = root / name
        if path.is_file():
            paths.append(path)
    for path in sorted(paths, key=lambda item: item.relative_to(root).as_posix()):
        if any(part in ("out", ".blood", "__pycache__") for part in path.parts):
            continue
        relative = path.relative_to(root).as_posix()
        digest.update(relative.encode())
        digest.update(b"\0")
        digest.update(sha256_file(path).encode())
        digest.update(b"\n")
    return digest.hexdigest()


def parse_lockfile(path):
    text = path.read_text()
    deps = []
    for block in re.findall(r"LockedDep\s*\{(.*?)\}", text, flags=re.S):
        fields = dict(re.findall(r'(\w+):\s*"([^"]*)"', block))
        if fields:
            deps.append({key: fields[key] for key in
                         ("name", "url", "version", "ref", "commit", "hash", "path")
                         if key in fields})
    return deps


def build_identity(root, binary, blood, output):
    pin = workspace_pin(root)
    version_output = run([blood, "--version"], cwd=root, env=clean_cli_env(), timeout=30).stdout.strip()
    first = version_output.splitlines()[0] if version_output else ""
    parts = first.split()
    if len(parts) < 2 or parts[0] != "blood" or parts[1] != pin:
        raise CheckError(f"Blood toolchain mismatch: expected {pin}, got {version_output!r}")
    commit_match = re.search(r"#([0-9a-f]+)", first)
    clang = shutil.which("clang")
    if not clang:
        raise CheckError("clang is not available on PATH")
    clang_line = run([clang, "--version"], cwd=root, env=clean_cli_env(), timeout=30).stdout.splitlines()[0]
    binary = Path(binary)
    if not binary.is_file():
        raise CheckError(f"built artifact missing: {binary}")
    try:
        artifact_path = binary.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        artifact_path = binary.name
    lockfile = root / "package.lock"
    binary_hash = sha256_file(binary)
    binary_bytes = binary.stat().st_size

    with tempfile.TemporaryDirectory(prefix="sip-repro-") as tmp:
        rebuilt = Path(tmp) / "sip"
        run(
            [blood, "--frozen", "build", "app.main", "-o", rebuilt],
            cwd=root, env=clean_cli_env(), timeout=240,
        )
        rebuilt_hash = sha256_file(rebuilt)
        if rebuilt.read_bytes() != binary.read_bytes():
            raise CheckError(
                "reproducible build check failed: "
                f"out artifact {binary_hash} != rebuilt artifact {rebuilt_hash}"
            )
        rebuilt_bytes = rebuilt.stat().st_size

    revision = None
    dirty = None
    git = shutil.which("git")
    if git and (root.parent / ".git").exists():
        rev = run([git, "-C", root, "rev-parse", "HEAD"], cwd=root, env=clean_cli_env(),
                  timeout=30, check=False)
        if rev.returncode == 0:
            revision = rev.stdout.strip()
        status = run([git, "-C", root, "status", "--porcelain"], cwd=root,
                     env=clean_cli_env(), timeout=30, check=False)
        if status.returncode == 0:
            dirty = bool(status.stdout.strip())

    identity = {
        "schema_version": 1,
        "artifact": {"path": artifact_path, "bytes": binary_bytes, "sha256": binary_hash},
        "toolchain": {
            "workspace_pin": pin,
            "blood_version": first,
            "blood_commit": commit_match.group(1) if commit_match else None,
            "clang": clang_line,
            "platform": os.uname().machine,
        },
        "lockfile": {
            "path": "package.lock",
            "sha256": sha256_file(lockfile),
            "dependencies": parse_lockfile(lockfile),
        },
        "source": {
            "digest_sha256": source_digest(root),
            "git_revision": revision,
            "worktree_dirty": dirty,
        },
        "build": {
            "command": "blood --frozen build app.main -o out/sip",
            "frozen": True,
            "reproducible": True,
            "rebuilt_sha256": rebuilt_hash,
            "rebuilt_bytes": rebuilt_bytes,
        },
    }
    if output:
        output_path = Path(output)
        output_path.parent.mkdir(parents=True, exist_ok=True)
        output_path.write_text(json.dumps(identity, indent=2, sort_keys=True) + "\n")
    print(f"PASS reproducible build identity sha256={binary_hash} bytes={binary_bytes} "
          f"source={identity['source']['digest_sha256'][:12]} lockfile={identity['lockfile']['sha256'][:12]}")
    return identity


def verify_artifact(root, binary, identity_path, blood):
    identity = json.loads(Path(identity_path).read_text())
    if identity.get("schema_version") != 1:
        raise CheckError("unsupported build identity schema")
    binary = Path(binary)
    if not binary.is_file():
        raise CheckError(f"artifact missing: {binary}")
    actual_hash = sha256_file(binary)
    expected_hash = identity.get("artifact", {}).get("sha256")
    if actual_hash != expected_hash:
        raise CheckError(f"artifact hash mismatch: {actual_hash} != {expected_hash}")
    if binary.stat().st_size != identity["artifact"].get("bytes"):
        raise CheckError("artifact size mismatch")
    if sha256_file(root / "package.lock") != identity["lockfile"]["sha256"]:
        raise CheckError("lockfile changed since build identity was recorded")
    if source_digest(root) != identity["source"]["digest_sha256"]:
        raise CheckError("Blood source changed since build identity was recorded")
    pin = workspace_pin(root)
    if identity["toolchain"]["workspace_pin"] != pin:
        raise CheckError("toolchain pin changed since build identity was recorded")
    version_output = run([blood, "--version"], cwd=root, env=clean_cli_env(), timeout=30).stdout.strip()
    if version_output.splitlines()[0] != identity["toolchain"]["blood_version"]:
        raise CheckError("Blood compiler version differs from build identity")
    if not identity.get("build", {}).get("reproducible"):
        raise CheckError("build identity does not record a reproducible rebuild")
    print(f"PASS artifact verification matches build identity sha256={actual_hash}")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)

    def add_common(command, binary_default=True):
        command.add_argument("--root", type=Path, default=ROOT)
        if binary_default:
            command.add_argument("--binary", type=Path, default=None)
        command.add_argument("--blood", default=shutil.which("blood") or "blood")

    manifests = sub.add_parser("manifests")
    add_common(manifests)
    negative_manifest = sub.add_parser("negative-manifest")
    add_common(negative_manifest)
    negative_permission = sub.add_parser("negative-permission")
    add_common(negative_permission, binary_default=False)
    identity_parser = sub.add_parser("build-identity")
    add_common(identity_parser)
    identity_parser.add_argument("--output", type=Path, default=ROOT / "out/build-identity.json")
    verify_parser = sub.add_parser("verify-artifact")
    add_common(verify_parser)
    verify_parser.add_argument("--identity", type=Path, default=ROOT / "out/build-identity.json")

    args = parser.parse_args(argv)
    root = args.root.resolve()
    binary = (getattr(args, "binary", None) or root / "out/sip").resolve()
    try:
        if args.command == "manifests":
            check_manifest_gate(root, binary)
        elif args.command == "negative-manifest":
            negative_manifest_gate(root, binary)
        elif args.command == "negative-permission":
            negative_permission_gate(root, args.blood)
        elif args.command == "build-identity":
            build_identity(root, binary, args.blood, args.output)
        elif args.command == "verify-artifact":
            verify_artifact(root, binary, args.identity, args.blood)
    except CheckError as exc:
        print(f"FAIL {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
