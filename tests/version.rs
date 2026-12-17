//! Keep the mod metadata and the native plugin version in step.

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
fn mod_and_native_plugin_versions_match() {
    let mod_manifest = fs::read_to_string(root().join("mod.toml")).expect("read mod.toml");
    let mod_version = table_version(&mod_manifest, "mod");
    let plugin_manifest = fs::read_to_string(root().join("native/bolt-on-mod/Cargo.toml"))
        .expect("read native/bolt-on-mod/Cargo.toml");
    let plugin_version = table_version(&plugin_manifest, "package");
    assert_eq!(
        mod_version, plugin_version,
        "mod.toml [mod] version must match native/bolt-on-mod/Cargo.toml [package] version"
    );

    let lock_text =
        fs::read_to_string(root().join("native/bolt-on-mod/Cargo.lock")).expect("read Cargo.lock");
    let lock: toml::Value = toml::from_str(&lock_text).expect("valid Cargo.lock TOML");
    let package = lock
        .get("package")
        .and_then(toml::Value::as_array)
        .expect("Cargo.lock package list")
        .iter()
        .find(|entry| entry.get("name").and_then(toml::Value::as_str) == Some("bolt-on-mod"))
        .expect("bolt-on-mod package in Cargo.lock");
    let lock_version = package
        .get("version")
        .and_then(toml::Value::as_str)
        .expect("bolt-on-mod version in Cargo.lock");
    assert_eq!(
        mod_version, lock_version,
        "native/bolt-on-mod/Cargo.lock must match the plugin version"
    );

    let changelog = fs::read_to_string(root().join("CHANGELOG.md")).expect("read CHANGELOG.md");
    let latest = changelog
        .lines()
        .find_map(|line| line.strip_prefix("## "))
        .map(str::trim)
        .expect("latest CHANGELOG version heading");
    assert_eq!(
        mod_version, latest,
        "the latest CHANGELOG heading must match mod.toml"
    );
}

#[test]
fn legacy_package_metadata_is_clearly_marked() {
    let mod_manifest = fs::read_to_string(root().join("mod.toml")).expect("read mod.toml");
    let value: toml::Value = toml::from_str(&mod_manifest).expect("valid mod.toml");
    let prefix = mod_manifest
        .split("[mod]")
        .next()
        .unwrap_or("")
        .to_lowercase();
    assert!(
        prefix.contains("legacy larphook package"),
        "mod.toml must say at the top that it is the legacy LarpHook package"
    );
    assert!(
        prefix.contains("primary package is the bbc-mods native"),
        "mod.toml top comment must name the BBC-mods native package as primary"
    );
    assert!(
        prefix.contains("does not use larphook") && prefix.contains("not read this file"),
        "mod.toml top comment must say the BBC-mods plugin does not use LarpHook or mod.toml"
    );
    let module = value.get("mod").expect("[mod] table");
    assert_eq!(module["id"].as_str(), Some("larp.bolt-on"));
    assert_eq!(module["name"].as_str(), Some("Bolt-On"));
    assert_eq!(module["type"].as_str(), Some("lua"));
    assert_eq!(module["entry"].as_str(), Some("main.lua"));
    let description = module["description"].as_str().unwrap_or("");
    assert!(
        description.contains("Legacy LarpHook Lua package")
            && description.contains("Not used by the BBC-mods native plugin"),
        "mod.toml description must label the legacy package and exclude the BBC-mods plugin"
    );
    assert!(
        value
            .get("compatibility")
            .and_then(|entry| entry.get("larphook"))
            .and_then(toml::Value::as_str)
            .is_some(),
        "legacy LarpHook compatibility stays for the old package loader"
    );

    let main_lua = fs::read_to_string(root().join("main.lua")).expect("read main.lua");
    let top: Vec<&str> = main_lua.lines().take(9).collect();
    assert!(
        top.first()
            .is_some_and(|line| line.contains("LEGACY LARP HOOK PATH")
                && line.contains("NOT USED BY THE BBC-MODS INSTALL")),
        "main.lua first line must say it is the legacy LarpHook path, not used by BBC-mods"
    );
    assert!(
        top.iter()
            .any(|line| line.contains("does not load this file")),
        "main.lua top comment must say the BBC-mods plugin does not load it"
    );

    let readme = fs::read_to_string(root().join("README.md")).expect("read README.md");
    assert!(readme.contains("**Primary: BBC-mods native Windows DLL plugin.**"));
    assert!(readme.contains("**Legacy: LarpHook `.larpmod` package.**"));
    assert!(
        readme.contains("The BBC-mods install does not load them."),
        "README must say the BBC-mods install does not load the legacy files"
    );
}

#[test]
fn native_package_tools_do_not_copy_legacy_lua_files() {
    let build_script =
        fs::read_to_string(root().join("tools/build-mod.ps1")).expect("read build-mod.ps1");
    let install_script =
        fs::read_to_string(root().join("tools/install-mod.ps1")).expect("read install-mod.ps1");
    for (name, script) in [
        ("build-mod.ps1", build_script),
        ("install-mod.ps1", install_script),
    ] {
        for legacy in ["main.lua", "mod.toml"] {
            assert!(
                !script.contains(legacy),
                "{name} must not reference the legacy file {legacy}"
            );
        }
    }
}
