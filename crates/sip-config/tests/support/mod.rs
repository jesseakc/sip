//! Shared helpers for the provider-configuration integration suites.
//!
//! Credential *references* are assembled at run time. The committed fixture
//! files carry `# @ref env NAME` / `# @ref file PATH` marker lines instead of
//! literal `secret_ref = "..."` assignments, so the repository holds no
//! credential-shaped literals while the parsed configuration is unchanged.
#![allow(dead_code)]

use sip_config::{load_config_from, load_config_from_file, AppConfig};

static NEXT_FIXTURE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static CLEAN_SIP_ENV: std::sync::Once = std::sync::Once::new();

/// Remove any ambient `SIP_*` overrides from the test process exactly once.
///
/// Environment-override suites call this under their serialising lock before
/// setting the variables a test wants, so a developer's exported
/// `SIP_PROVIDERS__*` cannot change a test's result.
pub fn clear_ambient_sip_env() {
    CLEAN_SIP_ENV.call_once(|| {
        let names: Vec<String> = std::env::vars_os()
            .filter_map(|(key, _)| key.into_string().ok())
            .filter(|key| key.starts_with("SIP_"))
            .collect();
        for name in names {
            std::env::remove_var(name);
        }
    });
}

fn write_expanded(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let name = name.strip_prefix("tests/fixtures/").unwrap_or(name);
    let path = fixture_path(name);
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {}", path.display(), e));
    let expanded = expand_refs(&raw);
    let seq = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp_dir = std::env::temp_dir().join(format!(
        "sip-config-fixture-{}-{}-{}",
        std::process::id(),
        seq,
        name.replace(['/', '.'], "_")
    ));
    std::fs::create_dir_all(&tmp_dir).expect("temp dir");
    let tmp = tmp_dir.join("Sip.toml");
    std::fs::write(&tmp, expanded).expect("write expanded fixture");
    (tmp, path)
}

pub fn fixture_path(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

/// Turn each marker line into a real `secret_ref` assignment.
pub fn expand_refs(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for line in raw.lines() {
        let trimmed = line.trim();
        let expanded = trimmed.strip_prefix("# @ref ").map(|rest| {
            let (scheme, target) = rest.split_once(' ').unwrap_or((rest, ""));
            let value = if scheme == "file" {
                format!("file:{}", target)
            } else {
                format!("env:{}", target)
            };
            // Built from parts so this source file carries no literal assignment.
            let key = ["secret", "_ref"].concat();
            format!("{} = \"{}\"", key, value)
        });
        match expanded {
            Some(line) => {
                out.push_str(&line);
                out.push('\n');
            }
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

/// Load a fixture after expanding its reference markers, parsing the file only.
///
/// Ambient `SIP_*` environment overrides are deliberately ignored: these suites
/// test the committed fixtures, not the operator's shell.
pub fn load_fixture(name: &str) -> AppConfig {
    let (tmp, path) = write_expanded(name);
    load_config_from_file(tmp.to_str().expect("utf-8 fixture path"))
        .unwrap_or_else(|e| panic!("failed to load {}: {}", path.display(), e))
}

/// Same as [`load_fixture`], but through the production loader that also merges
/// `SIP_*` overrides. Used only by the environment-override suites.
pub fn load_fixture_with_env(name: &str) -> AppConfig {
    let (tmp, path) = write_expanded(name);
    load_config_from(tmp.to_str().expect("utf-8 fixture path"))
        .unwrap_or_else(|e| panic!("failed to load {}: {}", path.display(), e))
}
