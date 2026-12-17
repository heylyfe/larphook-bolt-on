//! Keep the native plugin version, lockfile, changelog and docs in step.

use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn table_version(manifest: &str, table: &str) -> String {
    let value: toml::Value = toml::from_str(manifest).expect("valid TOML");
    value
        .get(table)
        .and_then(|entry| entry.get("version"))
        .and_then(toml::Value::as_str)
        .unwrap_or_else(|| panic!("missing [{table}] version"))
        .to_string()
}

#[test]
fn native_plugin_version_matches_lockfile_changelog_and_readme() {
    let plugin_manifest = fs::read_to_string(root().join("native/bolt-on-mod/Cargo.toml"))
        .expect("read native/bolt-on-mod/Cargo.toml");
    let plugin_version = table_version(&plugin_manifest, "package");
    assert_eq!(plugin_version, "1.4.0");

    let lock_text =
        fs::read_to_string(root().join("native/bolt-on-mod/Cargo.lock")).expect("read Cargo.lock");
    let lock: toml::Value = toml::from_str(&lock_text).expect("valid Cargo.lock TOML");
    let package = lock
        .get("package")
        .and_then(toml::Value::as_array)
        .expect("Cargo.lock package list")
        .iter()
        .find(|entry| entry.get("name").and_then(toml::Value::as_str) == Some("bolt-on-mod"))
        .expect("bolt-on-mod package in native Cargo.lock");
    assert_eq!(
        package.get("version").and_then(toml::Value::as_str),
        Some(plugin_version.as_str()),
        "native/bolt-on-mod/Cargo.lock version must match Cargo.toml"
    );

    let changelog = fs::read_to_string(root().join("CHANGELOG.md")).expect("read CHANGELOG.md");
    let heading = changelog
        .lines()
        .find(|line| line.starts_with("## ") && line.trim() != "## Unreleased")
        .expect("CHANGELOG.md has a version heading");
    assert_eq!(
        heading.trim(),
        format!("## {plugin_version}"),
        "the latest CHANGELOG heading must match native/bolt-on-mod/Cargo.toml"
    );

    let readme = fs::read_to_string(root().join("README.md")).expect("read README.md");
    assert!(readme.contains("**Primary: BBC-mods native Windows DLL plugin.**"));
    assert!(
        readme.contains("Bolt-On-v<version>-windows.zip") || readme.contains("Release package"),
        "README must describe the Windows release package"
    );

    for bundled in [
        "bbc-mods/bbc-mods-universal-0.7.46.zip",
        "bbc-mods/LICENSE",
        "bbc-mods/NOTE.md",
    ] {
        assert!(
            root().join(bundled).exists(),
            "bundled BBC-mods file must exist: {bundled}"
        );
    }
    let credits = fs::read_to_string(root().join("CREDITS.md")).expect("read CREDITS.md");
    assert!(
        credits.contains("bbc-mods-universal-0.7.46.zip"),
        "CREDITS.md must mention the bundled BBC-mods zip"
    );
}

#[test]
fn legacy_lua_package_and_packaging_are_gone() {
    for removed in [
        "main.lua",
        "mod.toml",
        "tools/install.ps1",
        "tools/pack.ps1",
        "tools/pack.sh",
        "tools/make_sounds.py",
        ".github/workflows/sounds.yml",
        "tests/bolt_on.rs",
        "tests/sounds.rs",
        "assets/sounds/index.json",
    ] {
        assert!(
            !root().join(removed).exists(),
            "legacy path must not exist: {removed}"
        );
    }
}
