# Contributing

Write commit messages and pull request titles in English using the Conventional Commits format:

```text
type(optional-scope)!: subject
```

Use a lowercase type (such as `feat`, `fix`, or `docs`), an optional nonempty scope, an optional `!` for a breaking change, and a nonempty English subject on one line. The PR title check validates the format, not the language.

Examples:

- `feat(kikimeter): add fight history`
- `fix!: remove obsolete configuration`

## Lint

Pull requests check the title, every commit message, and code. Run these checks locally:

```sh
npx --yes --package @commitlint/cli@21.3.0 --package @commitlint/config-conventional@21.3.0 commitlint --from <base-sha> --to HEAD --verbose
uvx ruff@0.17.8 check .
npx --yes @biomejs/biome@2.6.12 lint .
# macOS: Tauri needs the frontend directory, even for Clippy.
mkdir -p apps/desktop/dist
cargo clippy --workspace --locked --all-targets -- -D warnings
```

Node.js 24 and `uv` are required for these pinned tools. The Java application under `reference/java-app` is a reference copy and is excluded from linting. Biome checks Svelte scripts and styles with experimental HTML support; Svelte's own checks remain necessary.

Optionally install Lefthook (`lefthook install`) to check commit messages and staged code on commit, and the full lint checks on push. Clippy runs on push only on macOS when both `cargo` and `xcrun` are available. Git hooks are shared across worktrees.
