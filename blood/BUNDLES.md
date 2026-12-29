# Diagnostic artifacts and support bundles

[Event contract](EVENTS.md) · [Collector](COLLECTOR.md) · [Audit](AUDIT.md) · [Development log](DEVLOG.md) · [Roadmap](ROADMAP.md)

OBS-006 adds a replaceable, offline-first support-bundle package in
`bundle/`. It collects bounded diagnostic artifacts and validated operational
events for one tenant, filters them before bundling, emits a deterministic JSON
bundle with manifest checksums and a bounded TTL, and leaves durable security
audit to the existing kernel/audit adapter contract. It is disabled by default
and is not linked into mandatory kernel startup.

## Placement rule

1. **Shared invariant:** tenant-scoped read/export authorization must apply the
   same stale-session, organization, permission and cross-tenant decision
   everywhere. The kernel now exposes `tenant_access_allowed(policy, session,
   permission, target_tenant_ref, current_tenant_ref)`; `audit_read_allowed`
   delegates to it and support bundles use it with `support:export`.
2. **Plugin/provider approach considered:** diagnostic artifacts, crash
   reports, stack traces, health, plugin diagnostics and log summaries are
   naturally contributed by optional providers. Storage format and hosted
   upload are also replaceable.
3. **Why the kernel stays small:** bundle assembly, redaction/filtering,
   bounded sizes, TTL, manifest hashes and local file I/O live in the
   replaceable `bundle` package. The kernel owns only the shared policy check;
   the app composes the package and wires the existing fail-closed audit gate.
4. **Regression tests:** [bundle tests](bundle/bundle_tests.blood) prove
   disabled defaults, role/permission/stale/tenant denial, filtering before
   bundling, deterministic output, expiry, tamper detection, bounded exports,
   file verification and tenant isolation. The CLI contract test exercises the
   composed flow and audit file.

## Configuration and bounded exports

`bundle.default_config()` starts with `enabled = false`. `config_valid`
rejects zero limits, content/event/artifact limits larger than their parent
budget, absolute caps and invalid TTL settings.

| Limit | Default | Meaning |
| --- | ---: | --- |
| `max_bundle_bytes` | 65536 | Maximum encoded JSON bundle and bounded file read |
| `max_content_bytes` | 49152 | Maximum combined filtered event + artifact content bytes |
| `max_artifacts` | 8 | Maximum provider artifacts in one bundle |
| `max_artifact_bytes` | 8192 | Maximum canonical artifact record-array bytes |
| `max_events` | 64 | Maximum current-tenant operational events |
| `max_event_bytes` | 1024 | Maximum single encoded event |
| `max_records_per_artifact` | 32 | Maximum structured records per artifact |
| `default_ttl_seconds` | 3600 | TTL used when a request supplies zero |
| `max_ttl_seconds` | 86400 | Maximum accepted TTL |

Exceeding any bound returns `.TooLarge` and produces no bundle (fail closed).
Absolute hard caps (`1 MiB` bundle, `256 KiB` artifact, `16 KiB` event, 7 day
TTL) reject configurations and encoded bundles beyond the supported envelope.

## Authorization and TTL gating

A host-owned `bundle.Request` carries positive `tenant_ref`/`actor_ref`, a
`Role` (`admin`, `support` or `viewer`) and a TTL. `bundle.authorized` requires:

- role `support` or `admin` (`viewer` is always denied, unknown role text fails
  closed on verification);
- `kernel.tenant_access_allowed(..., "support:export", target, current)`, which
  requires an active non-stale session, matching organization/session epoch,
  non-empty actor, matching non-zero tenant references and the explicit
  `support:export` permission.

TTL defaults only when `ttl_seconds == 0`; explicit values must be within
`1..=max_ttl_seconds`. `created_at` and `expires_at` are canonical RFC 3339 UTC
timestamps. Verification returns `.Expired` when `now_ns >= expires_at`; it
checks integrity first so tampered expired bundles return `.Tampered`.

## Filtering and sanitization before bundling

Nothing enters a bundle before validation and filtering:

