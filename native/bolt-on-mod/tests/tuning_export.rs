use std::fs;
use std::path::PathBuf;

use bolt_on_mod::model_key::{load_attachment_model_table, parse_recipe_row};

#[test]
fn exported_fit_fixture_parses_with_the_mod_loader() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tools")
        .join("parts-viewer")
        .join("export-fixture.toml");
    let root = std::env::temp_dir().join(format!(
        "bolt-on-tuning-export-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::copy(&source, root.join("config-attachment-models.toml")).unwrap();

    let (table, warnings) = load_attachment_model_table(Some(&root));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(table.len(), 58, "exported table lost or added rows");
    for (part, raw) in &table {
        let specs = parse_recipe_row(raw).unwrap_or_else(|error| {
            panic!("exported row {part} did not parse: {error}");
        });
        assert!(!specs.is_empty(), "{part}: empty recipe");
        assert!(specs.len() <= 6, "{part}: recipe over cap");
    }
    let barrel = parse_recipe_row(table.get("barrel.long").expect("barrel.long row")).unwrap();
    assert_eq!(barrel.len(), 3);
    assert_eq!(barrel[0].offset, [0.11, 0.001, 0.0]);
    assert_eq!(barrel[0].scale, 1.2);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn auto_fit_export_parses_with_the_mod_loader() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tools")
        .join("parts-viewer")
        .join("auto-fit-fixture.toml");
    let root = std::env::temp_dir().join(format!(
        "bolt-on-auto-fit-export-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::copy(&source, root.join("config-attachment-models.toml")).unwrap();

    let (table, warnings) = load_attachment_model_table(Some(&root));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(table.len(), 58, "auto-fit table lost or added rows");
    for (part, raw) in &table {
        let specs = parse_recipe_row(raw)
            .unwrap_or_else(|error| panic!("auto-fit row {part} did not parse: {error}"));
        assert!(!specs.is_empty(), "{part}: empty recipe");
        assert!(specs.len() <= 6, "{part}: recipe over cap");
        for spec in specs {
            assert!(spec.offset.iter().all(|value| value.is_finite()));
            assert!(spec.offset.iter().all(|value| value.abs() <= 0.5));
            assert!(spec.scale.is_finite() && spec.scale >= 0.25);
        }
    }
    let _ = fs::remove_dir_all(&root);
}
