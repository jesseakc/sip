# SIP Blood storage core

`storage` is the provider-neutral, tenant-scoped persistence contract for SIP
Blood. It implements the first item of the core conversion wave in
[NEXT-PRIORITIES.md](NEXT-PRIORITIES.md) and the persistence boundary described
in [SIPCORE.md](SIPCORE.md) and [PLUGIN-CONTRACT.md](PLUGIN-CONTRACT.md):
explicit tenant context on every operation, fail-closed denial for missing or
mismatched tenant context, bounded data, optimistic record versions and a
checksummed migration registry.

The package is new and has no dependencies (`caps: [.Fs]`). It does not import
the kernel, SDK or any domain plugin, and no existing package or the Rust
`migrations/` directory was changed.

## Placement rule

The shared invariant is that every mutation and read must be scoped to the
trusted request tenant before any provider or plugin sees it, and a provider
swap must not change that authorization behavior. A plugin-owned store could
not guarantee that: each plugin could duplicate the check differently, a new
plugin could omit it, and changing the persistence provider would require
auditing every plugin. The smallest host-owned contract is therefore a scoped
transaction interface plus a replaceable local adapter. Domain rules,
collections and business migrations stay in each plugin; the kernel still does
not import this package, and a deployment composes it only when persistence is
selected (see the [empty-host profile](SIPCORE.md#deployment-profiles)).

## Contract

[`storage/lib.blood`](storage/lib.blood) exports:

- `TenantContext { tenant_ref, organization }` — host-constructed context.
  `tenant_ref == 0` or a blank organization is rejected with `tenant_required`.
  A context whose organization does not match the stored tenant partition is
  rejected with `tenant_mismatch`; every stored record also carries its
  `tenant_ref` and a foreign record fails the store closed.
- `get(base_dir, tenant, collection, key)` — returns `Option<StoredRecord>`.
- `put(base_dir, tenant, collection, key, value, expected_version)` — upsert
  with optimistic concurrency. `expected_version == 0` creates only when the
  record is absent; a nonzero value must equal the current version. Success
  increments the record version and returns the stored record. A mismatch
  returns `version_conflict` and does not mutate the record.
- `delete(base_dir, tenant, collection, key, expected_version)` — deletes only
  when the expected version matches. Missing records return `not_found`; stale
  or zero versions return `version_conflict`.
- `scan(base_dir, tenant, collection, prefix, limit)` — ordered by key, bounded
  by `MAX_SCAN_LIMIT` (1..=256); empty limit or an oversized limit returns
  `invalid_query`.
- `transaction(base_dir, tenant, ops)` — applies a list of `TxOp.Put` and
  `TxOp.Delete` operations to one tenant as a single unit. All validation,
  version checks and in-memory edits finish before one durable write; any
  error rolls the whole batch back. Sequential operations in the same batch see
  earlier writes. `CommitResult` reports the new revision, applied count and
  resulting records for put operations.
- `canonical_value(raw)` — validates a JSON document and returns compact
  canonical JSON with object keys sorted lexicographically and duplicate keys
  rejected. Values are stored in canonical form so equivalent input serializes
  identically.
- `migrate(base_dir, migrations)` / `applied_migrations(base_dir)` and
  `validate_migrations` / `migration_checksum` — registry, checksum and metadata
  functions described below.

All public operations return `Result<T, StoreError>` and carry no payload in
the error type. `error_code(error)` maps each variant to a fixed lowercase
string; error codes and rendered variants contain no keys, values, tenant names,
documents or paths.

| Error | Stable code |
| --- | --- |
| `TenantRequired` | `tenant_required` |
| `TenantMismatch` | `tenant_mismatch` |
| `InvalidTenant` | `invalid_tenant` |
| `InvalidKey` | `invalid_key` |
| `InvalidCollection` | `invalid_collection` |
| `InvalidValue` | `invalid_value` |
| `InvalidQuery` | `invalid_query` |
| `InvalidArgument` | `invalid_argument` |
| `NotFound` | `not_found` |
| `VersionConflict` | `version_conflict` |
| `CorruptStore` | `corrupt_store` |
| `UnsupportedSchema` | `unsupported_schema` |
| `MigrationGap` | `migration_gap` |
| `MigrationDuplicate` | `migration_duplicate` |
| `MigrationOrder` | `migration_order` |
| `MigrationChecksumMismatch` | `migration_checksum_mismatch` |
| `InvalidMigration` | `invalid_migration` |
| `BoundExceeded` | `bound_exceeded` |
| `LockBusy` | `lock_busy` |
| `IoFailure` | `io_failure` |

## Local durable adapter

The local adapter is a replaceable reference implementation, not a production
database claim:

- **Layout.** One checksummed JSON document per tenant at
  `base_dir/store-tenant-<tenant_ref>.json` and one checksummed migration
  document at `base_dir/store-meta.json`. Each document has an explicit
  `schema_version` (`SCHEMA_VERSION = 1`); an unsupported version fails closed
  with `unsupported_schema`.
- **Durability and isolation.** Writers take an exclusive advisory lock on
  `base_dir/.storage.lock` (`std.sys.Fs.with_lock`). A second writer that cannot
  acquire it gets `lock_busy` on non-waiting file layers and waits on real file
  systems, then reloads the tenant document, validates expectations and replaces
  the document through `std.sys.Fs.write_durable` (temporary sibling, sync,
  rename, directory sync). Reads only see published files; there is no mutable
  cache between calls.
- **Corruption detection.** Tenant and metadata payloads carry a SHA-256
  checksum over their deterministic JSON. Malformed JSON, missing fields, a
  bad checksum, unsorted or duplicate records, a foreign `tenant_ref`, a
  non-canonical value, an invalid identifier, an unsupported schema or an
  oversized file fails closed. A failed read or write never overwrites the
  corrupt document, preserving evidence for an operator.
- **Bounds.** Organization name 128 bytes, collection 64 bytes, key 256 bytes,
  value 64 KiB, 1,024 records per tenant, 2 MiB per tenant document, 256 KiB
  metadata, 1,024 applied migrations and 8 KiB per migration statement. A
  failed bound check (key, value, record count or serialized document) returns
  `bound_exceeded` with no mutation.
- **Determinism.** Records are sorted by `(collection, key)`, struct field
  order is fixed, canonical values sort object keys recursively, and checksums
  hash those exact bytes. Two stores with the same logical state are
  byte-identical regardless of operation order or input whitespace.

## Migrations

The synthetic Blood migration registry is separate from the Rust SQL
migrations. The Rust `migrations/` history remains authoritative and untouched;
it is not read, rewritten or normalized here (including its intentional absent
`004`).

A `Migration { version, name, statement }` has a SHA-256 checksum over the
deterministic JSON of those fields (`migration_checksum`). The registry must
start at version 1 and be contiguous, unique by version and name, with valid
names and bounded non-empty statements:

- missing versions or a registry shorter than the applied list →
  `migration_gap`;
- repeated version or repeated name → `migration_duplicate`;
- non-increasing version → `migration_order`;
- an applied migration whose name or checksum no longer matches the registry
  → `migration_checksum_mismatch`;
- malformed registry entries → `invalid_migration`.

`migrate` applies pending entries in order by appending them to the checksummed
metadata document; re-running the same registry is idempotent
(`newly_applied == 0`). Any validation, drift or checksum failure leaves the
metadata document byte-for-byte unchanged. In this slice migrations advance
the recorded schema/checksum state only; they do not execute DDL or rewrite
tenant records.

## Tests

[`storage/storage_tests.blood`](storage/storage_tests.blood) contains
synthetic native tests covering:

- tenant isolation, missing-tenant denial, organization mismatch denial and
  multiple tenants sharing one store without bleed;
- transaction rollback on conflict, validation error and later failing delete;
- optimistic version conflict for create, update, delete and missing records,
  with no mutation on conflict;
- durable reload on memory-backed and real system files, canonical value
  serialization and byte-identical deterministic stores;
- corrupt JSON, tampered checksum, unsupported schema and corrupt metadata
  failing closed without overwriting evidence;
- ordered migration application, idempotent re-run, gap/duplicate/invalid
  registry rejection and checksum/name drift with metadata preserved;
- bounded collections, keys, values, queries and record totals;
- stable error codes with no sensitive input in error text;
- single-writer lock rejection and release.

Run the full repository gate from `blood/`:

```sh
./verify.sh
```

## Limitations and rollback

- The local adapter is a single-writer local reference. It does not claim
  production PostgreSQL, connection pooling or real row-level security; a
  production provider must implement the same contract and error codes behind
  the same fail-closed tenant checks.
- The checksum detects accidental corruption and tampering without a secret
  key; it is not an authenticated MAC against an adversary who can rewrite the
  whole file.
- Reads are lock-free against atomic durable replacements; there is no
  long-lived read snapshot or cross-tenant transaction. A transaction is
  scoped to one tenant context.
- Migrations are metadata/checksum state only in this slice; applying real
  schema DDL is left to a provider adapter and plugin migration owner.
- Values are canonical JSON documents; numbers preserve their original JSON
  text rather than normalizing equivalent numeric spellings.
- Rollback is removing `"storage"` from `workspace.blood` and deleting the new
  package or guide. No existing package, binary, manifest or Rust migration
  depends on it, and stored files carry an explicit schema version for future
  upgrades.
