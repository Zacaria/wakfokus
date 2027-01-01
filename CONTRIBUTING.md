# Contributing

Please follow the [Code of Conduct](CODE_OF_CONDUCT.md) and report vulnerabilities as described in [SECURITY.md](SECURITY.md).

Write commit messages and pull request titles in English using the Conventional Commits format:

```text
type(optional-scope)!: subject
```

Use a lowercase type (such as `feat`, `fix`, or `docs`), an optional nonempty scope, an optional `!` for a breaking change, and a nonempty English subject on one line. The PR title check validates the format, not the language.

Examples:

- `feat(kikimeter): add fight history`
- `fix!: remove obsolete configuration`

## Format and lint

Format the code before committing:

```sh
uvx ruff@0.17.8 format .
npx --yes @biomejs/biome@2.6.12 format --write .
cargo fmt --all
```

Pull requests check the title; pull requests and pushes to `main` check every commit message, code, formatting, types, and workflow files. Warnings fail. Run these checks locally:

```sh
npx --yes --package @commitlint/cli@21.3.0 --package @commitlint/config-conventional@21.3.0 commitlint --from <base-sha> --to HEAD --verbose
uvx ruff@0.17.8 check .
uvx ruff@0.17.8 format --check .
npx --yes @biomejs/biome@2.6.12 ci --error-on-warnings .
(cd apps/desktop && pnpm install --frozen-lockfile && pnpm check)
uvx --from actionlint-py==1.7.12.25 actionlint
cargo fmt --all -- --check
# macOS: Tauri needs the frontend directory, even for Clippy.
mkdir -p apps/desktop/dist
cargo clippy --workspace --locked --all-targets -- -D warnings
```

Node.js 24 and `uv` are required for these pinned tools. The Java application under `reference/java-app` is a reference copy and is excluded from linting and formatting. Generated data files, Markdown, and `.svelte` files are not formatted. Biome checks Svelte scripts and styles with experimental HTML support; Svelte's own checks remain necessary.

Optionally install Lefthook (`lefthook install`) to check commit messages, format and check staged code on commit, and run the full code checks on push. Clippy runs only on macOS when both `cargo` and `xcrun` are available. Git hooks are shared across worktrees.

## Releases

1. Update the version in `apps/desktop/package.json`, `apps/desktop/src-tauri/Cargo.toml`, and `apps/desktop/src-tauri/tauri.conf.json`, then run `cargo check` to refresh `Cargo.lock`.
2. Add the new version at the top of `CHANGELOG.md`:

   ```sh
   echo '{"version":"<version>"}' > /tmp/version.json
   npx --yes --package conventional-changelog@8.1.3 --package conventional-changelog-conventionalcommits@10.4.3 \
     conventional-changelog -p conventionalcommits -c /tmp/version.json
   ```

3. The command writes above the title: move `# Changelog` back to the first line.
4. Merge the pull request, then run `gh release create v<version> --generate-notes`.
