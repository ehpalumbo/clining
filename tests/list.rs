//! End-to-end `clining api list` tests: sorted one-per-line output, empty and
//! missing stores, corrupt-entry passthrough, and read-only behavior.

mod common;

use std::fs;

use common::{
    fixture_spec, install, run_cli, run_cli_with_envs, run_cli_with_envs_in_cwd, temp_dir,
};

#[test]
fn list_prints_installed_names_sorted_one_per_line() {
    let dir = temp_dir("list-sorted");
    assert!(
        install(&dir, "zebra", None).status.success(),
        "zebra install failed"
    );
    assert!(
        install(&dir, "alpha", None).status.success(),
        "alpha install failed"
    );

    let out = run_cli(&dir, &["api", "list"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "alpha\nzebra\n");
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    // A later install is reflected on the next listing.
    assert!(
        install(&dir, "mango", None).status.success(),
        "mango install failed"
    );
    let out = run_cli(&dir, &["api", "list"], None);
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "alpha\nmango\nzebra\n"
    );
}

#[test]
fn list_on_empty_or_missing_store_is_empty_and_creates_nothing() {
    let empty = temp_dir("list-empty");
    let out = run_cli(&empty, &["api", "list"], None);
    assert!(out.status.success());
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty(), "{:?}", out.stdout);
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);

    // A missing store root is an empty listing, not an I/O error, and listing
    // must not create it.
    let cwd = temp_dir("list-missing-cwd");
    let missing = cwd.join("does-not-exist");
    let out = run_cli_with_envs_in_cwd(&missing, &cwd, &["api", "list"], None, &[]);
    assert!(out.status.success());
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty(), "{:?}", out.stdout);
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !missing.exists(),
        "list must not create the store directory"
    );
}

#[test]
fn list_includes_corrupt_models_and_invocation_reports_them() {
    let dir = temp_dir("list-corrupt");
    assert!(install(&dir, "pets", None).status.success());
    fs::write(dir.join("broken.json"), b"not json").unwrap();

    // Listing derives names from file stems without parsing model contents.
    let out = run_cli(&dir, &["api", "list"], None);
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "broken\npets\n");
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Corruption still surfaces distinctly when the model is invoked (FR-5.3).
    let invoke = run_cli(&dir, &["broken"], None);
    assert!(!invoke.status.success());
    assert_eq!(invoke.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&invoke.stderr);
    assert!(stderr.contains("invalid"), "{stderr}");
    assert!(stderr.contains("broken.json"), "{stderr}");
    assert!(invoke.stdout.is_empty(), "{:?}", invoke.stdout);
}

#[test]
fn list_help_and_api_group_help_document_the_verb() {
    let dir = temp_dir("list-help");

    let list_help = run_cli(&dir, &["api", "list", "--help"], None);
    assert!(list_help.status.success());
    assert_eq!(list_help.status.code(), Some(0));
    assert!(
        list_help.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&list_help.stderr)
    );
    let stdout = String::from_utf8_lossy(&list_help.stdout);
    assert!(stdout.contains("List installed APIs"), "{stdout}");

    let group_help = run_cli(&dir, &["api", "--help"], None);
    assert!(group_help.status.success());
    let stdout = String::from_utf8_lossy(&group_help.stdout);
    assert!(stdout.contains("install"), "{stdout}");
    assert!(stdout.contains("list"), "{stdout}");
}

#[test]
fn list_never_resolves_or_prints_auth_references() {
    let dir = temp_dir("list-auth");
    let specs = temp_dir("list-auth-specs");
    let spec = specs.join("spec.json");
    fs::write(&spec, fixture_spec()).unwrap();
    let var = "CLINING_E2E_LIST_TOKEN_27";
    let token_arg = format!("--token-env={var}");
    let installed = run_cli_with_envs(
        &dir,
        &[
            "api",
            "install",
            "secure",
            spec.to_str().unwrap(),
            token_arg.as_str(),
        ],
        None,
        &[(var, "super-secret-value")],
    );
    assert!(
        installed.status.success(),
        "{}",
        String::from_utf8_lossy(&installed.stderr)
    );

    // Without the variable set, a listing that resolved auth would fail.
    let out = run_cli(&dir, &["api", "list"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "secure\n");
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!combined.contains("super-secret-value"), "{combined}");
    assert!(!combined.contains(var), "{combined}");
}
