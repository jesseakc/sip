"""Black-box smoke and parity checks. Only Python 3.11+ stdlib is needed."""
import datetime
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
TRACEPARENT = re.compile(
    r"00-(?!0{32})[0-9a-f]{32}-(?!0{16})[0-9a-f]{16}-(?:00|01)")
OBSERVED_AT = re.compile(
    r"(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(?:\.(\d{1,9}))?Z")
CONTROLLED_ENV = (
    "SIP_DIAGNOSTICS", "SIP_DEMO_SESSION", "SIP_DEMO_TRACE",
    "TRACEPARENT", "SIP_REFERENCE_TIME", "SIP_CLOCK_DEGRADED_MS",
    "SIP_CLOCK_SKEWED_MS",
)


def run(*args, cwd=ROOT, rc=0, env=None):
    merged = {k: v for k, v in os.environ.items() if k not in CONTROLLED_ENV}
    if env:
        merged.update(env)
    p = subprocess.run([BIN, *args], capture_output=True, text=True, cwd=cwd,
                       timeout=10, env=merged)
    if p.returncode != rc:
        raise AssertionError((args, p.returncode, p.stderr, p.stdout))
    return p


def check_timestamp(value):
    match = OBSERVED_AT.fullmatch(value)
    assert match, value
    year, month, day, hour, minute, second, fraction = match.groups()
    micro = int((fraction or "0").ljust(6, "0")[:6])
    datetime.datetime(int(year), int(month), int(day), int(hour),
                      int(minute), int(second), micro)


def check_event(event, expected=None):
    """Validate types, semantics and the allowlist; compare normalized fields."""
    assert set(event) == set(EVENTS["allowed_fields"]), event
    assert type(event["schema_version"]) is int
    assert event["schema_version"] == EVENTS["schema_version"]
    trace = event["traceparent"]
    assert trace is None or (isinstance(trace, str) and TRACEPARENT.fullmatch(trace)), trace
    assert isinstance(event["observed_at"], str)
    check_timestamp(event["observed_at"])
    assert type(event["duration_ns"]) is int and event["duration_ns"] >= 0
    assert type(event["tenant_ref"]) is int and event["tenant_ref"] > 0
    assert type(event["actor_ref"]) is int and event["actor_ref"] > 0
    assert event["operation"] == "plugin.lookup"
    assert event["code"] in EVENTS["outcome_codes"]
    normalized = {k: v for k, v in event.items()
                  if k not in ("traceparent", "observed_at", "duration_ns")}
    if expected is not None:
        assert normalized == expected, (normalized, expected)
    return normalized


