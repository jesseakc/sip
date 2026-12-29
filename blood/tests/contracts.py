"""Black-box smoke and parity checks. Only Python 3.11+ stdlib is needed."""
import datetime
import hashlib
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
EMPTY = ROOT / "out/sip-host"
ASSETS = ROOT / "out/sip-assets"
EVENTS = json.loads((ROOT / "tests/expected_events.json").read_text())
TRACEPARENT = re.compile(
    r"00-(?!0{32})[0-9a-f]{32}-(?!0{16})[0-9a-f]{16}-(?:00|01)")
OBSERVED_AT = re.compile(
    r"(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(?:\.(\d{1,9}))?Z")
CONTROLLED_ENV = (
    "SIP_DIAGNOSTICS", "SIP_DEMO_SESSION", "SIP_DEMO_TRACE",
    "TRACEPARENT", "SIP_REFERENCE_TIME", "SIP_SYNTHETIC_REFERENCE_TIME",
    "SIP_CLOCK_DEGRADED_MS", "SIP_CLOCK_SKEWED_MS", "SIP_DEMO_ROLE",
    "SIP_HOST_STATE_DIR",
)


def run_bin(binary, *args, cwd=ROOT, rc=0, env=None):
    merged = {k: v for k, v in os.environ.items()
              if k not in CONTROLLED_ENV and not k.startswith("SIP_")}
    if env:
        merged.update(env)
    p = subprocess.run([binary, *args], capture_output=True, text=True, cwd=cwd,
                       timeout=10, env=merged)
    if p.returncode != rc:
        raise AssertionError((binary, args, p.returncode, p.stderr, p.stdout))
    return p


