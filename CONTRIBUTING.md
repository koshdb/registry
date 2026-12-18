# Register a driver, plugin or package

Use a personal GitHub namespace for a community listing. The login that opens the pull request must own the source repository and match the numeric account ID on the listing. Recycled logins cannot take over an existing listing. Contact a maintainer before an organization submission, transfer or removal. Those operations need separate review.

## Submit one listing

1. Fork this repository, create a branch and copy [the template](examples/entry.template.json) to `entries/<github-login>/<slug>.json`. Use lowercase. The file path and `id` must match. The template contains placeholders and will fail validation until completed.
2. Replace the owner ID with the numeric ID from `gh api user --jq .id`. Use the same lowercase namespace for `id` and the public repository owner.
3. Select `driver`, `plugin` or `package`. Give the listing a short display name and a version in `major.minor.patch` form. Use the full lowercase commit from `git rev-parse HEAD` in the **source** repository. Push the source there before opening a registration.
4. List every required permission. Link the exact manifest, license, test and build instructions in the pull request. Explain the data accessed and why.
5. In the registry checkout run the commands below. Submit just your JSON file and the generated `index.json`. Rebase on the latest main branch and regenerate the index if another registration landed first.

```sh
cargo run --locked -- build
cargo run --locked -- check
git diff -- index.json
```

Use lowercase ASCII letters, digits or single interior hyphens for login, slug and repository name. The [schema](schemas/entry.schema.json) covers the structure. The Rust checker additionally verifies the namespace, path, ownership and version relationship. Updates require a higher version and a new revision. Owner ID, repository and kind must remain unchanged.

## Declare permissions

| Value | Meaning |
| --- | --- |
| `native-code` | Launches a native executable with the operating system privileges of the user. |
| `database` | Receives connection details or reads or modifies a database. |
| `local-files` | Reads or writes local files, including database files. |
| `network` | Connects to remote services or database endpoints. |

Drivers must declare at least `native-code` and `database`. Pure data with no executable or service access can declare `[]`. Permissions are declarations for review. Native code can act beyond its declarations. Review the source and runtime protections separately.

## Maintainer review

- Verify that the pull request author controls the account, ID and repository. Check the repository at its pinned commit, including redirects, renamed accounts, license, manifest and version. GitHub ownership and commit availability require human verification.
- Inspect the changes since the previous revision, especially native dependencies, build scripts, credentials, access to files, network destinations and additional permissions. Do not run untrusted builds on a machine containing credentials or customer data.
- Confirm the source path and published instructions, then check for misleading names, conflicts or undeclared behavior. Decline unclear ownership or permissions. Never approve based solely on a green check.
- The reserved `koshdb/` namespace accepts the designated maintainer's official submissions. Related official entries may be updated together. Keep registry code changes in a separate pull request.

The [workflow](.github/workflows/registry.yml) checks the trusted base and reads the proposed JSON as Git blobs. It never checks out the proposed tree. It verifies the exact pull request head and uses the pull request author's login and numeric ID. All registration data stays offline during validation. For local reproduction, start with a clean trusted base checkout with the proposed Git objects already fetched.

```sh
cargo run --locked -- review "$HEAD_SHA" "$AUTHOR_LOGIN" "$AUTHOR_ID"
```

Use a protected main branch and require review of the current head. After a new push, review the new source revision and permissions again. For a disputed listing, pause consumption downstream and contact the maintainer privately. The registration command rejects deletions and ownership transfers.
