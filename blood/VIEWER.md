# Offline diagnostics viewer

[Event contract](EVENTS.md) · [Collector](COLLECTOR.md) · [Audit](AUDIT.md) · [Development log](DEVLOG.md) · [Roadmap](ROADMAP.md)

OBS-010 adds an optional, local-first diagnostics viewer/consumer for support-bundle
artifacts and diagnostics query results. The implementation lives in the replaceable
[viewer package](viewer/lib.blood) and is wired into the demo application as
`viewer-demo` and `viewer-render`. It has no hosted account, network, model or
database dependency, and the kernel and SDK do not import it. Removing the package,
its app commands and its tests leaves the host, plugins, collector and audit adapter
unchanged.

## Placement rule

The viewer is a plugin-family feature, not core policy or host behavior. A deployment
can omit it entirely; SIPcore telemetry, collection and audit continue to work without
it. The package declares `caps: []` and no package dependencies. The composition root
(`app`) reads local fixture files and writes the optional HTML artifact under its
existing `.Fs` capability. Only the host owns identity and authorization policy; the
viewer receives a local access context supplied by the offline operator/tool and fails
closed. No remote or browser service is started.

## Artifact schema (synthetic OBS-006/OBS-007 compatible)

Sibling support-bundle and diagnostics-query packages are not present in this branch,
so the viewer defines a clean minimal version-1 artifact schema. Synthetic fixtures
live in [tests/fixtures/obs-010](tests/fixtures/obs-010).

```json
{
  "schema_version": 1,
  "bundle_id": "bundle-north-1",
  "tenant_ref": 1,
  "created_at": "2026-12-26T00:00:00Z",
  "expires_at": "2026-12-27T00:00:00Z",
  "sections": [
    {"name": "summary", "kind": "summary", "tenant_ref": 1, "content": "..."},
    {"name": "logs", "kind": "logs", "tenant_ref": 1, "content": "..."}
  ],
  "manifest": {"algorithm": "sha256", "hash": "<64 lowercase hex>"}
}
```

Fields are allowlisted by the decoded struct: version exactly `1`; a positive
`tenant_ref`; stable lowercase `bundle_id` (`[a-z0-9_.-]`, at most 128 bytes); canonical
RFC 3339 UTC `Z` `created_at`/`expires_at` with `expires_at > created_at`; unique stable
section names (`[a-z0-9_.-]`, at most 64 bytes) and stable section kinds (at most 32
bytes). Section content is arbitrary UTF-8 text and is always sanitized/escaped before
rendering.

### Manifest integrity

`manifest.algorithm` must be `sha256`. `manifest.hash` is the SHA-256 hex digest of the
canonical byte sequence below. Section content is length-prefixed in bytes, making the
input unambiguous regardless of newlines or markup in content:

```text
sip-viewer-bundle-v1
schema_version=<decimal>
bundle_id=<id>
tenant_ref=<decimal>
created_at=<timestamp>
expires_at=<timestamp>
sections=<count>
section_name=<name>
section_kind=<kind>
section_tenant_ref=<decimal>
section_content_len=<byte length>
section_content=<raw content bytes>
...repeated in section order...
```

Each header line ends with `\n`; each section ends with `\n` after its content. The
manifest itself is excluded. Changing any metadata field, section order, section
metadata or content byte invalidates the hash and rejects the bundle as `tampered`
before any content is rendered. Tests cover tampered content, a forged manifest hash
and an unsupported hash algorithm. `std.crypto.sha256` is early, unaudited compiler
crypto; this offline integrity check is not a signature or a substitute for a trusted
publisher key.

## Expiry and access boundaries

The viewer takes an explicit `now` timestamp and local `Access { tenant_ref,
allowed_sections }` context:

| Check | Outcome |
| --- | --- |
| Zero/invalid limits | `invalid_limits` |
| Empty or over-size raw artifact | `empty` / `too_large` |
| Invalid JSON or missing/mistyped fields | `malformed` |
| Unsupported schema version | `unsupported_schema` |
| Invalid IDs, timestamps, manifest shape or `expires_at <= created_at` | `invalid_bundle` |
| Unsupported manifest algorithm | `invalid_hash_algorithm` |
| Hash mismatch | `tampered` |
| `now < created_at` | `not_yet_valid` |
| `now >= expires_at` | `expired` |
| Zero access tenant or bundle tenant mismatch | `denied_tenant` |
| More sections than the limit | `too_many_sections` |
| Section tenant differs from bundle tenant | `cross_tenant_section` |
| Duplicate section name | `duplicate_section` |
| Section content over the per-section limit | `section_too_large` |

A forbidden section is any same-tenant section whose name is not in
`allowed_sections`; it is omitted from both formats, and only counts appear in the
report/output header. A cross-tenant section is rejected for the whole bundle rather
than omitted so that mixed-tenant artifacts fail closed. Access lists are exact names;
there is no wildcard. An empty allowlist renders zero sections. No rejected bundle
emits content on stdout or stderr (`viewer-render` prints only a stable error code).

## Bounded output and sanitization

