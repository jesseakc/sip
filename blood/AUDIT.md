# Durable security audit

[Event contract](EVENTS.md) · [Collector](COLLECTOR.md) · [Development log](DEVLOG.md) · [Roadmap](ROADMAP.md)

OBS-005 adds a separate security audit contract in the kernel and a replaceable
durable local reference adapter package. Operational telemetry in
[COLLECTOR.md](COLLECTOR.md) is disposable and bounded; security audit records
are append-only, tamper-evident, tenant-scoped and subject to fail-closed
protected-mutation obligations. Audit never flows through the telemetry
collector (which rejects the `.SecurityAudit` category).

## Placement rule and kernel justification

1. **Shared invariant:** no protected mutation may commit unless its required
   durable audit obligation is satisfied, and only authorized same-tenant
   sessions may read/export audit records.
2. **Plugin approach considered:** a domain plugin or storage adapter could try
   to write its own audit record, but a buggy or malicious domain path could
   skip the obligation, omit the schema, or leak another tenant's records.
3. **Why kernel ownership is necessary:** every protected operation must apply
   the same fail-closed gate, versioned schema, stable identifier derivation,
   hash-chain validation and tenant access decision. Storage location, file
   format, external immutable export target and retention remain behind a
   replaceable adapter package.
4. **Regression tests:** kernel gate tests prove mutation code is not executed
   when the draft is invalid or the sink is unavailable; adapter tests prove
   chain verification, tamper detection, incident preservation, tenant-scoped
   access/export and durable CLI persistence.

The kernel does not depend on the local adapter, filesystem or network. The
reference adapter [audit_store](audit_store/lib.blood) declares only `.Fs` and
is composed by the app.

## Versioned record schema

`kernel.AuditDraft` is the host-produced input; `kernel.AuditRecord` is the
persisted allowlisted schema (`schema_version = 1`, exactly 12 fields):

| Field | Type | Meaning |
| --- | --- | --- |
| `schema_version` | integer | `1` |
| `event_id` | string | Stable identifier `audit:<tenant_ref>:<sequence>` |
| `sequence` | integer | Positive per-tenant chain position |
| `tenant_ref` | integer | Opaque host-assigned tenant reference (>0) |
| `actor_ref` | integer | Opaque host-assigned actor reference (>0) |
| `action` | string | Stable lowercase code (e.g. `work_order.transition`) |
| `resource_ref` | string | Stable opaque reference code, never raw payload/key |
| `outcome` | string | `allowed`, `denied`, `committed`, `failed` or `unavailable` |
| `observed_at` | string | Canonical RFC 3339 UTC `Z` timestamp |
| `traceparent` | string or `null` | Canonical W3C trace context or null |
| `prev_hash` | string | 64 lowercase hex; previous record hash (64 zeros for first) |
| `record_hash` | string | SHA-256 hex over canonical hash input including `prev_hash` |

`kernel.validate_audit_record` enforces the exact field allowlist, rejects
unknown/duplicate/missing fields, wrong types and trailing bytes, then applies
semantic validation. Stable event IDs are derived deterministically and verified
against `tenant_ref`/`sequence`. Action/resource codes use the SDK stable-code
grammar, preventing free-form secrets/markers or raw payloads from being
logged. Drafts/tests reject marker actions, invalid timestamps, invalid trace
contexts, zero references, unsupported versions/outcomes and malformed hashes.

Hashes use `std.crypto.sha256` over a canonical JSON projection containing all
fields except `record_hash`; changing any field or `prev_hash` invalidates the
record. The reference adapter additionally enforces contiguous per-tenant
sequences, the genesis previous hash and the full chain on every read/append.

## Fail-closed protected mutation policy

`kernel.commit_with_audit(draft, append, mutate)` is the host-owned gate:

1. Invalid draft returns `.AuditUnavailable` before calling `append` or
   `mutate`.
2. `append` is called; if it returns `false` (unavailable sink, unreachable
   durable directory, chain corruption/tamper, oversized log), the result is
   `.AuditUnavailable` and `mutate` is never invoked.
3. Only after a durable successful append is `mutate` invoked; its `false`
   result returns `.MutationFailed` and the audit record already preserves the
   attempted/authorization event.

Tests prove mutation zero-execution with an independent mutable flag, including
unavailable sink, blocked directory path and invalid draft. The CLI
`./out/sip audit-demo DIR` exercises a simulated protected mutation against the
durable local adapter and reports committed/mutated/records/verified state.

## Durable local reference adapter

`audit_store` stores one JSON-lines file per numeric tenant
(`audit-tenant-<tenant_ref>.jsonl`) under a base directory. Appends re-read and
verify the bounded chain (1 MiB per tenant cap; overflow fails closed), derive
the next sequence/hash, build the record through the kernel, and write the full
updated content atomically and durably (`.Stable` fsync + rename + parent sync
via `std.sys.Fs.write_durable`). Truncated/malformed tails, extra fields,
broken hashes, sequence gaps or cross-tenant manipulation fail verification and
prevent further appends without overwriting incident evidence.

Adapter operations:

| Operation | Behavior |
| --- | --- |
| `append_record(base, draft)` | Validate draft, verify chain, durably append one kernel-built record |
| `read_tenant(base, tenant_ref)` | Verify and return only that tenant's records; `None` on tamper/error |
| `verify_tenant(base, tenant_ref)` | Chain/record validity check; missing file is an empty valid chain |
| `read_authorized(...)` | Require kernel RBAC/tenant decision, then read only current tenant |
| `export_authorized(base, path, ...)` | Require kernel RBAC/tenant decision, verify chain, durably write tenant-only JSON-lines export |

## Access, RBAC and incident preservation

`kernel.audit_read_allowed(policy, session, target_tenant_ref, current_tenant_ref)`
requires an active non-stale session (active, matching epoch, non-empty actor
and organization, policy organization match), the `audit:read` permission,
non-zero references and `target_tenant_ref == current_tenant_ref`. Missing
permission, stale/inactive session, foreign organization/tenant or zero scope is
denied. Authorized export contains only the requested tenant's verified records;
tests assert another tenant's `audit:2:1` marker is absent and denied exports
create no file. Tampered files remain byte-for-byte untouched and reads/appends
fail closed, preserving incident evidence.

## Scoped diagnostics reader

Operational event timelines and audit evidence can also be queried through the
separate, opt-in [diagnostics API](DIAGNOSTICS.md). Combined queries require
`diagnostics:read`, and audit records remain separately gated by the
`audit:read` check in `kernel.audit_read_allowed`; a session without
`audit:read` receives operational events only. Refusals and foreign targets
return no audit counts or existence information.

## Test evidence and limitations

From `blood/`, `./verify.sh` runs 53 native tests and 19 contract checks,
including:

- versioned schema/allowlist, field type/extra/duplicate/trailing rejection,
  stable event IDs, deterministic hash and tamper mutation detection;
- access denial for missing permission, stale/inactive session, cross-tenant
  and zero tenant, plus authorized tenant-scoped export;
- fail-closed mutation with unavailable sink, blocked durable path and invalid
  draft (mutation never executed), and committed/failed mutation outcomes;
- durable file chain across two CLI invocations, second-record `prev_hash`
  chaining, tamper rejection with preserved file, and blocked-directory failure
  in `audit-demo`.

Limitations: the reference file adapter is single-writer per tenant and
local-only; external WORM/signature export, multi-writer locking, retention/
archival and automatic audit emission from future write endpoints remain
separate work. No stored SQL migration is involved; rollback is removing the
new package/composition and local audit files.
