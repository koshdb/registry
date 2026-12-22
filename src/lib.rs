//! A registration describes a source revision. It never authorizes installation.
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Read, path::Path};

pub mod review;

const MAX_ENTRIES: usize = 4096;
const MAX_ENTRY: u64 = 4096;
const OFFICIAL_ID: u64 = 366121442;

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Driver,
    Plugin,
    Package,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum Permission {
    Database,
    LocalFiles,
    NativeCode,
    Network,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Entry {
    id: String,
    kind: Kind,
    name: String,
    version: String,
    repository: String,
    revision: String,
    owner_id: u64,
    permissions: Vec<Permission>,
}

fn slug(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

fn revision(s: &str) -> bool {
    s.len() == 40
        && !s.bytes().all(|b| b == b'0')
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn parse_version(s: &str) -> Result<Version> {
    let version = Version::parse(s).map_err(|_| anyhow::anyhow!("Expected major.minor.patch"))?;
    ensure!(
        s.len() <= 32 && version.pre.is_empty() && version.build.is_empty(),
        "Use a stable version number"
    );
    Ok(version)
}

fn split_id(id: &str) -> Result<(&str, &str)> {
    let (owner, name) = id.split_once('/').context("Expected namespace/name")?;
    ensure!(
        slug(owner, 39) && slug(name, 64),
        "Invalid namespace or listing slug"
    );
    Ok((owner, name))
}

impl Entry {
    fn parse(id: &str, bytes: &[u8]) -> Result<Self> {
        let (owner, name) = split_id(id)?;
        ensure!(bytes.len() as u64 <= MAX_ENTRY, "Entry exceeds 4 KiB");
        let e: Self = serde_json::from_slice(bytes).map_err(|err| {
            anyhow::anyhow!(
                "Invalid entry at line {}, column {}. Compare with the schema.",
                err.line(),
                err.column()
            )
        })?;
        ensure!(id == e.id, "Entry ID must match its path");
        ensure!(
            (1..=9007199254740991).contains(&e.owner_id),
            "Invalid GitHub owner ID"
        );
        ensure!(
            (owner == "koshdb") == (e.owner_id == OFFICIAL_ID),
            "Reserved owner ID or namespace"
        );
        ensure!(
            e.name.len() <= 80
                && e.name.trim() == e.name
                && e.name.starts_with(|c: char| c.is_ascii_alphanumeric())
                && e.name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" .#+/()-".contains(&b)),
            "Use a short display name"
        );
        parse_version(&e.version)?;
        let repo = e
            .repository
            .strip_prefix("https://github.com/")
            .and_then(|path| path.strip_prefix(owner))
            .and_then(|path| path.strip_prefix('/'))
            .context("Use an HTTPS GitHub repository owned by this namespace")?;
        ensure!(slug(repo, 100), "Invalid repository slug");
        if owner == "koshdb" {
            let prefix = match e.kind {
                Kind::Driver => "driver",
                Kind::Plugin => "plugin",
                Kind::Package => "package",
            };
            ensure!(
                repo == format!("{prefix}-{name}"),
                "Incorrect official repository for this kind"
            );
        }
        ensure!(
            revision(&e.revision),
            "Use the full lowercase 40-character source commit"
        );
        for (i, p) in e.permissions.iter().enumerate() {
            ensure!(!e.permissions[..i].contains(p), "Duplicate permission");
        }
        if e.kind == Kind::Driver {
            ensure!(
                e.permissions.contains(&Permission::Database)
                    && e.permissions.contains(&Permission::NativeCode),
                "Drivers require database and native-code"
            );
        }
        Ok(e)
    }
}

pub struct Registry(BTreeMap<String, Entry>);

fn read_regular(path: &Path, limit: u64) -> Result<Vec<u8>> {
    ensure!(
        path.symlink_metadata()?.is_file(),
        "Expected a regular file"
    );
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "File is too large");
    Ok(bytes)
}

impl Registry {
    pub fn load(root: &Path) -> Result<Self> {
        let dir = root.join("entries");
        ensure!(
            dir.symlink_metadata()?.is_dir(),
            "Expected entries directory"
        );
        let mut entries = BTreeMap::new();
        for namespace in fs::read_dir(dir)? {
            let namespace = namespace?;
            let owner = namespace
                .file_name()
                .into_string()
                .map_err(|_| anyhow::anyhow!("Invalid owner"))?;
            ensure!(
                namespace.file_type()?.is_dir() && slug(&owner, 39),
                "Invalid namespace directory"
            );
            for file in fs::read_dir(namespace.path())? {
                let file = file?;
                let name = file.file_name();
                let stem = name
                    .to_str()
                    .and_then(|n| n.strip_suffix(".json"))
                    .context("Expected a JSON entry")?;
                let id = format!("{owner}/{stem}");
                split_id(&id)?;
                let bytes = read_regular(&file.path(), MAX_ENTRY)?;
                let e = Entry::parse(&id, &bytes).with_context(|| format!("Invalid entry {id}"))?;
                ensure!(entries.insert(id, e).is_none(), "Duplicate entry");
                ensure!(entries.len() <= MAX_ENTRIES, "Too many entries");
            }
        }
        Ok(Self(entries))
    }

    pub fn index(&self) -> Result<Vec<u8>> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Index<'a> {
            schema_version: u8,
            entries: Vec<&'a Entry>,
        }
        ensure!(
            !self.0.is_empty() && self.0.len() <= MAX_ENTRIES,
            "Invalid entry count"
        );
        let mut names = BTreeMap::new();
        let mut ids = BTreeMap::new();
        for e in self.0.values() {
            let (owner, _) = split_id(&e.id)?;
            ensure!(
                *names.entry(owner).or_insert(e.owner_id) == e.owner_id
                    && *ids.entry(e.owner_id).or_insert(owner) == owner,
                "Namespace and owner ID must have a one-to-one mapping"
            );
        }
        let mut bytes = serde_json::to_vec_pretty(&Index {
            schema_version: 1,
            entries: self.0.values().collect(),
        })?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}

pub fn check(root: &Path) -> Result<()> {
    let expected = Registry::load(root)?.index()?;
    ensure!(
        read_regular(&root.join("index.json"), expected.len() as u64)? == expected,
        "Stale index. Run cargo run --locked -- build"
    );
    Ok(())
}
