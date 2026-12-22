# Kosh Registry

[Kosh](https://github.com/koshdb/kosh) developers can register a driver, plugin or package by submitting a small JSON file and a rebuilt [source index](index.json). Each listing identifies its publisher, repository, source commit and declared permissions. The index supplies discovery metadata only. It never grants permission to install, execute code or access a database.

[Register a listing](CONTRIBUTING.md) · [Entry schema](schemas/entry.schema.json) · [Template](examples/entry.template.json)

## Official sources

Each listing points to one repository and an exact commit. The repository name combines the kind and listing name. For example, [driver-mysql](https://github.com/koshdb/driver-mysql) serves both MySQL and MariaDB. [driver-redis](https://github.com/koshdb/driver-redis) serves Redis and Valkey. Shared protocol code lives in the [driver SDK](https://github.com/koshdb/drivers).

[SQL Essentials](https://github.com/koshdb/plugin-sql-essentials) and [Query Recipes](https://github.com/koshdb/plugin-query-recipes) contribute data through `extension.toml`. [Kosh Tools](https://github.com/koshdb/plugin-kosh-tools) runs the local desktop command through standard input and output. The [themes package](https://github.com/koshdb/package-themes) contains the catalog and individual theme packs.

## Use the index

Read `index.json` as UTF-8 JSON. Check that `schemaVersion` is `1` before reading `entries`. Each entry has the same fields as its registration. Entries are sorted by full ID. Use the complete ID as the key and show its namespace alongside the name. Only the reserved `koshdb/` namespace represents official listings.

A source permalink is the repository followed by `/tree/` and the full revision. Review source and declared permissions before using any package. The desktop verifies supported native binaries separately against its own pinned digests.

## Run locally

Use stable Rust with edition 2024 and Git. Build the checker once to cache dependencies.

```sh
cargo build --locked
cargo run --offline --locked -- build
cargo run --offline --locked -- check
cargo test --locked
```

The first command downloads any missing build dependencies. The remaining index operations use local files. A clean checkout should produce a byte-identical index. The checker limits a listing to 4 KiB and the registry to 4,096 entries.

Licensed under [Apache 2.0](LICENSE).