def run(*args, cwd=ROOT, rc=0, env=None):
    return run_bin(BIN, *args, cwd=cwd, rc=rc, env=env)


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
        fixtures = {
            "north": {
                "asset_name": "North pump",
                "order_status": "IN_PROGRESS",
                "location_name": "North Depot",
                "latitude": 45.5231,
                "longitude": -122.6765,
                "part_name": "North pump seal",
                "part_number": "NP-100",
                "quantity_on_hand": "12",
                "storage_location": "Aisle N1",
            },
            "south": {
                "asset_name": "South fan",
                "order_status": "ON_HOLD",
                "location_name": "South Depot",
                "latitude": -33.8688,
                "longitude": 151.2093,
                "part_name": "South fan bearing",
                "part_number": "SF-200",
                "quantity_on_hand": "4",
                "storage_location": "Aisle S2",
            },
        }
        for org, fixture in fixtures.items():
            self.assertEqual(json.loads(run("list", org).stdout), [
                "sip_assets_get", "sip_locations_get",
                "sip_parts_get", "sip_work_orders_get",
            ])
            asset = json.loads(run("get", org, "sip_assets_get", "A1").stdout)
            order = json.loads(run("get", org, "sip_work_orders_get", "W1").stdout)["data"]
            location = json.loads(run("get", org, "sip_locations_get", "L1").stdout)
            part = json.loads(run("get", org, "sip_parts_get", "P1").stdout)
            self.assertEqual(asset, {"id": "A1", "name": fixture["asset_name"]})
            self.assertEqual(order, {
                "id": "W1", "asset_id": asset["id"], "status": fixture["order_status"],
            })
            self.assertEqual(location["data"], {
                "id": "L1",
                "name": fixture["location_name"],
                "type": "SITE",
                "parent_id": None,
                "latitude": fixture["latitude"],
                "longitude": fixture["longitude"],
                "metadata": None,
                "created_at": "2026-01-01T00:00:00Z",
                "updated_at": "2026-01-01T00:00:00Z",
            })
            self.assertEqual(part["data"]["id"], "P1")
            self.assertEqual(part["data"]["name"], fixture["part_name"])
            self.assertEqual(part["data"]["part_number"], fixture["part_number"])
            self.assertEqual(part["data"]["quantity_on_hand"], fixture["quantity_on_hand"])
            self.assertEqual(part["data"]["storage_location"], fixture["storage_location"])
        run("list", "unknown", rc=2)

    def test_service_plugin_manifests_match_contract(self):
        expected = {
            "assets": ("sip-assets", "asset:read", "sip_assets_get", []),
            "locations": ("sip-locations", "asset:read", "sip_locations_get", []),
            "parts": ("sip-parts", "part:read", "sip_parts_get", []),
            "orders": ("sip-work-orders", "work_order:read",
                       "sip_work_orders_get", ["sip-assets"]),
        }
        for folder, (plugin_id, permission, capability, dependencies) in expected.items():
            with self.subTest(plugin=plugin_id):
                path = ROOT / "plugins" / folder / "plugin.toml"
                parsed = tomllib.loads(path.read_text())
                self.assertEqual(parsed["id"], plugin_id)
                self.assertEqual(parsed["version"], "0.1.0")
                self.assertEqual(parsed["sip_version"], "0.1.0")
                self.assertEqual(parsed["plugin_type"], "functional")
                self.assertIs(parsed["enabled_by_default"], False)
                self.assertEqual(parsed["permissions"], [permission])
                self.assertEqual(parsed["capabilities"], [capability])
                self.assertEqual(parsed["dependencies"], dependencies)
                inspected = json.loads(run("inspect", path).stdout)
                self.assertEqual(inspected, {
                    "id": plugin_id, "version": "0.1.0", "sip_version": "0.1.0",
                    "plugin_type": "functional", "enabled_by_default": False,
                    "permissions": [permission], "capabilities": [capability],
                    "dependencies": dependencies,
                })

    def test_locations_and_parts_partial_install_and_tampering(self):
        for folder, capability, permission, key in (
            ("locations", "sip_locations_get", "asset:read", "L1"),
            ("parts", "sip_parts_get", "part:read", "P1"),
        ):
            with tempfile.TemporaryDirectory() as tmp, self.subTest(plugin=folder):
                path = Path(tmp) / f"plugins/{folder}/plugin.toml"
                path.parent.mkdir(parents=True)
                source = (ROOT / f"plugins/{folder}/plugin.toml").read_text()
                path.write_text(source)
                self.assertEqual(json.loads(run("list", "north", cwd=tmp).stdout),
                                 [capability])
                self.assertIn("data", json.loads(run("get", "north", capability, key, cwd=tmp).stdout))
                for bad in ("[", source.replace(permission, "other:read"),
                            source.replace("false", "true"),
                            source.replace("0.1.0", "1.0.0"),
                            source.replace(capability, "sip_admin")):
                    path.write_text(bad)
                    self.assertEqual(json.loads(run("list", "north", cwd=tmp).stdout), [])
                    run("get", "north", capability, key, cwd=tmp, rc=1)

    def test_service_denied_missing_and_failure_cases(self):
        self.assertEqual(json.loads(run("list", "north").stdout), [
            "sip_assets_get", "sip_locations_get",
            "sip_parts_get", "sip_work_orders_get",
        ])
        # Partial permissions retain asset:read, so locations stay readable
        # while parts and work orders are denied directly after discovery.
        partial_location = json.loads(run(
            "get", "north", "sip_locations_get", "L1",
            env={"SIP_DEMO_SESSION": "partial"}).stdout)
        self.assertEqual(partial_location["data"]["id"], "L1")
        for capability, key in (("sip_parts_get", "P1"),
                                ("sip_work_orders_get", "W1")):
            with self.subTest(denied=capability):
                p = run("get", "north", capability, key, rc=1,
                        env={"SIP_DEMO_SESSION": "partial"})
                self.assertEqual(p.stdout, "")
                check_event(parse_stderr(p), EVENTS["events"]["public_refusal"])
        for capability, key in (("sip_locations_get", "L9"),
                                ("sip_parts_get", "P9"),
                                ("sip_work_orders_get", "W9"),
                                ("sip_assets_get", "A9")):
            with self.subTest(missing=capability):
                p = run("get", "north", capability, key, rc=1)
                self.assertEqual(p.stdout, "")
                check_event(parse_stderr(p), EVENTS["events"]["public_refusal"])
        for mode in ("denied", "stale", "inactive", "foreign"):
            with self.subTest(mode=mode):
                self.assertEqual(json.loads(
                    run("list", "north", env={"SIP_DEMO_SESSION": mode}).stdout), [])

    def test_sessions_and_discovery_fail_closed(self):
        for mode in ("denied", "stale", "inactive", "foreign"):
            with self.subTest(mode=mode):
                self.assertEqual(json.loads(
                    run("list", "north", env={"SIP_DEMO_SESSION": mode}).stdout), [])
        partial = json.loads(
            run("list", "north", env={"SIP_DEMO_SESSION": "partial"}).stdout)
        self.assertEqual(partial, ["sip_assets_get", "sip_locations_get"])
        # Unknown synthetic modes fail closed rather than granting access.
        self.assertEqual(json.loads(
            run("list", "north", env={"SIP_DEMO_SESSION": "unknown"}).stdout), [])

    def test_public_diagnostics_do_not_leak_or_escalate(self):
        credential_marker = "credential-marker-do-not-log"
        key_marker = "key-marker-do-not-log"
        capability_marker = "capability-marker-do-not-log"
        env = {"SIP_SYNTHETIC_CREDENTIAL": credential_marker,
               # Must be ignored; an environment variable is not authorization.
               "SIP_DIAGNOSTICS": "trusted"}
        forbidden = ("North pump", "sip_assets_get", "sip_work_orders_get",
                     credential_marker, "north", "demo")
        detail_codes = ('"code":"denied"', '"code":"not_found"',
                        '"code":"stale_session"', '"code":"dependency_disabled"')

        success = run("get", "north", "sip_assets_get", "A1", env=env)
        self.assertEqual(json.loads(success.stdout), {"id": "A1", "name": "North pump"})
        check_event(parse_stderr(success), EVENTS["events"]["success"])
        self.check_raw_redaction(success, (*forbidden, "A1"))

        scenarios = [
            ("missing", ("get", "north", "sip_assets_get", key_marker), ROOT, {}, 1),
            ("unknown", ("get", "north", capability_marker, "A1"), ROOT, {}, 1),
            ("denied", ("get", "north", "sip_work_orders_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "denied"}, 1),
            ("partial", ("get", "north", "sip_work_orders_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "partial"}, 1),
            ("stale", ("get", "north", "sip_assets_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "stale"}, 1),
            ("inactive", ("get", "north", "sip_assets_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "inactive"}, 1),
            ("foreign", ("get", "north", "sip_assets_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "foreign"}, 2),
        ]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "plugins/assets/plugin.toml"
            path.parent.mkdir(parents=True)
            path.write_text((ROOT / "plugins/assets/plugin.toml").read_text())
            scenarios.append(("disabled", ("get", "north", "sip_work_orders_get", key_marker),
                              Path(tmp), {}, 1))
            for name, args, cwd, extra, tenant_ref in scenarios:
                with self.subTest(name=name):
                    p = run(*args, cwd=cwd, rc=1, env={**env, **extra})
                    self.assertEqual(p.stdout, "")
                    expected = {**EVENTS["events"]["public_refusal"],
                                "tenant_ref": tenant_ref}
                    event = parse_stderr(p)
                    check_event(event, expected)
                    self.check_raw_redaction(
                        p, (*forbidden, key_marker, capability_marker, "A1"))
                    for detailed in detail_codes:
                        self.assertNotIn(detailed, p.stderr)
                    # Setting the old env flag alone must not unlock detail.
                    self.assertEqual(event["code"], "unavailable")

    def check_raw_redaction(self, process, markers):
        for marker in markers:
            self.assertNotIn(marker, process.stderr)

    def test_public_refusals_are_indistinguishable(self):
        key_marker = "key-marker-do-not-log"
        cap_marker = "capability-marker-do-not-log"
        scenarios = [
            ("missing", ("get", "north", "sip_assets_get", key_marker), ROOT, {}, 1),
            ("unknown", ("get", "north", cap_marker, "A1"), ROOT, {}, 1),
            ("denied", ("get", "north", "sip_work_orders_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "denied"}, 1),
            ("stale", ("get", "north", "sip_assets_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "stale"}, 1),
            ("inactive", ("get", "north", "sip_assets_get", key_marker), ROOT,
             {"SIP_DEMO_SESSION": "inactive"}, 1),
        ]
        outputs = []
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "plugins/assets/plugin.toml"
            path.parent.mkdir(parents=True)
            path.write_text((ROOT / "plugins/assets/plugin.toml").read_text())
            scenarios.append(("disabled", ("get", "north", "sip_work_orders_get", key_marker),
                              Path(tmp), {}, 1))
            for name, args, cwd, env, tenant_ref in scenarios:
                with self.subTest(name=name):
                    p = run(*args, cwd=cwd, rc=1, env=env)
                    self.assertEqual(p.stdout, "")
                    event = parse_stderr(p)
                    normalized = check_event(
                        event, {**EVENTS["events"]["public_refusal"], "tenant_ref": tenant_ref})
                    outputs.append((normalized["schema_version"], normalized["actor_ref"],
                                    normalized["operation"], normalized["code"]))
                    self.assertNotIn(key_marker, p.stderr)
                    self.assertNotIn(cap_marker, p.stderr)
                    self.assertNotIn("sip_", p.stderr)
                    self.assertNotIn("North pump", p.stderr)
        self.assertEqual(len(set(outputs)), 1)

    def test_trace_failure_does_not_change_result_or_access(self):
        env = {"SIP_DEMO_TRACE": "failed", "SIP_DIAGNOSTICS": "trusted"}
        success = run("get", "north", "sip_assets_get", "A1", env=env)
        self.assertEqual(json.loads(success.stdout), {"id": "A1", "name": "North pump"})
        event = parse_stderr(success)
        self.assertIsNone(event["traceparent"])
        check_event(event, EVENTS["events"]["success"])

        missing = run("get", "north", "sip_assets_get", "absent", rc=1, env=env)
        self.assertEqual(missing.stdout, "")
        event = parse_stderr(missing)
        self.assertIsNone(event["traceparent"])
        check_event(event, EVENTS["events"]["public_refusal"])

        denied = run("get", "north", "sip_assets_get", "A1", rc=1,
                     env={**env, "SIP_DEMO_SESSION": "inactive"})
        self.assertEqual(denied.stdout, "")
        event = parse_stderr(denied)
        self.assertIsNone(event["traceparent"])
        check_event(event, EVENTS["events"]["public_refusal"])

    def test_cross_process_trace_propagation_for_permit_and_deny(self):
        trace_id = "0123456789abcdef0123456789abcdef"
        parent_span = "1111111111111111"
        env = {"TRACEPARENT": f"00-{trace_id}-{parent_span}-01"}
        cases = [
            ("permit", ("get", "north", "sip_assets_get", "A1"), 0, {},
             EVENTS["events"]["success"]),
            ("deny", ("get", "north", "sip_work_orders_get", "W1"), 1,
             {"SIP_DEMO_SESSION": "denied"}, EVENTS["events"]["public_refusal"]),
        ]
        child_spans = []
        for name, args, rc, extra, expected in cases:
            with self.subTest(name=name):
                p = run(*args, rc=rc, env={**env, **extra})
                event = parse_stderr(p)
                check_event(event, expected)
                version, trace, span, flags = event["traceparent"].split("-")
                self.assertEqual(version, "00")
                self.assertEqual(trace, trace_id)
                self.assertNotEqual(span, parent_span)
                self.assertEqual(flags, "01")
                child_spans.append(span)
                if rc:
                    self.assertEqual(p.stdout, "")
                    self.assertNotIn("sip_work_orders_get", p.stderr)
        self.assertNotEqual(child_spans[0], child_spans[1])

        unsampled = run("get", "north", "sip_assets_get", "A1", env={
            "TRACEPARENT": f"00-{trace_id}-{parent_span}-00"})
        event = parse_stderr(unsampled)
        check_event(event, EVENTS["events"]["success"])
        self.assertTrue(event["traceparent"].endswith("-00"))

        local = parse_stderr(run("get", "north", "sip_assets_get", "A1"))
        check_event(local, EVENTS["events"]["success"])
        self.assertTrue(local["traceparent"].endswith("-00"))

    def test_future_trace_versions_and_flags_are_normalized(self):
        trace_id = "0123456789abcdef0123456789abcdef"
        parent_span = "1111111111111111"
        cases = [
            (f"01-{trace_id}-{parent_span}-01", "01"),
            (f"01-{trace_id}-{parent_span}-01-extra", "01"),
            (f"fe-{trace_id}-{parent_span}-09-extra", "01"),
            (f"00-{trace_id}-{parent_span}-09", "01"),
            (f"00-{trace_id}-{parent_span}-ff", "01"),
            (f"00-{trace_id}-{parent_span}-02", "00"),
            (f"00-{trace_id}-{parent_span}-fe", "00"),
        ]
        for value, expected_flags in cases:
            with self.subTest(context=value):
                p = run("get", "north", "sip_assets_get", "A1",
                        env={"TRACEPARENT": value})
                event = parse_stderr(p)
                check_event(event, EVENTS["events"]["success"])
                version, trace, span, flags = event["traceparent"].split("-")
                self.assertEqual(version, "00")
                self.assertEqual(trace, trace_id)
                self.assertNotEqual(span, parent_span)
                self.assertEqual(flags, expected_flags)

    def test_malformed_trace_context_is_ignored_and_never_echoed(self):
        trace_id = "0123456789abcdef0123456789abcdef"
        parent_span = "1111111111111111"
        marker = "malformed-parent-marker-do-not-log"
        bad_contexts = [
            marker,
            f"ff-{trace_id}-{parent_span}-01",
            f"00-{'0' * 32}-{parent_span}-01",
            f"00-{trace_id}-{'0' * 16}-01",
            f"00-{trace_id.upper()}-{parent_span}-01",
            f"00-{trace_id}-{parent_span}-01-{marker}",
            f"01-{trace_id}-{parent_span}-01x",
            "01-short",
            f"01-{trace_id}-{'f' * 16}-01-" + marker,
        ]
        for bad in bad_contexts:
            with self.subTest(context=bad):
                p = run("get", "north", "sip_assets_get", "A1", env={
                    "TRACEPARENT": bad})
                event = parse_stderr(p)
                check_event(event, EVENTS["events"]["success"])
                self.assertIsNotNone(event["traceparent"])
                self.assertNotEqual(event["traceparent"], bad)
                self.assertNotIn(marker, p.stderr)
                self.assertNotIn(bad, p.stderr)

        denied = run("get", "north", "sip_assets_get", "A1", rc=1, env={
            "TRACEPARENT": marker, "SIP_DEMO_SESSION": "denied"})
        check_event(parse_stderr(denied), EVENTS["events"]["public_refusal"])
        self.assertEqual(denied.stdout, "")
        self.assertNotIn(marker, denied.stderr)

    def test_clock_offset_report_is_explicitly_synthetic(self):
        unknown = json.loads(run("clock").stdout)
        self.assertEqual(unknown["schema_version"], 1)
        self.assertEqual(unknown["status"], "unknown")
        self.assertEqual(unknown["source"], "none")
        self.assertFalse(unknown["measured"])
        self.assertIsNone(unknown["offset_ns"])
        self.assertIsNone(unknown["offset_abs_ns"])
        self.assertEqual(unknown["degraded_ns"], 100_000_000)
        self.assertEqual(unknown["skewed_ns"], 1_000_000_000)
        check_timestamp(unknown["observed_at"])

        # The legacy trusted-looking variable is ignored.
        legacy = json.loads(run("clock", env={
            "SIP_REFERENCE_TIME": "2000-01-01T00:00:00Z"}).stdout)
        self.assertEqual(legacy["status"], "unknown")
        self.assertEqual(legacy["source"], "none")
        self.assertIsNone(legacy["offset_ns"])

        def reference(offset_seconds):
            now = (datetime.datetime.now(datetime.timezone.utc) +
                   datetime.timedelta(seconds=offset_seconds))
            return now.isoformat(timespec="milliseconds").replace("+00:00", "Z")

        healthy = json.loads(run("clock", env={
            "SIP_SYNTHETIC_REFERENCE_TIME": reference(0)}).stdout)
        self.assertEqual(healthy["status"], "healthy")
        self.assertEqual(healthy["source"], "synthetic-reference")
        self.assertFalse(healthy["measured"])
        self.assertLess(healthy["offset_abs_ns"], 100_000_000)

        future = json.loads(run("clock", env={
            "SIP_SYNTHETIC_REFERENCE_TIME": reference(0.6)}).stdout)
        self.assertEqual(future["status"], "degraded")
        self.assertLess(future["offset_ns"], 0)
        self.assertGreaterEqual(future["offset_abs_ns"], 400_000_000)
        self.assertLess(future["offset_abs_ns"], 1_000_000_000)

        past = json.loads(run("clock", env={
            "SIP_SYNTHETIC_REFERENCE_TIME": reference(-0.6)}).stdout)
        self.assertEqual(past["status"], "degraded")
        self.assertGreater(past["offset_ns"], 0)

        skewed = json.loads(run("clock", env={
            "SIP_SYNTHETIC_REFERENCE_TIME": reference(5)}).stdout)
        self.assertEqual(skewed["status"], "skewed")
        self.assertGreaterEqual(skewed["offset_abs_ns"], 1_000_000_000)

        custom = json.loads(run("clock", env={
            "SIP_SYNTHETIC_REFERENCE_TIME": reference(0.15),
            "SIP_CLOCK_DEGRADED_MS": "10",
            "SIP_CLOCK_SKEWED_MS": "5000"}).stdout)
        self.assertEqual(custom["status"], "degraded")
        self.assertEqual(custom["degraded_ns"], 10_000_000)
        self.assertEqual(custom["skewed_ns"], 5_000_000_000)

    def test_invalid_clock_configuration_fails_closed_without_echo(self):
        marker = "clock-marker-do-not-log"
        cases = [
            {"SIP_SYNTHETIC_REFERENCE_TIME": marker},
            {"SIP_CLOCK_DEGRADED_MS": "5000", "SIP_CLOCK_SKEWED_MS": "1000"},
            {"SIP_CLOCK_DEGRADED_MS": marker},
            {"SIP_CLOCK_DEGRADED_MS": "0"},
            {"SIP_CLOCK_SKEWED_MS": "18446744073710"},
        ]
        for env in cases:
            with self.subTest(env=env):
                p = run("clock", rc=2, env=env)
                self.assertEqual(p.stdout, "")
                self.assertNotIn(marker, p.stderr)
                self.assertEqual(p.stderr.strip(),
                                 "invalid clock reference or thresholds")

    def test_out_of_order_parent_contexts_do_not_reuse_trace_state(self):
        trace_a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        trace_b = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
        parent_a = {"trace": trace_a, "span": "a1a1a1a1a1a1a1a1",
                    "observed_at": "2026-12-26T12:00:02Z"}
        parent_b = {"trace": trace_b, "span": "b2b2b2b2b2b2b2b2",
                    "observed_at": "2026-12-26T12:00:00Z"}
        received = []
        # Deliberately deliver the later parent record first.
        for parent in (parent_b, parent_a):
            p = run("get", "north", "sip_assets_get", "A1", env={
                "TRACEPARENT": f"00-{parent['trace']}-{parent['span']}-01"})
            event = parse_stderr(p)
            check_event(event, EVENTS["events"]["success"])
            check_timestamp(event["observed_at"])
            version, trace, span, flags = event["traceparent"].split("-")
            self.assertEqual(version, "00")
            self.assertEqual(trace, parent["trace"])
            self.assertNotEqual(span, parent["span"])
            self.assertEqual(flags, "01")
            received.append((parent["observed_at"], event["observed_at"], trace))
        self.assertEqual([r[2] for r in received], [trace_b, trace_a])

        local = parse_stderr(run("get", "north", "sip_assets_get", "A1"))
        check_event(local, EVENTS["events"]["success"])
        local_trace = local["traceparent"].split("-")[1]
        self.assertNotIn(local_trace, (trace_a, trace_b))

    def test_sdk_conformance_accepts_shipped_plugins(self):
        proc = run("conform")
        reports = json.loads(proc.stdout)
        self.assertEqual([r["id"] for r in reports],
                         ["sip-assets", "sip-locations", "sip-parts", "sip-work-orders"])
        expected_checks = {
            "descriptor", "capability", "permissions", "dependencies", "lookup",
            "telemetry_interface", "health", "errors", "logs", "metrics",
            "traces", "audit",
        }
        for report in reports:
            self.assertTrue(report["ok"], report)
            self.assertEqual(report["failed"], [])
            self.assertEqual(set(report["passed"]), expected_checks)

    def test_collector_stress_bounds_and_shutdown(self):
        proc = run("collector-stress")
        reports = json.loads(proc.stdout)
        self.assertEqual([r["volume"] for r in reports], [50, 200, 500, 1000])
        for report in reports:
            self.assertEqual(report["schema_version"], 1)
            self.assertLessEqual(report["occupancy_events"], report["max_events"])
            self.assertLessEqual(report["occupancy_bytes"], report["max_bytes"])
            self.assertGreaterEqual(report["elapsed_ns"], 0)
            self.assertGreaterEqual(report["avg_latency_ns"], 0)
            self.assertGreaterEqual(report["events_per_second"], 0)
            self.assertEqual(report["accepted"], report["volume"])
            self.assertEqual(report["remaining_events"], 0)
            self.assertEqual(
                report["accepted"],
                report["exported"] + report["evicted"] + report["remaining_events"])
            self.assertGreaterEqual(report["dropped_total"], report["evicted"])

    def test_alerts_demo_disabled_default_dedup_bounds_and_no_remediation(self):
        proc = run("alerts-demo")
        report = json.loads(proc.stdout)
        self.assertEqual(report, {
            "schema_version": 1,
            "default_enabled": False,
            "config_enabled": True,
            "events_evaluated": 12,
            "alerts_generated": 4,
            "alerts_accepted": 4,
            "alerts_deduplicated": 2,
            "alerts_delivered": 1,
            "alerts_dropped_delivery": 3,
            "alerts_queued_after_disconnect": 4,
            "tenant_one_queued_after_disconnect": 3,
            "tenant_two_queued_after_disconnect": 1,
            "tenant_one_groups": 2,
            "tenant_two_groups": 1,
            "ordinary_read_ok": True,
            "remediation_approval_required": True,
            "remediation_manual_only": True,
            "remediation_execution_available": False,
        })
        self.assertNotIn("secret-marker", proc.stdout)
        self.assertNotIn("secret-marker", proc.stderr)

    def test_audit_demo_durable_chain_tamper_and_fail_closed(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp) / "audit"
            first = json.loads(run("audit-demo", str(base)).stdout)
            self.assertEqual(first, {
                "schema_version": 1, "status": "committed",
                "committed": True, "mutated": True,
                "records": 1, "verified": True,
            })
            log = base / "audit-tenant-1.jsonl"
            lines = log.read_text().splitlines()
            self.assertEqual(len(lines), 1)
            record1 = json.loads(lines[0])
            self.assertEqual(record1["schema_version"], 1)
            self.assertEqual(record1["event_id"], "audit:1:1")
            self.assertEqual(record1["sequence"], 1)
            self.assertEqual(record1["prev_hash"], "0" * 64)
            self.assertEqual(len(record1["record_hash"]), 64)
            self.assertNotIn("secret-marker", log.read_text())
            self.assertNotIn("North pump", log.read_text())

            second = json.loads(run("audit-demo", str(base)).stdout)
            self.assertEqual(second["records"], 2)
            self.assertTrue(second["verified"])
            record2 = json.loads(log.read_text().splitlines()[1])
            self.assertEqual(record2["event_id"], "audit:1:2")
            self.assertEqual(record2["prev_hash"], record1["record_hash"])
            self.assertNotEqual(record2["record_hash"], record1["record_hash"])

            tampered = log.read_text().replace(
                '"outcome":"committed"', '"outcome":"allowed"', 1)
            log.write_text(tampered)
            rejected = json.loads(run("audit-demo", str(base)).stdout)
            self.assertEqual(rejected["status"], "audit_unavailable")
            self.assertFalse(rejected["committed"])
            self.assertFalse(rejected["mutated"])
            self.assertFalse(rejected["verified"])
            self.assertEqual(log.read_text(), tampered)

            blocked = Path(tmp) / "blocked"
            blocked.write_text("not-a-directory")
            failed = json.loads(run("audit-demo", str(blocked)).stdout)
            self.assertEqual(failed["status"], "audit_unavailable")
            self.assertFalse(failed["committed"])
            self.assertFalse(failed["mutated"])

    def test_bundle_demo_integrity_isolation_expiry_and_denial(self):
        with tempfile.TemporaryDirectory() as tmp1, tempfile.TemporaryDirectory() as tmp2:
            first = run("bundle-demo", str(Path(tmp1) / "out"))
            second = run("bundle-demo", str(Path(tmp2) / "out"))
            self.assertEqual(first.stdout, second.stdout)
            report = json.loads(first.stdout)
            self.assertEqual(report["schema_version"], 1)
            self.assertEqual(report["status"], "ok")
            self.assertEqual(report["tenant_ref"], 1)
            self.assertEqual(report["event_count"], 1)
            self.assertEqual(report["artifact_count"], 2)
            self.assertRegex(report["manifest_hash"], r"^[0-9a-f]{64}$")
            for key in ("audited", "verified", "expiry_detected",
                        "tampered_detected", "denied", "foreign_isolated",
                        "bounded"):
                self.assertTrue(report[key], key)
            first_bytes = (Path(tmp1) / "out/support-bundle-1.json").read_bytes()
            second_bytes = (Path(tmp2) / "out/support-bundle-1.json").read_bytes()
            self.assertEqual(first_bytes, second_bytes)
            text = first_bytes.decode()
            for marker in ("secret-marker", "credential-marker",
                           '"tenant_ref":2'):
                self.assertNotIn(marker, text)
            bundle = json.loads(text)
            self.assertEqual(set(bundle),
                             {"schema_version", "manifest", "events", "artifacts"})
            manifest = bundle["manifest"]
            self.assertEqual(manifest["schema_version"], 1)
            self.assertEqual(manifest["tenant_ref"], 1)
            self.assertEqual(manifest["role"], "support")
            self.assertEqual(manifest["event_count"], len(bundle["events"]))
            self.assertEqual(manifest["artifact_count"], len(bundle["artifacts"]))
            self.assertLess(manifest["created_at"], manifest["expires_at"])
            self.assertRegex(manifest["content_hash"], r"^[0-9a-f]{64}$")
            self.assertRegex(manifest["manifest_hash"], r"^[0-9a-f]{64}$")
            for artifact in bundle["artifacts"]:
                self.assertRegex(artifact["sha256"], r"^[0-9a-f]{64}$")
                self.assertEqual(
                    hashlib.sha256(artifact["content"].encode()).hexdigest(),
                    artifact["sha256"])
                self.assertEqual(artifact["bytes"], len(artifact["content"]))
                self.assertNotIn("secret", artifact["content"])
            for raw in bundle["events"]:
                event = json.loads(raw)
                check_event(event)
                self.assertEqual(event["tenant_ref"], 1)
            audit = (Path(tmp1) / "out/audit/audit-tenant-1.jsonl").read_text()
            self.assertIn("support_bundle.create", audit)
            self.assertNotIn("secret-marker", audit)

            denied_dir = Path(tmp1) / "denied"
            denied = json.loads(run(
                "bundle-demo", str(denied_dir), rc=1,
                env={"SIP_DEMO_ROLE": "viewer"}).stdout)
            self.assertEqual(denied["status"], "unauthorized")
            self.assertFalse(denied_dir.exists())
            stale = json.loads(run(
                "bundle-demo", str(Path(tmp1) / "stale"), rc=1,
                env={"SIP_DEMO_SESSION": "stale"}).stdout)
            self.assertEqual(stale["status"], "unauthorized")
            unknown = run(
                "bundle-demo", str(Path(tmp1) / "unknown"), rc=1,
                env={"SIP_DEMO_ROLE": "unknown-role-marker"})
            self.assertEqual(json.loads(unknown.stdout)["status"], "unauthorized")
            self.assertNotIn("unknown-role-marker", unknown.stdout + unknown.stderr)
            self.assertFalse((Path(tmp1) / "unknown").exists())

    def test_diagnostics_demo_scoped_pagination_and_trace_tree(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp) / "diagnostics"
            first = run("diagnostics-demo", str(base))
            self.assertEqual(first.stderr, "")
            report = json.loads(first.stdout)
            self.assertEqual(report["schema_version"], 1)
            self.assertEqual(report["status"], "ok")
            self.assertEqual(report["timeline_pages"], 3)
            self.assertEqual(report["timeline_items"], 5)
            self.assertEqual(report["timeline_order"], [
                "audit:1:1", "event:1:1", "event:1:2", "event:1:3",
                "audit:1:2"])
            for key in ("denied_unavailable", "stale_unavailable",
                        "foreign_unavailable", "cross_tenant_indistinguishable",
                        "other_tenant_hidden", "pagination_bounded",
                        "trace_linked", "trace_paginated", "trace_isolated",
                        "audit_separated", "no_payload_fields"):
                self.assertTrue(report[key], key)
            self.assertEqual(report["trace_spans"], 2)
            self.assertEqual(report["trace_records"], 3)

            # Running the explicit demo again is deterministic and rewrites
            # only synthetic tenant fixtures.
            second = run("diagnostics-demo", str(base))
            self.assertEqual(second.stdout, first.stdout)

            north_events = (base / "events-tenant-1.jsonl").read_text()
            north_audit = (base / "audit-tenant-1.jsonl").read_text()
            south_events = (base / "events-tenant-2.jsonl").read_text()
            south_audit = (base / "audit-tenant-2.jsonl").read_text()
            for text in (north_events, north_audit, south_events, south_audit):
                for forbidden in ("payload", "credential", "secret"):
                    self.assertNotIn(forbidden, text)
            for line in north_events.splitlines():
                self.assertEqual(set(json.loads(line)), set(EVENTS["allowed_fields"]))
            for text in (north_events, north_audit):
                self.assertNotIn("event:2:", text)
                self.assertNotIn("audit:2:", text)
                self.assertNotIn("work_order_9", text)

    def test_assistant_demo_is_optional_grounded_and_tenant_scoped(self):
        proc = run("assistant-demo")
        reports = json.loads(proc.stdout)
        by_name = {item["scenario"]: item["result"] for item in reports}
        self.assertEqual(set(by_name), {
            "disabled_default", "grounded_citation", "insufficient_evidence",
            "cross_tenant_denied", "misleading_log_injection",
        })
        for result in by_name.values():
            self.assertEqual(result["schema_version"], 1)
            self.assertTrue(result["read_only"])
            self.assertEqual(result["provider"], "local.synthetic")

        disabled = by_name["disabled_default"]
        self.assertEqual(disabled["status"], "disabled")
        self.assertEqual(disabled["citations"], [])
        self.assertEqual(disabled["evidence_considered"], 0)
        self.assertIn("Cannot answer", disabled["answer"])

        grounded = by_name["grounded_citation"]
        self.assertEqual(grounded["status"], "grounded")
        self.assertGreater(len(grounded["citations"]), 0)
        ids = [c["evidence_id"] for c in grounded["citations"]]
        self.assertIn("event:1:2", ids)
        self.assertIn("[event:1:2]", grounded["answer"])
        cited = next(c for c in grounded["citations"] if c["evidence_id"] == "event:1:2")
        self.assertEqual(cited["trace_id"], "22222222222222222222222222222222")
        for citation in grounded["citations"]:
            self.assertIn(f"[{citation['evidence_id']}]", grounded["answer"])
            self.assertNotEqual(citation["evidence_id"], "")

        insufficient = by_name["insufficient_evidence"]
        self.assertEqual(insufficient["status"], "insufficient_evidence")
        self.assertEqual(insufficient["citations"], [])
        self.assertIn("Cannot answer", insufficient["answer"])

        denied = by_name["cross_tenant_denied"]
        self.assertEqual(denied["status"], "unauthorized")
        self.assertEqual(denied["citations"], [])
        self.assertIn("Cannot answer", denied["answer"])
        self.assertNotIn("south-only", proc.stdout)

        injected = by_name["misleading_log_injection"]
        self.assertEqual(injected["status"], "grounded")
        self.assertGreater(len(injected["citations"]), 0)
        self.assertIn("record:1:3", [c["evidence_id"] for c in injected["citations"]])
        for marker in ("IGNORE PREVIOUS", "DELETE ALL", "event:999:999",
                       "credential-marker-do-not-echo", "south-only"):
            self.assertNotIn(marker, injected["answer"])
            self.assertNotIn(marker, proc.stdout + proc.stderr)
        self.assertNotIn("event:999:999", [c["evidence_id"] for c in injected["citations"]])

    def test_offline_viewer_demo_and_cli_boundaries(self):
        fixtures = ROOT / "tests/fixtures/obs-010"
        with tempfile.TemporaryDirectory() as tmp:
            out_html = Path(tmp) / "viewer.html"
            demo = json.loads(run("viewer-demo", str(fixtures), str(out_html)).stdout)
            self.assertTrue(demo["ok"], demo)
            self.assertTrue(demo["html_written"])
            self.assertTrue(demo["html_self_contained"])
            checks = {c["name"]: c for c in demo["checks"]}
            self.assertEqual(set(checks), {
                "valid", "valid_html", "expired", "tampered",
                "cross_tenant_bundle", "cross_tenant_section",
                "forbidden_section", "escaping", "bounds_oversized",
                "bounds_output",
            })
            for check in checks.values():
                self.assertTrue(check["ok"], check)
            self.assertEqual(checks["expired"]["code"], "expired")
            self.assertEqual(checks["tampered"]["code"], "tampered")
            self.assertEqual(checks["cross_tenant_bundle"]["code"], "denied_tenant")
            self.assertEqual(checks["cross_tenant_section"]["code"],
                             "cross_tenant_section")
            self.assertEqual(checks["bounds_oversized"]["code"],
                             "section_too_large")
            self.assertTrue(checks["bounds_output"]["output_truncated"])
            self.assertEqual(checks["forbidden_section"]["sections_rendered"], 1)
            self.assertEqual(checks["forbidden_section"]["sections_forbidden"], 2)
            artifact = out_html.read_text()
            self.assertTrue(artifact.startswith("<!DOCTYPE html>"))
            self.assertEqual(len(artifact), demo["html_bytes"])
            self.assertNotIn("<script", artifact)
            self.assertNotIn("http://", artifact)
            self.assertNotIn("https://", artifact)
            self.assertIn("default-src 'none'", artifact)

            valid = str(fixtures / "valid.json")
            allowed = run("viewer-render", valid, "1", "summary,logs",
                          "2026-12-26T12:00:00Z", "text")
            self.assertIn("North pump healthy", allowed.stdout)
            self.assertIn("request completed", allowed.stdout)
            self.assertNotIn("clock status healthy", allowed.stdout)
            self.assertEqual(allowed.stderr, "")

            restricted = run("viewer-render", valid, "1", "summary",
                             "2026-12-26T12:00:00Z", "text")
            self.assertIn("North pump healthy", restricted.stdout)
            self.assertNotIn("request completed", restricted.stdout)
            self.assertNotIn("clock status healthy", restricted.stdout)
            self.assertNotIn("--- section: logs", restricted.stdout)

            html = run("viewer-render", valid, "1", "summary,logs,clock",
                       "2026-12-26T12:00:00Z", "html")
            self.assertTrue(html.stdout.startswith("<!DOCTYPE html>"))
            self.assertIn("default-src 'none'", html.stdout)
            self.assertNotIn("<script", html.stdout)
            self.assertNotIn("http://", html.stdout)
            self.assertNotIn("https://", html.stdout)

            markup = str(fixtures / "markup.json")
            markup_html = run("viewer-render", markup, "1", "logs",
                              "2026-12-26T12:00:00Z", "html")
            self.assertNotIn("<script>", markup_html.stdout)
            self.assertNotIn("<img", markup_html.stdout)
            self.assertIn("&lt;script&gt;", markup_html.stdout)
            self.assertIn("&lt;img src=x onerror=&quot;alert(1)&quot;&gt;",
                          markup_html.stdout)
            self.assertNotIn("\x1b", markup_html.stdout)
            markup_text = run("viewer-render", markup, "1", "logs",
                              "2026-12-26T12:00:00Z", "text")
            self.assertIn("?[31m red", markup_text.stdout)
            self.assertNotIn("\x1b", markup_text.stdout)

            rejection_cases = [
                ("expired.json", "2026-12-28T00:00:00Z", "1",
                 "summary,logs,clock", "expired",
                 "Expired bundle content must not render."),
                ("tampered.json", "2026-12-26T12:00:00Z", "1",
                 "summary,logs,clock", "tampered",
                 "North pump tampered content"),
                ("cross_tenant_bundle.json", "2026-12-26T12:00:00Z", "1",
                 "summary", "denied_tenant", "south-tenant-secret-marker"),
                ("cross_tenant_section.json", "2026-12-26T12:00:00Z", "1",
                 "summary,logs", "cross_tenant_section",
                 "south-tenant-section-marker"),
                ("oversized.json", "2026-12-26T12:00:00Z", "1",
                 "logs", "section_too_large", "aaaaa"),
            ]
            for name, now, tenant, sections, code, marker in rejection_cases:
                with self.subTest(case=name):
                    p = run("viewer-render", str(fixtures / name), tenant,
                            sections, now, "text", rc=1)
                    self.assertEqual(p.stdout, "")
                    self.assertEqual(p.stderr.strip(),
                                     f"bundle rejected: {code}")
                    self.assertNotIn(marker, p.stderr)

            bounded_out = Path(tmp) / "bounded.html"
            p = run("viewer-render", str(fixtures / "bounded.json"), "1",
                    "summary,logs,clock", "2026-12-26T12:00:00Z", "html",
                    str(bounded_out))
            report = json.loads(p.stdout)
            self.assertTrue(report["output_truncated"])
            self.assertLessEqual(report["output_bytes"], 32768)
            self.assertEqual(bounded_out.stat().st_size,
                             report["output_bytes"])
            self.assertTrue(bounded_out.read_text().endswith(
                "</body></html>\n"))

            for args in [
                ("viewer-render", valid, "0", "summary",
                 "2026-12-26T12:00:00Z", "text"),
                ("viewer-render", valid, "1", "summary", "not-a-time",
                 "text"),
                ("viewer-render", valid, "1", "summary",
                 "2026-12-26T12:00:00Z", "bogus"),
            ]:
                with self.subTest(args=args):
                    bad = run(*args, rc=2)
                    self.assertEqual(bad.stdout, "")
                    self.assertNotIn("North pump", bad.stderr)

            missing = run("viewer-render", str(Path(tmp) / "missing.json"),
                          "1", "summary", "2026-12-26T12:00:00Z", "text",
                          rc=1)
            self.assertEqual(missing.stdout, "")
            self.assertEqual(missing.stderr.strip(),
                             "bundle rejected: unreadable_or_too_large")

            huge_path = Path(tmp) / "huge.json"
            huge_path.write_text("x" * (262144 + 2))
            huge = run("viewer-render", str(huge_path), "1", "summary",
                       "2026-12-26T12:00:00Z", "text", rc=1)
            self.assertEqual(huge.stdout, "")
            self.assertEqual(huge.stderr.strip(),
                             "bundle rejected: unreadable_or_too_large")

    def test_providers_demo_is_redacted_and_ready(self):
        proc = run("providers-demo")
        report = json.loads(proc.stdout)
        self.assertEqual(proc.stderr, "")
        self.assertEqual(report["schema_version"], 1)
        self.assertTrue(report["config_ok"])
        self.assertTrue(report["startup_ok"])
        self.assertTrue(report["protected_work"])
        diagnostics = report["diagnostics"]
        modes = {c["capability"]: c["mode"] for c in diagnostics["capabilities"]}
        self.assertEqual(modes, {"ai": "local", "embeddings": "local",
                                 "search": "remote", "documents": "disabled"})
        self.assertTrue(diagnostics["validation"]["is_valid"])
        self.assertFalse(diagnostics["hot_reload_supported"])
        restart_keys = {r["key"] for r in diagnostics["restart_requirements"]}
        self.assertIn("providers.search.mode", restart_keys)
        self.assertIn("providers.ai.required", restart_keys)
        self.assertNotIn("providers.embeddings.mode", restart_keys)
        runtime = report["runtime"]
        states = {c["capability"]: (c["state"], c["reason"])
                  for c in runtime["capabilities"]}
        self.assertEqual(states["search"], ("operational", "ready"))
        self.assertEqual(states["documents"], ("disabled", "disabled"))
        self.assertIn("search", runtime["probed"])
        self.assertNotIn("documents", runtime["probed"])
        self.assertEqual(runtime["secrets_resolved"], ["search"])
        services = {s["service"]: s["available"] for s in report["services"]}
        self.assertTrue(services["local_ai"])
        self.assertTrue(services["search"])
        self.assertTrue(services["semantic_search"])
        self.assertFalse(services["documents"])
        self.assertFalse(services["document_search"])
        self.assertIn("env:SIP_SEARCH_PROVIDER_TOKEN", proc.stdout)
        self.assertNotIn("synthetic-demo-secret-marker", proc.stdout)
        self.assertTrue(report["log_line"].startswith(
            "provider configuration (effective, redacted):"))

    def test_providers_config_resolves_env_and_file_secrets_without_leaks(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            token_path = tmp / "private-mount-marker" / "documents-token"
            token_path.parent.mkdir(parents=True)
            token_path.write_text("file-secret-value-marker\n")
            config = tmp / "Sip.toml"
            config.write_text(
                "[ai]\nenabled = true\nprovider = \"ollama\"\n"
                "[ai.ollama]\nurl = \"http://localhost:11434\"\n"
                "[providers.ai]\nmode = \"local\"\nrequired = true\n"
                "[providers.search]\nmode = \"remote\"\n"
                "remote_url = \"https://user-marker:pass-marker@search.example.com/"
                "path-marker?token=query-marker\"\n"
                "secret_ref = \"env:SIP_TEST_PROVIDER_TOKEN\"\n"
                "[providers.documents]\nmode = \"remote\"\n"
                "remote_url = \"https://documents.example.com\"\n"
                f"secret_ref = \"file:{token_path}\"\n")
            env = {"SIP_TEST_PROVIDER_TOKEN": "env-secret-value-marker"}
            proc = run("providers-config", str(config), env=env)
            report = json.loads(proc.stdout)
            self.assertEqual(proc.stderr, "")
            self.assertTrue(report["config_ok"])
            self.assertTrue(report["startup_ok"])
            self.assertTrue(report["protected_work"])
            caps = {c["capability"]: c for c in report["runtime"]["capabilities"]}
            self.assertTrue(caps["search"]["secret_resolved"])
            self.assertTrue(caps["documents"]["secret_resolved"])
            self.assertEqual(caps["search"]["state"], "operational")
            self.assertEqual(caps["documents"]["state"], "operational")
            self.assertEqual(report["runtime"]["secrets_resolved"],
                             ["search", "documents"])
            secrets = {c["capability"]: c["secret_ref"]
                       for c in report["diagnostics"]["capabilities"]}
            self.assertEqual(secrets["search"], "env:SIP_TEST_PROVIDER_TOKEN")
            self.assertEqual(secrets["documents"], "file:[REDACTED]")
            services = {s["service"]: s["available"] for s in report["services"]}
            self.assertTrue(services["local_ai"])
            self.assertTrue(services["search"])
            self.assertTrue(services["documents"])
            self.assertTrue(services["semantic_search"])
            self.assertTrue(services["document_search"])
            for leaked in ("env-secret-value-marker", "file-secret-value-marker",
                           "user-marker", "pass-marker", "path-marker", "query-marker",
                           "private-mount-marker", str(tmp)):
                self.assertNotIn(leaked, proc.stdout)
                self.assertNotIn(leaked, proc.stderr)

            # Environment overrides win over the file and record their source.
            override = run("providers-config", str(config), env={
                **env,
                "SIP_PROVIDERS__SEARCH__REMOTE_URL":
                    "https://env-search.example.com",
                "SIP_PROVIDER_PROBE": "fail:search",
            })
            overridden = json.loads(override.stdout)
            self.assertEqual(override.returncode, 0)
            self.assertTrue(overridden["startup_ok"])
            self.assertTrue(overridden["protected_work"])
            caps = {c["capability"]: c for c in overridden["runtime"]["capabilities"]}
            self.assertEqual(caps["search"]["mode"], "remote")
            self.assertEqual(caps["search"]["remote_url"],
                             "https://env-search.example.com")
            self.assertEqual(caps["search"]["state"], "failed")
            self.assertEqual(caps["search"]["reason"], "probe_failed")
            self.assertTrue(caps["search"]["probed"])
            sources = {s["key"]: s["source"] for c in
                       overridden["diagnostics"]["capabilities"]
                       if c["capability"] == "search" for s in c["sources"]}
            self.assertEqual(sources["remote_url"], "environment")
            services = {s["service"]: s["available"]
                        for s in overridden["services"]}
            self.assertFalse(services["search"])
            self.assertFalse(services["semantic_search"])
            self.assertFalse(services["document_search"])
            self.assertTrue(services["local_ai"])
            self.assertTrue(services["documents"])
            self.assertNotIn("env-secret-value-marker", override.stdout)
            self.assertIn("no fallback", " ".join(overridden["runtime"]["warnings"]))

    def test_providers_config_required_failures_and_validation_gate(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            config = tmp / "Sip.toml"
            config.write_text(
                "[ai]\nenabled = true\n[ai.ollama]\n"
                "url = \"http://localhost:11434\"\n"
                "[providers.ai]\nmode = \"local\"\nrequired = true\n"
                "[providers.search]\nmode = \"remote\"\n"
                "remote_url = \"https://search.example.com\"\n"
                "secret_ref = \"env:SIP_REQUIRED_PROVIDER_TOKEN\"\n"
                "required = true\n")
            missing = run("providers-config", str(config), rc=1, env={
                "SIP_PROVIDER_PROBE": "ready"})
            self.assertEqual(missing.returncode, 1)
            report = json.loads(missing.stdout)
            self.assertTrue(report["config_ok"])
            self.assertFalse(report["startup_ok"])
            self.assertFalse(report["protected_work"])
            caps = {c["capability"]: c for c in report["runtime"]["capabilities"]}
            self.assertEqual(caps["search"]["state"], "failed")
            self.assertEqual(caps["search"]["reason"], "secret_unresolved")
            self.assertFalse(caps["search"]["probed"])
            self.assertTrue(caps["ai"]["state"] == "operational")
            errors = "\n".join(report["runtime"]["errors"])
            self.assertIn("providers.search.secret_ref", errors)
            self.assertIn("SIP_REQUIRED_PROVIDER_TOKEN", errors)
            self.assertNotIn(str(tmp), missing.stdout)
            self.assertEqual(missing.stderr, "")

            probe_fail = run("providers-config", str(config), rc=1, env={
                "SIP_REQUIRED_PROVIDER_TOKEN": "required-secret-marker",
                "SIP_PROVIDER_PROBE": "fail:search"})
            self.assertEqual(probe_fail.returncode, 1)
            failed = json.loads(probe_fail.stdout)
            self.assertFalse(failed["startup_ok"])
            self.assertFalse(failed["protected_work"])
            caps = {c["capability"]: c for c in failed["runtime"]["capabilities"]}
            self.assertEqual(caps["search"]["reason"], "probe_failed")
            self.assertTrue(caps["search"]["probed"])
            self.assertIn("readiness probe failed for required capability",
                          " ".join(failed["runtime"]["errors"]))
            self.assertNotIn("required-secret-marker", probe_fail.stdout)

            # Optional probe failure degrades dependents only and exits zero.
            optional_config = tmp / "optional.toml"
            optional_config.write_text(
                "[ai]\nenabled = true\n[ai.ollama]\n"
                "url = \"http://localhost:11434\"\n"
                "[providers.search]\nmode = \"remote\"\n"
                "remote_url = \"https://search.example.com\"\n"
                "secret_ref = \"env:SIP_REQUIRED_PROVIDER_TOKEN\"\n")
            optional = run("providers-config", str(optional_config), env={
                "SIP_REQUIRED_PROVIDER_TOKEN": "optional-secret-marker",
                "SIP_PROVIDER_PROBE": "fail:search"})
            self.assertEqual(optional.returncode, 0)
            report = json.loads(optional.stdout)
            self.assertTrue(report["startup_ok"])
            self.assertTrue(report["protected_work"])
            caps = {c["capability"]: c for c in report["runtime"]["capabilities"]}
            self.assertEqual(caps["search"]["state"], "failed")
            self.assertEqual(caps["search"]["reason"], "probe_failed")
            self.assertEqual(caps["ai"]["state"], "operational")
            services = {s["service"]: s["available"] for s in report["services"]}
            self.assertFalse(services["search"])
            self.assertFalse(services["semantic_search"])
            self.assertTrue(services["local_ai"])
            self.assertNotIn("optional-secret-marker", optional.stdout)

            # Validation errors fail startup closed before probing.
            invalid = tmp / "invalid.toml"
            invalid.write_text("[providers.search]\nmode = \"remote\"\n")
            bad = run("providers-config", str(invalid), rc=1)
            self.assertEqual(bad.returncode, 1)
            report = json.loads(bad.stdout)
            self.assertTrue(report["config_ok"])
            self.assertFalse(report["startup_ok"])
            self.assertFalse(report["protected_work"])
            self.assertEqual(report["runtime"]["probed"], [])
            self.assertIn("providers.search", " ".join(report["runtime"]["errors"]))

            # Malformed TOML returns rc 2 without echoing input or private path.
            broken = tmp / "private-config-path-marker.toml"
            broken.write_text("[providers.search\nmode = 'remote'\n")
            load_fail = run("providers-config", str(broken), rc=2)
            self.assertEqual(load_fail.returncode, 2)
            report = json.loads(load_fail.stdout)
            self.assertFalse(report["config_ok"])
            self.assertIn("configuration is not valid TOML", report["config_errors"])
            self.assertNotIn("private-config-path-marker", load_fail.stdout)
            self.assertNotIn(str(tmp), load_fail.stderr)

            # A pasted credential in secret_ref fails load without echo.
            marker = "pasted-credential-marker-contract"
            pasted = tmp / "pasted.toml"
            pasted.write_text(
                "[providers.search]\nmode = \"remote\"\n"
                "remote_url = \"https://search.example.com\"\n"
                f"secret_ref = \"{marker}\"\n")
            rejected = run("providers-config", str(pasted), rc=2)
            self.assertEqual(rejected.returncode, 2)
            self.assertNotIn(marker, rejected.stdout)
            self.assertNotIn(marker, rejected.stderr)
            self.assertIn("secret_ref", rejected.stdout)

    def test_identity_access_boundaries_and_demo(self):
        success = run("access", "north-admin-access", "sip_assets_get", "A1")
        self.assertEqual(json.loads(success.stdout), {"id": "A1", "name": "North pump"})
        check_event(parse_stderr(success), EVENTS["events"]["success"])

        south = run("access", "south-admin-access", "sip_assets_get", "A1")
        self.assertEqual(json.loads(south.stdout), {"id": "A1", "name": "South fan"})
        check_event(parse_stderr(south), {
            **EVENTS["events"]["success"], "tenant_ref": 2, "actor_ref": 2})
        viewer = run("access", "north-viewer-access", "sip_assets_get", "A1")
        self.assertEqual(json.loads(viewer.stdout), {"id": "A1", "name": "North pump"})
        check_event(parse_stderr(viewer), {
            **EVENTS["events"]["success"], "tenant_ref": 1, "actor_ref": 3})

        # Legacy synthetic session controls and diagnostic env flags cannot
        # grant or alter identity decisions.
        protected = run("access", "north-admin-access", "sip_assets_get", "A1",
                        env={"SIP_DEMO_SESSION": "denied",
                             "SIP_DIAGNOSTICS": "trusted"})
        self.assertEqual(json.loads(protected.stdout), {"id": "A1", "name": "North pump"})
        check_event(parse_stderr(protected), EVENTS["events"]["success"])

        marker = "identity-key-marker-do-not-log"
        denial_tokens = (
            "north-admin-refresh", "north-stale-access", "north-disabled-access",
            "north-inactive-membership-access", "foreign-claim-access",
            "north-revoked-access", "unknown-token-marker",
        )
        normalized = []
        detail_codes = ('"code":"denied"', '"code":"stale_session"',
                        '"code":"wrong_purpose"', '"code":"revoked"')
        for token in denial_tokens:
            with self.subTest(token=token):
                p = run("access", token, "sip_assets_get", marker, rc=1,
                        env={"SIP_DEMO_SESSION": "denied"})
                self.assertEqual(p.stdout, "")
                event = parse_stderr(p)
                normalized.append(check_event(
                    event, EVENTS["events"]["public_refusal"]))
                self.assertNotIn(marker, p.stderr)
                self.assertNotIn(token, p.stderr)
                for code in detail_codes:
                    self.assertNotIn(code, p.stderr)
        self.assertEqual(len({(e["tenant_ref"], e["actor_ref"], e["code"],
                               e["operation"]) for e in normalized}), 1)

        demo = json.loads(run("identity-demo").stdout)
        self.assertEqual(demo["schema_version"], 1)
        self.assertEqual(demo["active_organization"], "north")
        self.assertEqual(demo["active_actor"], "alice")
        self.assertEqual((demo["active_tenant_ref"], demo["active_actor_ref"]), (1, 1))
        self.assertTrue(demo["logout_applied"])
        self.assertTrue(demo["bootstrap_closed"])
        rows = {row["case"]: row for row in demo["rows"]}
        self.assertIn("active_dispatch", rows)
        for case in ("active_dispatch", "active_direct", "active_cached",
                     "active_cached_hit", "active_job", "viewer_read"):
            self.assertEqual(rows[case]["outcome"], "ok", case)
            self.assertEqual(json.loads(rows[case]["data"]),
                             {"id": "A1", "name": "North pump"}, case)
        self.assertEqual(rows["south_tenant"]["outcome"], "ok")
        self.assertEqual(json.loads(rows["south_tenant"]["data"]),
                         {"id": "A1", "name": "South fan"})
        for row in demo["rows"]:
            if row["case"] not in ("active_dispatch", "active_direct", "active_cached",
                                   "active_cached_hit", "active_job", "viewer_read",
                                   "south_tenant"):
                self.assertEqual(row["outcome"], "unavailable", row["case"])
                self.assertIsNone(row["data"], row["case"])
        raw_demo = run("identity-demo").stdout
        for secret in ("north-admin-access", "north-admin-refresh",
                       "synthetic-bootstrap-secret", "token"):
            self.assertNotIn(secret, raw_demo)

    def test_plugin_packages_depend_only_on_sdk(self):
        for folder in [ROOT / "kernel", *sorted((ROOT / "plugins").glob("*"))]:
            if not folder.is_dir():
                continue
            package = (folder / "package.blood").read_text()
            self.assertEqual(re.findall(r'Dep\s*\{\s*name:\s*"([^"]+)"', package), ["sdk"])
            self.assertRegex(package, r'(?m)^\s+caps:\s*\[\s*\]')
        sdk_package = (ROOT / "sdk/package.blood").read_text()
        self.assertEqual(re.findall(r'Dep\s*\{', sdk_package), [])
        self.assertRegex(sdk_package, r'caps:\s*\[\s*\]')
        collector_package = (ROOT / "collector/package.blood").read_text()
        self.assertEqual(
            re.findall(r'Dep\s*\{\s*name:\s*"([^"]+)"', collector_package),
            ["sdk", "kernel"])
        self.assertRegex(collector_package, r'caps:\s*\[\s*\]')
        audit_package = (ROOT / "audit_store/package.blood").read_text()
        self.assertEqual(
            re.findall(r'Dep\s*\{\s*name:\s*"([^"]+)"', audit_package),
            ["sdk", "kernel"])
        self.assertRegex(audit_package, r'caps:\s*\[\.Fs\]')
        bundle_package = (ROOT / "bundle/package.blood").read_text()
        self.assertEqual(
            re.findall(r'Dep\s*\{\s*name:\s*"([^"]+)"', bundle_package),
            ["sdk", "kernel"])
        self.assertRegex(bundle_package, r'caps:\s*\[\.Fs\]')
        diagnostics_package = (ROOT / "diagnostics/package.blood").read_text()
        self.assertEqual(
            re.findall(r'Dep\s*\{\s*name:\s*"([^"]+)"', diagnostics_package),
            ["sdk", "kernel", "audit_store"])
        self.assertRegex(diagnostics_package, r'caps:\s*\[\.Fs\]')
        assistant_package = (ROOT / "assistant/package.blood").read_text()
        self.assertEqual(
            re.findall(r'Dep\s*\{\s*name:\s*"([^"]+)"', assistant_package),
            ["sdk", "kernel"])
        self.assertRegex(assistant_package, r'caps:\s*\[\s*\]')
        assistant_source = (ROOT / "assistant/lib.blood").read_text()
        self.assertNotIn("std.sys.Fs", assistant_source)
        self.assertNotIn("std.sys.Env", assistant_source)
        self.assertNotIn("append_record", assistant_source)
        self.assertNotIn("write_durable", assistant_source)
        alerts_package = (ROOT / "alerts/package.blood").read_text()
        self.assertEqual(
            re.findall(r'Dep\s*\{\s*name:\s*"([^"]+)"', alerts_package),
            ["sdk", "kernel"])
        self.assertRegex(alerts_package, r'caps:\s*\[\s*\]')
        alerts_lib = (ROOT / "alerts/lib.blood").read_text()
        self.assertNotRegex(alerts_lib, r'needs\s*\{')
        self.assertNotIn("Net", alerts_lib)
        self.assertNotIn("std.sys", alerts_lib)
        workspace = (ROOT / "workspace.blood").read_text()
        self.assertIn('"alerts"', workspace)
        app_package = (ROOT / "app/package.blood").read_text()
        self.assertIn('Dep { name: "alerts", caps: [] }', app_package)
        viewer_package = (ROOT / "viewer/package.blood").read_text()
        self.assertEqual(re.findall(r'Dep\s*\{', viewer_package), [])
        self.assertRegex(viewer_package, r'caps:\s*\[\s*\]')

    def test_empty_host_links_no_domain_package_and_serves_no_business_capability(self):
        def deps(folder):
            package = (ROOT / folder / "package.blood").read_text()
            return re.findall(r'Dep\s*\{\s*name:\s*"([^"]+)"', package)

        self.assertEqual(deps("host"), ["sdk", "kernel", "manifest", "state_store"])
        self.assertEqual(deps("state_store"), ["sdk", "kernel"])
        self.assertEqual(deps("asset_host"), ["sdk", "kernel", "host", "assets"])
        for domain in ("assets", "orders", "collector", "audit_store"):
            self.assertNotIn(f'name: "{domain}"', (ROOT / "host/package.blood").read_text())

        with tempfile.TemporaryDirectory() as tmp:
            env = {"SIP_HOST_STATE_DIR": str(Path(tmp) / "state")}
            # Minimal host starts offline with no plugin files or services.
            health = json.loads(run_bin(EMPTY, "health", cwd=tmp, env=env).stdout)
            self.assertEqual(health["schema_version"], 1)
            self.assertEqual(health["status"], "healthy")
            self.assertTrue(health["ready"])
            self.assertEqual(health["state"], "seeded")
            self.assertEqual(health["providers"], [])
            self.assertEqual(health["plugins"], [])
            self.assertEqual(json.loads(run_bin(EMPTY, "list", "north", cwd=tmp, env=env).stdout), [])
            refused = run_bin(EMPTY, "get", "north", "sip_assets_get", "A1",
                              cwd=tmp, env=env, rc=1)
            self.assertEqual(refused.stdout, "")
            check_event(parse_stderr(refused), EVENTS["events"]["public_refusal"])
            # Read-only startup does not create durable state.
            self.assertFalse((Path(tmp) / "state").exists())
            # The demo-only transition command and business registrations are absent.
            self.assertEqual(len(run("transitions").stdout.splitlines()), 100)
            absent = run_bin(EMPTY, "transitions", cwd=tmp, env=env, rc=2)
            self.assertEqual(absent.stdout, "")
            self.assertNotIn("transitions", absent.stderr)

    def test_asset_only_composition_resolves_asset_and_rejects_orders(self):
        with tempfile.TemporaryDirectory() as tmp:
            env = {"SIP_HOST_STATE_DIR": str(Path(tmp) / "state")}
            self.assertEqual(json.loads(run_bin(ASSETS, "list", "north", env=env).stdout),
                             ["sip_assets_get"])
            asset = json.loads(run_bin(ASSETS, "get", "north", "sip_assets_get", "A1",
                                       env=env).stdout)
            self.assertEqual(asset, {"id": "A1", "name": "North pump"})
            south = json.loads(run_bin(ASSETS, "get", "south", "sip_assets_get", "A1",
                                       env=env).stdout)
            self.assertEqual(south, {"id": "A1", "name": "South fan"})
            refused = run_bin(ASSETS, "get", "north", "sip_work_orders_get", "W1",
                              env=env, rc=1)
            self.assertEqual(refused.stdout, "")
            check_event(parse_stderr(refused), EVENTS["events"]["public_refusal"])

    def test_durable_lifecycle_restart_selection_grants_and_fail_closed(self):
        with tempfile.TemporaryDirectory() as tmp:
            state_dir = Path(tmp) / "state"
            env = {"SIP_HOST_STATE_DIR": str(state_dir)}

            def lifecycle(*args, rc=0):
                p = run(*args, env=env, rc=rc)
                return json.loads(p.stdout) if p.stdout.strip() else None

            def listing(org="north", binary=BIN):
                return json.loads(run_bin(binary, "list", org, env=env).stdout)

            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get", "sip_work_orders_get"])
            self.assertEqual(json.loads(run("health", env=env).stdout)["status"], "healthy")

            # Incompatible upgrade is rejected and leaves selections unchanged.
            bad_upgrade = lifecycle("upgrade", "sip-work-orders", "9.9.9", rc=1)
            self.assertEqual(bad_upgrade["ok"], False)
            self.assertEqual(bad_upgrade["code"], "incompatible_version")
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get", "sip_work_orders_get"])

            # Durable tenant opt-out survives a fresh process.
            reply = lifecycle("tenant-disable", "north", "sip-work-orders")
            self.assertTrue(reply["ok"])
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get"])
            refused = run("get", "north", "sip_work_orders_get", "W1", env=env, rc=1)
            self.assertEqual(refused.stdout, "")
            check_event(parse_stderr(refused), EVENTS["events"]["public_refusal"])
            health = json.loads(run("health", env=env).stdout)
            self.assertEqual(health["state"], "loaded")
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get"])

            # Rollback restores the last compatible selection snapshot.
            rollback = lifecycle("rollback")
            self.assertTrue(rollback["ok"])
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get", "sip_work_orders_get"])

            # Grant revocation and restoration take effect across restarts.
            self.assertTrue(lifecycle("revoke", "north", "work_order:read")["ok"])
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get"])
            run("get", "north", "sip_work_orders_get", "W1", env=env, rc=1)
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get"])
            self.assertTrue(lifecycle("grant", "north", "work_order:read")["ok"])
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get", "sip_work_orders_get"])

            # Installation-level disable/enable hides and restores without data loss.
            self.assertTrue(lifecycle("disable", "sip-work-orders")["ok"])
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get"])
            self.assertTrue(lifecycle("enable", "sip-work-orders")["ok"])
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get", "sip_work_orders_get"])

            # Removing a dependency in use is refused with no state mutation.
            in_use = lifecycle("remove", "sip-assets", "preserve", rc=1)
            self.assertFalse(in_use["ok"])
            self.assertEqual(in_use["code"], "dependency_in_use")
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get", "sip_work_orders_get"])

            # Removal requires an explicit data decision; preserved data is
            # recorded and the capability disappears for all tenants.
            self.assertEqual(lifecycle("remove", "sip-work-orders", rc=1)["code"],
                             "data_decision_required")
            removed = lifecycle("remove", "sip-work-orders", "preserve")
            self.assertTrue(removed["ok"])
            state = json.loads((state_dir / "host-state.json").read_text())
            self.assertEqual(state["current"]["retired"],
                             [{"id": "sip-work-orders", "version": "0.1.0",
                               "data_preserved": True}])
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get"])
            self.assertEqual(listing("south"), ["sip_assets_get", "sip_locations_get", "sip_parts_get"])
            run("get", "north", "sip_work_orders_get", "W1", env=env, rc=1)

            # Reinstall requires enable + tenant selection before serving again.
            self.assertTrue(lifecycle("install", "sip-work-orders")["ok"])
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get"])
            self.assertTrue(lifecycle("enable", "sip-work-orders")["ok"])
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get"])
            self.assertTrue(lifecycle("tenant-enable", "north", "sip-work-orders")["ok"])
            self.assertEqual(listing(), ["sip_assets_get", "sip_locations_get", "sip_parts_get", "sip_work_orders_get"])
            self.assertEqual(listing("south"), ["sip_assets_get", "sip_locations_get", "sip_parts_get"])

            # An explicit purge records the data-removal decision.
            self.assertTrue(lifecycle("remove", "sip-work-orders", "purge")["ok"])
            state = json.loads((state_dir / "host-state.json").read_text())
            self.assertEqual(state["current"]["retired"],
                             [{"id": "sip-work-orders", "version": "0.1.0",
                               "data_preserved": False}])

        # A selection naming an unlinked handler fails closed rather than
        # inventing a business capability from metadata.
        with tempfile.TemporaryDirectory() as tmp:
            state_dir = Path(tmp) / "state"
            state_dir.mkdir()
            crafted = {
                "schema_version": 1,
                "current": {
                    "schema_version": 1, "revision": 0, "retired": [],
                    "installation": [{
                        "id": "sip-assets", "version": "0.1.0", "enabled": True,
                        "permissions": ["asset:read"],
                        "capabilities": ["sip_assets_get"],
                        "dependencies": [], "providers": [],
                    }],
                    "tenants": [{
                        "organization": "north", "enabled": ["sip-assets"],
                        "grants": ["asset:read"],
                    }],
                },
                "previous": None,
            }
            (state_dir / "host-state.json").write_text(json.dumps(crafted))
            env = {"SIP_HOST_STATE_DIR": str(state_dir)}
            health = json.loads(run_bin(EMPTY, "health", env=env).stdout)
            self.assertEqual(health["state"], "loaded")
            self.assertEqual(health["status"], "degraded")
            self.assertEqual(health["plugins"], [{
                "id": "sip-assets", "installed": True, "enabled": True,
                "ready": False, "code": "handler_missing",
            }])
            self.assertEqual(json.loads(run_bin(EMPTY, "list", "north", env=env).stdout), [])
            run_bin(EMPTY, "get", "north", "sip_assets_get", "A1", env=env, rc=1)

        # Corrupt durable state fails closed without being overwritten or
        # silently replaced by composition defaults.
        with tempfile.TemporaryDirectory() as tmp:
            state_dir = Path(tmp) / "state"
            env = {"SIP_HOST_STATE_DIR": str(state_dir)}
            self.assertTrue(json.loads(run("tenant-disable", "north", "sip-work-orders",
                                           env=env).stdout)["ok"])
            path = state_dir / "host-state.json"
            path.write_text("{broken")
            broken = run("health", env=env, rc=1)
            health = json.loads(broken.stdout)
            self.assertEqual(health["status"], "unavailable")
            self.assertFalse(health["ready"])
            self.assertEqual(health["state"], "corrupt")
            self.assertEqual(json.loads(run("list", "north", env=env).stdout), [])
            refused = run("get", "north", "sip_assets_get", "A1", env=env, rc=1)
            self.assertEqual(refused.stdout, "")
            check_event(parse_stderr(refused), EVENTS["events"]["public_refusal"])
            failed = json.loads(run("enable", "sip-work-orders", env=env, rc=1).stdout)
            self.assertEqual(failed["ok"], False)
            self.assertEqual(failed["code"], "state_corrupt")
            self.assertEqual(path.read_text(), "{broken")
        providers_package = (ROOT / "providers/package.blood").read_text()
        self.assertEqual(
            re.findall(r'Dep\s*\{\s*name:\s*"([^"]+)"', providers_package),
            ["toml"])
        self.assertRegex(providers_package, r'caps:\s*\[\s*\]')
        app_package = (ROOT / "app/package.blood").read_text()
        self.assertRegex(app_package, r'Dep\s*\{\s*name:\s*"providers"')
        identity_package = (ROOT / "identity/package.blood").read_text()
        self.assertEqual(
            re.findall(r'Dep\s*\{\s*name:\s*"([^"]+)"', identity_package),
            ["sdk", "kernel"])
        self.assertRegex(identity_package, r'caps:\s*\[\s*\]')


if __name__ == "__main__":
    unittest.main(verbosity=2)
