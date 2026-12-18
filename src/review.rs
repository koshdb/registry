//! Compare against the trusted checkout. Candidate files stay in the Git object
//! database. No candidate URL, executable, hook, filter or build script is used.
use super::{Entry, MAX_ENTRY, Registry, parse_version, revision, split_id};
use anyhow::{Context, Result, ensure};
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
};

const MAINTAINER: u64 = 87363834;

fn git(root: &Path, args: &[&str], limit: u64) -> Result<Vec<u8>> {
    let mut child = Command::new("git")
        .current_dir(root)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut bytes = Vec::new();
    let result = child
        .stdout
        .take()
        .unwrap()
        .take(limit + 1)
        .read_to_end(&mut bytes);
    let status = child.wait()?;
    result?;
    ensure!(bytes.len() as u64 <= limit, "Review input too large");
    ensure!(status.success(), "Unable to read candidate objects");
    Ok(bytes)
}

fn blob(root: &Path, head: &str, path: &str, limit: u64) -> Result<Vec<u8>> {
    let meta = git(root, &["ls-tree", "-z", head, "--", path], 256)?;
    ensure!(
        meta.starts_with(b"100644 blob "),
        "Only regular, non-executable files may be submitted"
    );
    git(
        root,
        &["cat-file", "blob", &format!("{head}:{path}")],
        limit,
    )
}

fn validate_change(
    entry: &Entry,
    previous: Option<&Entry>,
    login: &str,
    author_id: u64,
) -> Result<()> {
    let (owner, _) = split_id(&entry.id)?;
    if owner == "koshdb" {
        ensure!(author_id == MAINTAINER, "Official namespace is reserved");
    } else {
        ensure!(
            login.eq_ignore_ascii_case(owner) && author_id == entry.owner_id,
            "PR author must own the namespace and match ownerId"
        );
    }
    if let Some(old) = previous {
        ensure!(
            entry.kind == old.kind
                && entry.repository == old.repository
                && entry.owner_id == old.owner_id,
            "Cannot replace the listing owner, kind or repository"
        );
        ensure!(
            parse_version(&entry.version)? > parse_version(&old.version)?,
            "Increment the version for updates"
        );
        ensure!(
            entry.revision != old.revision,
            "An update requires a new source revision"
        );
    }
    Ok(())
}

pub fn run(root: &Path, head: &str, login: &str, author_id: u64) -> Result<()> {
    compare(root, "HEAD", head, login, author_id)
}

fn compare(root: &Path, base: &str, head: &str, login: &str, author_id: u64) -> Result<()> {
    ensure!(revision(head), "Expected the exact PR head commit");
    let changes = git(
        root,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--name-only",
            "-z",
            base,
            head,
            "--",
        ],
        65536,
    )?;
    let paths: Vec<_> = std::str::from_utf8(&changes)?
        .split_terminator('\0')
        .collect();
    if !paths
        .iter()
        .any(|p| *p == "index.json" || *p == "entries" || p.starts_with("entries/"))
    {
        ensure!(
            author_id == MAINTAINER,
            "Submit only registration data. Discuss registry changes with the maintainer."
        );
        println!("Maintainer change outside registry data. No candidate code was run.");
        return Ok(());
    }
    ensure!(
        paths.contains(&"index.json") && paths.len() >= 2,
        "Submit entries with their generated index"
    );
    ensure!(
        paths.len() == 2 || author_id == MAINTAINER,
        "Submit one listing per PR"
    );
    let mut registry = Registry::load(root)?;
    for path in paths.into_iter().filter(|p| *p != "index.json") {
        let id = path
            .strip_prefix("entries/")
            .and_then(|s| s.strip_suffix(".json"))
            .context("Keep registration and code changes separate")?;
        split_id(id)?;
        let entry = Entry::parse(id, &blob(root, head, path, MAX_ENTRY)?)?;
        validate_change(&entry, registry.0.get(id), login, author_id)?;
        registry.0.insert(id.to_string(), entry);
    }
    let expected = registry.index()?;
    ensure!(
        blob(root, head, "index.json", expected.len() as u64)? == expected,
        "The submitted index differs from the reviewed entries. Rebase and rebuild."
    );
    Ok(())
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
