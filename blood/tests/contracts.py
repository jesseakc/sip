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
    "TRACEPARENT", "SIP_REFERENCE_TIME", "SIP_SYNTHETIC_REFERENCE_TIME",
    "SIP_CLOCK_DEGRADED_MS", "SIP_CLOCK_SKEWED_MS",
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
                         ["sip-assets", "sip-work-orders"])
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
        viewer_package = (ROOT / "viewer/package.blood").read_text()
        self.assertEqual(re.findall(r'Dep\s*\{', viewer_package), [])
        self.assertRegex(viewer_package, r'caps:\s*\[\s*\]')


if __name__ == "__main__":
    unittest.main(verbosity=2)
