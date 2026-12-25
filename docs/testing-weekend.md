# Weekend Testing Guide

## Prerequisites
- Docker and Docker Compose v2+
- 8 GB RAM free (no AI model needed for migration testing)

## 1. Fresh Install

```bash
git clone --branch main https://github.com/jesseakc/sip.git
cd sip
cp .env.example .env
```

## 2. Start with AI disabled

Use a disposable test environment for the migration scenarios. To start the services in the background, run the following command.

```bash
docker compose up -d --build
```

Wait for `db-migrate` to finish. Use `docker compose logs db-migrate sip-api` to check progress.

## 3. Verify Health

```bash
curl http://localhost:8000/api/v1/health
# Expected: {"status":"ok"}
```

Open http://localhost:3000 — SIP frontend should load.

## 4. Sign in

Fresh installations start empty. Follow [Create your first administrator](../QUICKSTART.md#create-your-first-administrator) and sign in at [localhost:3000](http://localhost:3000).

## 5. Run Preflight

```bash
./scripts/preflight.sh
```

## 6. Run the smoke test

Set `SIP_SMOKE_EMAIL` and `SIP_SMOKE_PASSWORD` in your local environment for a test account with migration permissions. Run `./scripts/smoke.sh` on the disposable instance. It creates a migration job and exercises import and rollback. Keep credentials out of source control and public logs.

## 7. Manual Migration Test (via UI)

### 7.1 Open Migration Studio
Click **Migration Studio** in the sidebar.

### 7.2 Create Migration Job
- Click **New Migration Job**
- Name: `Weekend Test`
- Source System: `CSV File`
- Object Type: `Asset / Equipment`
- Upload: `plugins/sip-migration-studio/examples/generic-cmms/assets.csv`
- Click **Create Migration Job**

### 7.3 Check Source Records
You should see the detected fields: `name`, `serial_number`, `description`, `status`, `criticality`, `purchase_date`, `warranty_expiry`, `tags`, `notes`.

### 7.4 Map Fields
Go to the **Mapping** tab. Map at minimum:
- `name` → `name`
- `serial_number` → `serial_number`
- `status` → `status`
- `description` → `description`

Click **Save & Validate**.

### 7.5 Validate
Go to **Validation** tab, click **Validate**.
Expected: 0 errors (or warnings about unused source fields — that's fine).

### 7.6 Dry Run
Go to **Dry Run** tab, click **Run Dry Run**.
Expected: `source_record_count = 4`, `valid_record_count = 4`.

### 7.7 Execute Import
Go to **Report** tab, click **Execute Import**.
Expected: `imported_record_count = 4`, status becomes `completed`.

### 7.8 Verify Imported Assets
Go to **Assets** in the sidebar. The imported assets should appear:
- Chiller Plant C2
- Generator G2
- Pump Station 4 (quoted comma: `"Cooling water pump, 50HP"`)
- HVAC Rooftop Unit 2

### 7.9 Rollback
On the migration job page, click **Rollback**.
Expected: status becomes `rolled_back`. Imported assets are archived (no longer visible in Assets list).

### 7.10 Test Idempotency
Re-execute the same import: click **Execute Import** again.
Expected: the same 4 records are re-imported (external_id_map prevents duplicates).
Verify assets appear again. Then rollback again.

## 8. API-Only Migration Test

```bash
# set SIP_EMAIL and SIP_PASSWORD to an account that exists in this instance
TOKEN=$(curl -s -X POST http://localhost:8000/api/v1/auth/login \
  -H "Content-Type: application/json" \
  -d "{\"email\":\"${SIP_EMAIL}\",\"password\":\"${SIP_PASSWORD}\"}" | jq -r '.token')

# Create job
JOB=$(curl -s -X POST http://localhost:8000/api/v1/migrations \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"name":"API Test","source_system":"csv","source_object_type":"asset"}')
JOB_ID=$(echo $JOB | jq -r '.data.id')

# Upload records
curl -s -X POST http://localhost:8000/api/v1/migrations/$JOB_ID/source-records \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"records":[{"name":"API Pump","serial_number":"API-001"},{"name":"API Motor","serial_number":"API-002"}]}'

# Map fields
curl -s -X POST http://localhost:8000/api/v1/migrations/$JOB_ID/mappings \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"mappings":[{"target_entity_type":"asset","source_field":"name","target_field":"name","is_required":true}]}'

# Validate
curl -s -X POST http://localhost:8000/api/v1/migrations/$JOB_ID/validate \
  -H "Authorization: Bearer $TOKEN"

# Dry run
curl -s -X POST http://localhost:8000/api/v1/migrations/$JOB_ID/dry-run \
  -H "Authorization: Bearer $TOKEN"

# Import
curl -s -X POST http://localhost:8000/api/v1/migrations/$JOB_ID/import \
  -H "Authorization: Bearer $TOKEN" | jq .

# Verify
curl -s http://localhost:8000/api/v1/assets \
  -H "Authorization: Bearer $TOKEN" | jq '.data | length'

# Rollback
curl -s -X POST http://localhost:8000/api/v1/migrations/$JOB_ID/rollback \
  -H "Authorization: Bearer $TOKEN"
```

## Known Limitations

- Migration import currently creates `asset` entities only. Work order and location imports go through staging but aren't converted to real entities yet.
- No pagination on migration endpoints. Large datasets (>100 records) may be slow.
- CSV parsing handles quoted commas and escaped quotes but not multiline fields.
- AI chat requires `--profile ollama` and a pulled model. Not needed for migration testing.
- Auth token refresh is basic — sessions may expire after 15 minutes of inactivity.