- **Events:** encoded operational events must pass `kernel.validate`, decode as
  `kernel.Event`, and match the request tenant. They are re-encoded canonically
  and sorted. Invalid payloads, raw markers and other-tenant events are
  discarded before hashing or counting. The bundle does not include other
  tenants' event counts or totals.
- **Artifacts:** providers are host-owned callbacks that return structured
  `ArtifactRecord` values (stable `code`, allowlisted `severity`, canonical UTC
  `observed_at`, optional canonical W3C trace context and numeric `count`). Raw
  log lines, stack text, file paths, credentials and free-form payloads cannot
  be represented. Invalid or marker-bearing records are dropped before
  bundling; an artifact with no valid records is omitted.

Artifact kinds are `crash_report`, `stack_trace`, `service_health`,
`plugin_diagnostics` and `log_summary`. They are metadata summaries, not raw
crash dumps or log bodies. Each artifact content is a canonical sorted JSON
array of validated records.

## Manifest, integrity and expiry

The deterministic JSON bundle has exactly `schema_version`, `manifest`,
`events` and `artifacts`. The manifest has `schema_version`, content-addressed
`bundle_id`, `tenant_ref`, `actor_ref`, `role`, `created_at`, `expires_at`,
`ttl_seconds`, event/artifact counts, `content_bytes`, `content_hash` over
canonical events plus artifact metadata/digests, and `manifest_hash` over the
manifest fields excluding itself.

Each artifact carries its own `name`, `kind`, `media_type`, record count, byte
length, SHA-256 checksum and canonical content. `bundle.verify` and
`bundle.verify_encoded` check canonical encoding, manifest hash, content hash,
artifact hashes/lengths/content records, event allowlist/tenant/canonical form,
counts, bundle ID derivation, role, TTL/expiry relation and expiry. The checks
detect accidental corruption and tampering with an existing manifest/bundle;
they are checksums, not signatures, and do not establish author identity.

`bundle.write` writes only enabled valid configurations within the bundle byte
cap using durable `.Stable` writes. `bundle.read_verify` reads with a bounded
read and verifies at the supplied UTC timestamp. Files are local-only; no
network upload or hosted backend is included.

## Audit and separation

Support bundles never read or include security audit records. Bundle creation
in the app is wired through `kernel.commit_with_audit` with the existing
[durable audit adapter](AUDIT.md): the app's mutation callback writes the
bundle only after the kernel accepts the audit draft and the adapter durably
appends `support_bundle.create` to the tenant's audit chain. Audit and bundle
export remain separate obligations and separate packages.

## Demo

From `blood/`:

```sh
./out/sip bundle-demo /tmp/sip-bundle-demo
SIP_DEMO_ROLE=viewer ./out/sip bundle-demo /tmp/sip-bundle-denied; echo $?
```

The demo uses fixed synthetic time and synthetic events/providers for two
tenants, a raw invalid marker, valid crash/health records and an invalid marker
record. It prints deterministic JSON with `status: "ok"`, hashes, counts,
`verified`, `expiry_detected`, `tampered_detected`, `denied`,
`foreign_isolated`, `bounded` and `audited`. It writes
`support-bundle-1.json` and `audit/audit-tenant-1.jsonl` below the directory.
`SIP_DEMO_ROLE=support|admin|viewer|...` defaults to `support`; viewer and
unknown values fail closed with status `unauthorized`, exit code 1 and no
directory/files. `SIP_DEMO_SESSION=denied|partial|stale|inactive|foreign|...`
reuses the narrowing-only synthetic session controls and similarly denies.

## Migration, disablement and limits

No SQL or stored-data migration is involved. Enabling is explicit: link the
`bundle` package in the app composition, supply an enabled valid config,
providers and host authorization; removing the package or leaving
`enabled = false` removes the optional capability without changing kernel
startup or domain plugins. Rollback is removing bundle files/composition and
the optional package entry; existing events, collector and audit files remain
unchanged. This prototype remains local and checksum-based; raw log/crash
transport, signatures/encryption, remote upload, server-side retention sweeps
and multi-tenant diagnostic UI remain out of scope.
