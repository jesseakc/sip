# SIP installer catalog and selection engine

[Architecture](SIPCORE.md) · [Plugin contract](PLUGIN-CONTRACT.md) · [Lifecycle](LIFECYCLE.md) · [Priorities](NEXT-PRIORITIES.md)

The `installer` package is the authoritative library of SIPcore components and
first-party plugins plus the pure install selection engine. It has no external
dependencies, does not mutate host state, and uses only `std`.

## Authoritative catalog

- [installer/catalog.blood](installer/catalog.blood) defines the typed catalog,
  profiles and plain-language catalog helpers.
- [installer/catalog.json](installer/catalog.json) is the same machine-readable
  catalog, verified equal to the embedded catalog by a native test.

Every entry has technical fields (`id`, `name`, `category`, `status`, `tier`,
`plugin`, `mandatory`, `default_selected`, `disableable`, `dependencies`,
`permissions`, `capabilities`, `version`, `sip_version`, `description`,
`verticals`, `tags`) kept separate from worker/owner facing fields
(`plain_name`, `what_it_helps_you_do`, `benefits`, `typical_for`,
`when_to_turn_on`, `when_off`, `setup_effort`).

Status values are `implemented`, `in_development`, `planned` and `external`.
Core entries are mandatory, non-disableable and never plugins. Implemented
default business features can always be turned off. Optional features are off
unless selected. In-development, planned and external entries are listed but
never enabled by default and fail closed with `plugin_in_development`,
`plugin_planned` or `plugin_external` until marked implemented.

Setup effort uses one of three plain answers:

- `Works out of the box`
- `Connect email or calendar`
- `Needs IT help`

## Plain-language profiles and trades helper

Profiles are named for real businesses while keeping stable technical IDs:
`Empty / Just Core`, `Small Service Shop`, `HVAC & Field Service`,
`Apartment & Property Maintenance`, `Auto & Diesel Repair`,
`Lawn & Small Engine`, `Warehouse & Parts`, `Industrial Maintenance` and
`Build My Own`.

`recommend_for_trades(TradesAnswers)` maps simple questions (type of work,
number of field staff, repeat maintenance, on-site visits, parts, invoices and
customer reminders) to a recommendation and an ordinary `SelectionRequest`.
`recommend_plan` returns the matching `InstallPlan`. Recommendations only turn
on implemented features, never turn on unavailable ones and keep every chosen
default feature toggleable.

## Selection engine

`plan(SelectionRequest)` and `resolve(Catalog, profiles, SelectionRequest)`
return either a deterministic `InstallPlan` or a stable `PlanError`:

- `unknown_profile`, `unknown_plugin`, `not_default_selected`,
  `duplicate_toggle`, `conflicting_toggle`
- `core_immutable` for any attempt to toggle a core component
- `plugin_in_development`, `plugin_planned`, `plugin_external` for unavailable
  entries
- `dependency_required` when disabling a feature still needed by a selected
  feature
- `dependency_disabled` when enabling a feature whose dependency is disabled
- `dependency_cycle`, `dependency_unknown`

The plan is always `dry_run: true`, resolves the dependency closure, orders core
and plugins topologically, lists selected core, selected plugins, disabled
defaults, omitted optional entries, unavailable entries, aggregated permissions
and capabilities plus per-feature contributions and deterministic warnings.
`plan_json` encodes the plan deterministically. Repeated calls with the same
selection return identical plans; reordered toggle lists normalize to the same
plan.

## AI step

AI is optional and off unless explicitly configured. `ai_skip()` is the default;
the plan has no preselected provider or model and no AI feature is mandatory or
enabled by default. `evaluate_ai` enables AI only with a complete explicit
provider profile, provider, model, valid `env:` or `file:` secret reference and
a ready probe. Otherwise it leaves AI disabled with stable redacted error codes
(`ai_profile_missing`, `ai_provider_missing`, `ai_model_missing`,
`ai_secret_missing`, `ai_secret_invalid`, `ai_probe_not_ready`). Secret
references are redacted as `env:[REDACTED]` or `file:[REDACTED]` and raw values
never appear in plans or errors.

## Validation helpers

`validate_catalog` checks unique IDs, valid status/tier/version, known
dependencies, cycles, core non-disableability, mandatory/plugin flags, hidden
defaults (optional, planned, in-development and external entries cannot be
`default_selected`), and the plain-language fields. `validate_profiles` checks
profile IDs, defaults, dependencies, recommendations and plain-language text.
`validate_catalog_with_manifests` verifies that every implemented plugin
manifest ID is represented as an implemented plugin entry.

## Limitations

This slice is a pure catalog and planning library. It does not write installer
state, run migrations, download packages, or execute a first-admin bootstrap;
browser, terminal and headless flows can call this engine later. External web
and interface entries remain listed but non-selectable here. `sip-diagnostics-viewer`
is the only optional implemented plugin in this catalog; optional in-development
entries become selectable only after their status flips to implemented with
tests and manifests. Plain-language checks cover catalog/profile text and helper
summaries, not every future screen string.
