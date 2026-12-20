// Build label shown in the main window footer. vite.config.ts resolves the
// commit at build time and injects __WAKFOCUS_VERSION__ / __WAKFOCUS_COMMIT__.
export function buildLabel(version: string, commit: string): string {
  return commit ? `v${version} · ${commit}` : `v${version}`;
}

// Order: WAKFOCUS_COMMIT env, then git, then build-commit.txt, which
// `git archive` fills through export-subst (Mac builds have no .git).
export function resolveCommit(source: { env?: string; git: () => string; stamp: string }): string {
  if (source.env?.trim()) return source.env.trim();
  try {
    const commit = source.git().trim();
    if (commit) return commit;
  } catch {
    // not a git checkout
  }
  const stamp = source.stamp.trim();
  return stamp.startsWith("$Format") ? "" : stamp;
}
