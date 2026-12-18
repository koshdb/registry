use anyhow::{Result, bail};
use kosh_registry::{Registry, check, review};
use std::{env, fs, io::Write, path::Path};

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let root = Path::new(".");
    match args.as_slice() {
        [cmd] if cmd == "build" => {
            let bytes = Registry::load(root)?.index()?;
            let tmp = root.join(format!(".index.{}.tmp", std::process::id()));
            let mut file = fs::File::create_new(&tmp)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(tmp, root.join("index.json"))?;
            println!("Generated index.json");
        }
        [cmd] if cmd == "check" => {
            check(root)?;
            println!("Index is current");
        }
        [cmd, head, login, id] if cmd == "review" => {
            review::run(root, head, login, id.parse()?)?;
            println!("Registration checks passed. Maintainer review is still required.");
        }
        _ => bail!(
            "Usage: kosh-registry build | check | review <head-sha> <author-login> <author-id>"
        ),
    }
    Ok(())
}
