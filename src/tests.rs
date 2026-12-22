use super::*;
use crate::{OFFICIAL_ID, Permission};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs};

const ID: &str = "sample/tool";

fn fixture() -> Value {
    json!({
        "id": ID, "kind": "plugin", "name": "Tool", "version": "1.0.0",
        "repository": "https://github.com/sample/tool", "ownerId": 42,
        "revision": "1".repeat(40), "permissions": ["native-code"]
    })
}

fn parse(value: &Value) -> Result<Entry> {
    Entry::parse(ID, &serde_json::to_vec(value)?)
}

#[test]
fn malformed_registrations_are_rejected() {
    for (field, value) in [
        ("id", json!("other/tool")),
        ("name", json!("tool\n")),
        ("version", json!("v1.0.0")),
        ("version", json!("1.1.0-rc")),
        ("ownerId", json!(OFFICIAL_ID)),
        ("revision", json!("0".repeat(40))),
        ("revision", json!("main")),
        ("repository", json!("https://github.com/sample-other/tool")),
        (
            "repository",
            json!("https://github.com/sample/tool?redirect"),
        ),
        ("permissions", json!(["native-code", "native-code"])),
        ("permissions", json!(["unknown"])),
        ("downloadUrl", json!("unsupported")),
        ("kind", json!("driver")),
    ] {
        let mut data = fixture();
        data[field] = value;
        assert!(parse(&data).is_err(), "{field}");
    }
    assert!(Entry::parse(ID, &vec![b' '; MAX_ENTRY as usize + 1]).is_err());
    for bad in [
        "../tool",
        "sample/../../tool",
        "Sample/tool",
        "sample/lib.rs",
    ] {
        assert!(split_id(bad).is_err());
    }
}

#[test]
fn community_namespaces_require_both_login_and_numeric_id() -> Result<()> {
    let entry = parse(&fixture())?;
    validate_change(&entry, None, "Sample", 42)?;
    assert!(validate_change(&entry, None, "sample", 8).is_err());
    assert!(validate_change(&entry, None, "outside", 42).is_err());
    Ok(())
}

#[test]
fn official_namespace_is_reserved() -> Result<()> {
    let official = Entry::parse(
        "koshdb/themes",
        include_bytes!("../entries/koshdb/themes.json"),
    )?;
    assert!(validate_change(&official, None, "sample", 42).is_err());
    validate_change(&official, None, "Unstring", MAINTAINER)
}

#[test]
fn immutability_and_release_order_are_enforced() -> Result<()> {
    let original = parse(&fixture())?;
    let mut next = parse(&fixture())?;
    next.version = "1.0.1".into();
    assert!(validate_change(&next, Some(&original), "sample", 42).is_err());
    next.revision = "2".repeat(40);
    validate_change(&next, Some(&original), "sample", 42)?;
    assert!(validate_change(&original, Some(&next), "sample", 42).is_err());
    next.repository = "https://github.com/sample/other".into();
    assert!(validate_change(&next, Some(&original), "sample", 42).is_err());
    Ok(())
}

#[test]
fn sorted_index_rejects_reused_namespaces_or_accounts() -> Result<()> {
    let original = parse(&fixture())?;
    let mut next = parse(&fixture())?;
    next.id = "sample/b".into();
    next.permissions.push(Permission::Database);
    let mut registry = Registry(BTreeMap::from([
        (original.id.clone(), original),
        (next.id.clone(), next),
    ]));
    let bytes = registry.index()?;
    let index: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(index["schemaVersion"], 1);
    assert_eq!(index["entries"][0]["id"], "sample/b");
    assert_eq!(index["entries"][1]["id"], ID);
    let second = registry.0.get_mut(ID).unwrap();
    second.owner_id = 55;
    assert!(registry.index().is_err());
    let second = registry.0.get_mut(ID).unwrap();
    second.owner_id = 42;
    second.id = "other/tool".into();
    assert!(registry.index().is_err());
    Ok(())
}

#[test]
fn compare_reads_blobs_and_rejects_stale_indexes_and_mixed_changes() -> Result<()> {
    let scratch = tempfile::Builder::new()
        .prefix("registry-test")
        .tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("target"))?;
    let root = scratch.path();
    git(root, &["init", "-q"], 256)?;
    let tree = || -> Result<String> {
        git(root, &["add", "--all"], 512)?;
        Ok(String::from_utf8(git(root, &["write-tree"], 64)?)?
            .trim()
            .to_string())
    };
    let official = root.join("entries/koshdb");
    fs::create_dir_all(&official)?;
    fs::write(
        official.join("themes.json"),
        include_bytes!("../entries/koshdb/themes.json"),
    )?;
    let index = root.join("index.json");
    let original = Registry::load(root)?.index()?;
    fs::write(&index, &original)?;
    let base = tree()?;
    let community = root.join("entries/sample");
    fs::create_dir_all(&community)?;
    let path = community.join("tool.json");
    fs::write(&path, serde_json::to_vec(&fixture())?)?;
    fs::write(&index, b"[]")?;
    let stale = tree()?;
    fs::write(&index, Registry::load(root)?.index()?)?;
    let proposed = tree()?;
    fs::write(
        root.join("build.rs"),
        "compile_error!(\"This file must never run.\");",
    )?;
    let mixed = tree()?;
    fs::remove_file(path)?;
    fs::write(index, original)?;
    compare(root, &base, &proposed, "sample", 42)?;
    assert!(compare(root, &base, &stale, "sample", 42).is_err());
    assert!(compare(root, &base, &mixed, "sample", 42).is_err());
    assert!(compare(root, &base, &mixed, "Unstring", MAINTAINER).is_err());
    assert!(compare(root, &base, &proposed, "sample", 33).is_err());
    Ok(())
}

#[test]
fn official_source_must_match_the_kind_and_entire_slug() -> Result<()> {
    let id = "koshdb/mysql";
    let source = include_str!("../entries/koshdb/mysql.json");
    Entry::parse(id, source.as_bytes())?;
    for wrong in [
        "driver-redis",
        "plugin-mysql",
        "drivers",
        "driver-mysql-dev",
    ] {
        assert!(Entry::parse(id, source.replace("driver-mysql", wrong).as_bytes()).is_err());
    }
    Ok(())
}