Defaults in the viewer are: 256 KiB raw bundle, 32 sections, 16 KiB per section and
32 KiB rendered output; hard upper bounds prevent a caller from configuring excessive
limits.

- **Terminal output** keeps UTF-8 text, maps CR to newline, replaces other C0/C1 control
  bytes, DEL, bidi controls and terminal escape sequences with `?`, and is plain text
  only. It cannot emit ANSI escape injection from bundle content.
- **HTML output** is a self-contained document with inline CSS, a restrictive
  `Content-Security-Policy` (`default-src 'none'; style-src 'unsafe-inline'; base-uri
  'none'; form-action 'none'`), no script, no external URLs, no network fetch and no
  model call. Every bundle/section value in text, attributes and headings is escaped
  (`& < > " '`), and unsafe control characters become `&#63;`. Injected markup such as
  `<script>`, `<img onerror=...>`, closing style tags and quote breakouts is rendered
  as inert text.
- **Output bounds** are checked before appending each section. When the next section
  would exceed the output limit, the viewer emits a fixed truncation note when it fits,
  stops adding sections, still closes the HTML document, and sets `output_truncated`;
  the final output length never exceeds `max_output_bytes`. `report.output_bytes`
  matches the emitted string length.

## CLI

From `blood/`:

```sh
./out/sip viewer-demo
./out/sip viewer-demo tests/fixtures/obs-010 /tmp/opencode/viewer-demo.html
./out/sip viewer-render tests/fixtures/obs-010/valid.json 1 summary,logs 2026-12-26T12:00:00Z text
./out/sip viewer-render tests/fixtures/obs-010/valid.json 1 summary,logs 2026-12-26T12:00:00Z html /tmp/opencode/viewer.html
```

`viewer-demo [FIXTURE_DIR] [OUT_HTML]` defaults to
`tests/fixtures/obs-010` and `out/viewer-demo.html`. It verifies valid, expired,
tampered, cross-tenant bundle, cross-tenant section, forbidden section, markup
escaping and bounds cases, writes the self-contained HTML viewer artifact for the
valid bundle, and prints a JSON report (`ok: true` when every case passes).

`viewer-render BUNDLE_PATH TENANT_REF SECTIONS NOW_RFC3339 FORMAT [OUT_PATH]` reads a
bounded local bundle file. `SECTIONS` is a comma-separated exact-name allowlist.
`FORMAT` is `text` or `html`. With `OUT_PATH`, it writes the rendered artifact and
prints the JSON report on stdout; without it, it writes the rendered output on stdout.
Rejected bundles exit `1` with a stable `bundle rejected: <code>` line on stderr and no
content; invalid arguments exit `2` without echoing inputs. Reading an unreadable or
over-bound file reports `unreadable_or_too_large`.

Synthetic fixtures:

| Fixture | Expected result |
| --- | --- |
| `valid.json` | Renders tenant 1 sections; allowed names only |
| `expired.json` | `expired` at and after `expires_at` |
| `tampered.json` | `tampered` after content edit |
| `cross_tenant_bundle.json` | `denied_tenant` for tenant 1 access |
| `cross_tenant_section.json` | `cross_tenant_section` (whole bundle rejected) |
| `markup.json` | Escaped HTML, sanitized terminal control bytes |
| `oversized.json` | `section_too_large` over default per-section cap |
| `bounded.json` | Valid but truncated to bounded HTML with `output_truncated` |

## Tests and evidence

`./verify.sh` runs native tests in [viewer_tests.blood](viewer/viewer_tests.blood) and
black-box checks in [contracts.py](tests/contracts.py). Coverage includes:

- valid bundle hash/verify and text/HTML rendering;
- expired and future-dated rejection;
- tampered content, manifest hash, algorithm, schema version and malformed JSON;
- cross-tenant bundle and cross-tenant section rejection, zero-tenant denial and
  forbidden section omission from both formats;
- HTML entity escaping of tags/attributes/closing style injection and terminal
  escape/control sanitization;
- raw bundle, section count, per-section content, duplicate section and rendered
  output bounds, plus truncation with closed HTML;
- fixture-based CLI demo output and `viewer-demo` HTML artifact properties
  (self-contained, CSP, no script/URLs), `viewer-render` valid/denied/escaped/bounded
  behavior, invalid arguments and bounded-file read rejection;
- package dependency isolation: `viewer` has no dependencies and no capabilities.

## Limitations and rollback

This is a synthetic local prototype. Local access context is a caller-supplied
boundary, not authentication; real deployments must derive tenant and section grants
from authenticated host policy before invoking the viewer. The artifact schema is
minimal and awaits actual OBS-006 support-bundle and OBS-007 diagnostics-query exports.
It has no interactive search, trace drilldown UI, browser server, support-bundle
generator, alerts, diagnostics assistant, encryption, publisher signature, or external
WORM storage. SHA-256 integrity uses unaudited compiler crypto. No SQL migration or
stored data is affected; rollback removes the viewer package, its app commands, fixtures
and tests and leaves existing telemetry, collector and audit behavior unchanged.
