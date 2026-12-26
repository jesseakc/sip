"""Black-box smoke and parity checks. Only Python 3.11+ stdlib is needed."""
import json
import os
import re
import subprocess
import tempfile
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SIP = ROOT.parent
BIN = ROOT / "out/sip"
EVENTS = json.loads((ROOT / "tests/expected_events.json").read_text())


def run(*args, cwd=ROOT, rc=0, env=None):
    merged = os.environ.copy()
    if env:
        merged.update(env)
    p = subprocess.run([BIN, *args], capture_output=True, text=True, cwd=cwd,
                       timeout=10, env=merged)
    if p.returncode != rc:
        raise AssertionError((args, p.returncode, p.stderr, p.stdout))
    return p


def check_event(event, expected):
    """Validate the allowlist and compare the sanitized, deterministic fields."""
    assert set(event) == set(EVENTS["allowed_fields"]), event
    assert event["schema_version"] == EVENTS["schema_version"]
    assert event["traceparent"] is None or re.fullmatch(
        r"00-[0-9a-f]{32}-[0-9a-f]{16}-01", event["traceparent"])
    assert re.fullmatch(r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z",
                        event["observed_at"]), event["observed_at"]
    assert isinstance(event["duration_ns"], int) and event["duration_ns"] >= 0
    assert isinstance(event["tenant_ref"], int) and event["tenant_ref"] > 0
    assert isinstance(event["actor_ref"], int) and event["actor_ref"] > 0
    assert event["operation"] == "plugin.lookup"
    assert event["code"] in EVENTS["outcome_codes"]
    normalized = {k: v for k, v in event.items()
                  if k not in ("traceparent", "observed_at", "duration_ns")}
    assert normalized == expected, (normalized, expected)


class Contracts(unittest.TestCase):
    def test_real_manifests(self):
        for name in ("sip-core-ui", "sip-test-bench", "sip-migration-studio"):
            with self.subTest(name=name):
                path = SIP / "plugins" / name / "plugin.toml"
                source = tomllib.loads(path.read_text())
                actual = json.loads(run("inspect", path).stdout)
                expected = {k: source[k] for k in
                            ("id", "version", "sip_version", "plugin_type", "enabled_by_default")}
                for k in ("permissions", "capabilities", "dependencies"):
                    expected[k] = source.get(k, [])
                self.assertEqual(actual, expected)

    def test_status_matrix_against_reference(self):
        source = (SIP / "crates/sip-domain/src/entity/work_order.rs").read_text()
        section = source.split("impl WorkOrderStatus {", 1)[1].split("pub fn is_terminal", 1)[0]
        states = dict(re.findall(r'Self::(\w+)\s*=>\s*"([A-Z_]+)"', section))
        pairs = set(re.findall(r'\(WorkOrderStatus::(\w+),\s*WorkOrderStatus::(\w+)\)', section))
        self.assertEqual((len(states), len(pairs)), (10, 18), "Reference changed. Review the mapping.")
        expected = {f"{sa} {sb} {str((a, b) in pairs).lower()}"
                    for a, sa in states.items() for b, sb in states.items()}
        lines = run("transitions").stdout.splitlines()
        self.assertEqual(len(lines), 100)
        self.assertEqual(set(lines), expected)

    def test_no_plugins_available(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(json.loads(run("list", "north", cwd=tmp).stdout), [])
            run("get", "north", "sip_assets_get", "A1", cwd=tmp, rc=1)

    def test_partial_install_and_manifest_tampering(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "plugins/assets/plugin.toml"
            path.parent.mkdir(parents=True)
            source = (ROOT / "plugins/assets/plugin.toml").read_text()
            path.write_text(source)
            self.assertEqual(json.loads(run("list", "north", cwd=tmp).stdout), ["sip_assets_get"])
            run("get", "north", "sip_work_orders_get", "W1", cwd=tmp, rc=1)
            for bad in ("[", source.replace("asset:read", "other:read"),
                        source.replace("false", "true"), source.replace("0.1.0", "1.0.0"),
                        source.replace("sip_assets_get", "sip_admin")):
                path.write_text(bad)
                self.assertEqual(json.loads(run("list", "north", cwd=tmp).stdout), [])
                run("get", "north", "sip_assets_get", "A1", cwd=tmp, rc=1)

    def test_fixture_reads(self):
        for org, name, status in (("north", "North pump", "IN_PROGRESS"),
                                  ("south", "South fan", "ON_HOLD")):
            self.assertEqual(json.loads(run("list", org).stdout), ["sip_assets_get", "sip_work_orders_get"])
            asset = json.loads(run("get", org, "sip_assets_get", "A1").stdout)
            order = json.loads(run("get", org, "sip_work_orders_get", "W1").stdout)["data"]
            self.assertEqual(asset, {"id": "A1", "name": name})
            self.assertEqual(order, {"id": "W1", "asset_id": asset["id"], "status": status})
        run("list", "unknown", rc=2)

    def test_events_do_not_echo_inputs_or_payloads(self):
        credential_marker = "credential-marker-do-not-log"
        env = {"SIP_SYNTHETIC_CREDENTIAL": credential_marker}

        success = run("get", "north", "sip_assets_get", "A1", env=env)
        self.assertEqual(json.loads(success.stdout), {"id": "A1", "name": "North pump"})
        check_event(json.loads(success.stderr), EVENTS["events"]["success"])
        self.assertNotIn("North pump", success.stderr)
        self.assertNotIn("sip_assets_get", success.stderr)
        self.assertNotIn(credential_marker, success.stderr)

        key_marker = "key-marker-do-not-log"
        missing = run("get", "north", "sip_assets_get", key_marker, rc=1, env=env)
        check_event(json.loads(missing.stderr), EVENTS["events"]["missing"])
        self.assertEqual(missing.stdout, "")
        self.assertNotIn(key_marker, missing.stderr)
        self.assertNotIn("sip_assets_get", missing.stderr)
        self.assertNotIn(credential_marker, missing.stderr)

        capability_marker = "capability-marker-do-not-log"
        unavailable = run("get", "north", capability_marker, "A1", rc=1, env=env)
        check_event(json.loads(unavailable.stderr), EVENTS["events"]["unavailable"])
        self.assertEqual(unavailable.stdout, "")
        self.assertNotIn(capability_marker, unavailable.stderr)
        self.assertNotIn(credential_marker, unavailable.stderr)

        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "plugins/assets/plugin.toml"
            path.parent.mkdir(parents=True)
            path.write_text((ROOT / "plugins/assets/plugin.toml").read_text())
            disabled = run("get", "north", "sip_work_orders_get", key_marker,
                           cwd=tmp, rc=1, env=env)
            check_event(json.loads(disabled.stderr), EVENTS["events"]["dependency_disabled"])
            self.assertEqual(disabled.stdout, "")
            self.assertNotIn(key_marker, disabled.stderr)
            self.assertNotIn("sip_work_orders_get", disabled.stderr)
            self.assertNotIn(credential_marker, disabled.stderr)

    def test_plugin_packages_depend_only_on_sdk(self):
        for folder in [ROOT / "kernel", *sorted((ROOT / "plugins").glob("*"))]:
            if not folder.is_dir():
                continue
            package = (folder / "package.blood").read_text()
            self.assertEqual(re.findall(r'Dep\s*\{\s*name:\s*"([^"]+)"', package), ["sdk"])
            self.assertRegex(package, r'(?m)^\s+caps:\s*\[\s*\]')


if __name__ == "__main__":
    unittest.main(verbosity=2)