def parse_stderr(p):
    lines = p.stderr.splitlines()
    assert len(lines) == 1, p.stderr
    return json.loads(lines[0])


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
            p = run("get", "north", "sip_assets_get", "A1", cwd=tmp, rc=1)
            check_event(parse_stderr(p), EVENTS["events"]["public_refusal"])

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

    def test_sessions_and_discovery_fail_closed(self):
        for mode in ("denied", "stale", "inactive", "foreign"):
            with self.subTest(mode=mode):
                self.assertEqual(json.loads(
                    run("list", "north", env={"SIP_DEMO_SESSION": mode}).stdout), [])
        partial = json.loads(
            run("list", "north", env={"SIP_DEMO_SESSION": "partial"}).stdout)
        self.assertEqual(partial, ["sip_assets_get"])
        # Unknown synthetic modes fail closed rather than granting access.
        self.assertEqual(json.loads(
            run("list", "north", env={"SIP_DEMO_SESSION": "unknown"}).stdout), [])

    def test_trusted_events_do_not_echo_inputs_or_payloads(self):
        credential_marker = "credential-marker-do-not-log"
        trusted = {"SIP_DIAGNOSTICS": "trusted",
                   "SIP_SYNTHETIC_CREDENTIAL": credential_marker}
        forbidden = ("North pump", "sip_assets_get", "sip_work_orders_get",
                     credential_marker, "north", "demo")

        success = run("get", "north", "sip_assets_get", "A1", env=trusted)
        self.assertEqual(json.loads(success.stdout), {"id": "A1", "name": "North pump"})
        check_event(parse_stderr(success), EVENTS["events"]["success"])
        self.check_raw_redaction(success, (*forbidden, "A1"))

        key_marker = "key-marker-do-not-log"
        missing = run("get", "north", "sip_assets_get", key_marker, rc=1, env=trusted)
        check_event(parse_stderr(missing), EVENTS["events"]["missing"])
        self.assertEqual(missing.stdout, "")
        self.check_raw_redaction(missing, (*forbidden, key_marker))

        capability_marker = "capability-marker-do-not-log"
        unavailable = run("get", "north", capability_marker, "A1", rc=1, env=trusted)
        check_event(parse_stderr(unavailable), EVENTS["events"]["unavailable"])
        self.assertEqual(unavailable.stdout, "")
        self.check_raw_redaction(unavailable, (*forbidden, capability_marker, "A1"))

        denied = run("get", "north", "sip_work_orders_get", key_marker, rc=1,
                     env={**trusted, "SIP_DEMO_SESSION": "denied"})
        check_event(parse_stderr(denied), EVENTS["events"]["denied"])
        self.assertEqual(denied.stdout, "")
        self.check_raw_redaction(denied, (*forbidden, key_marker))

        for mode in ("stale", "inactive", "foreign"):
            with self.subTest(mode=mode):
                stale = run("get", "north", "sip_assets_get", key_marker, rc=1,
                            env={**trusted, "SIP_DEMO_SESSION": mode})
                check_event(parse_stderr(stale), EVENTS["events"]["stale_session"])
                self.assertEqual(stale.stdout, "")
                self.check_raw_redaction(stale, (*forbidden, key_marker))

        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "plugins/assets/plugin.toml"
            path.parent.mkdir(parents=True)
            path.write_text((ROOT / "plugins/assets/plugin.toml").read_text())
            disabled = run("get", "north", "sip_work_orders_get", key_marker,
                           cwd=tmp, rc=1, env=trusted)
            check_event(parse_stderr(disabled), EVENTS["events"]["dependency_disabled"])
            self.assertEqual(disabled.stdout, "")
            self.check_raw_redaction(disabled, (*forbidden, key_marker, "W1"))

    def check_raw_redaction(self, process, markers):
        for marker in markers:
            self.assertNotIn(marker, process.stderr)

    def test_public_refusals_are_indistinguishable(self):
        key_marker = "key-marker-do-not-log"
        cap_marker = "capability-marker-do-not-log"
        expected = EVENTS["events"]["public_refusal"]
        scenarios = [
            ("missing", ("get", "north", "sip_assets_get", key_marker), ROOT, {}),
            ("unknown", ("get", "north", cap_marker, "A1"), ROOT, {}),
            ("denied", ("get", "north", "sip_work_orders_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "denied"}),
            ("partial", ("get", "north", "sip_work_orders_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "partial"}),
            ("stale", ("get", "north", "sip_assets_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "stale"}),
            ("inactive", ("get", "north", "sip_assets_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "inactive"}),
            ("foreign", ("get", "north", "sip_assets_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "foreign"}),
        ]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "plugins/assets/plugin.toml"
            path.parent.mkdir(parents=True)
            path.write_text((ROOT / "plugins/assets/plugin.toml").read_text())
            scenarios.append(("disabled", ("get", "north", "sip_work_orders_get", key_marker),
                              Path(tmp), {}))
            for name, args, cwd, env in scenarios:
                with self.subTest(name=name):
                    p = run(*args, cwd=cwd, rc=1, env=env)
                    self.assertEqual(p.stdout, "")
                    event = parse_stderr(p)
                    check_event(event, expected)
                    self.assertNotIn(key_marker, p.stderr)
                    self.assertNotIn(cap_marker, p.stderr)
                    self.assertNotIn("sip_", p.stderr)
                    self.assertNotIn("North pump", p.stderr)

    def test_trace_failure_does_not_change_result_or_access(self):
        env = {"SIP_DIAGNOSTICS": "trusted", "SIP_DEMO_TRACE": "failed"}
        success = run("get", "north", "sip_assets_get", "A1", env=env)
        self.assertEqual(json.loads(success.stdout), {"id": "A1", "name": "North pump"})
        event = parse_stderr(success)
        self.assertIsNone(event["traceparent"])
        check_event(event, EVENTS["events"]["success"])

        missing = run("get", "north", "sip_assets_get", "absent", rc=1, env=env)
        self.assertEqual(missing.stdout, "")
        event = parse_stderr(missing)
        self.assertIsNone(event["traceparent"])
        check_event(event, EVENTS["events"]["missing"])

        denied = run("get", "north", "sip_assets_get", "A1", rc=1,
                     env={**env, "SIP_DEMO_SESSION": "inactive"})
        self.assertEqual(denied.stdout, "")
        event = parse_stderr(denied)
        self.assertIsNone(event["traceparent"])
        check_event(event, EVENTS["events"]["stale_session"])

    def test_plugin_packages_depend_only_on_sdk(self):
        for folder in [ROOT / "kernel", *sorted((ROOT / "plugins").glob("*"))]:
            if not folder.is_dir():
                continue
            package = (folder / "package.blood").read_text()
            self.assertEqual(re.findall(r'Dep\s*\{\s*name:\s*"([^"]+)"', package), ["sdk"])
            self.assertRegex(package, r'(?m)^\s+caps:\s*\[\s*\]')


if __name__ == "__main__":
    unittest.main(verbosity=2)
