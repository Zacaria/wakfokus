type LogLocation = {
  log_healthy: boolean;
  log_path?: string | null;
  expected_log_path?: string | null;
  config?: { log_path?: string | null };
};

export function logLocationLines(state: LogLocation): string[] {
  const { log_healthy, log_path, expected_log_path } = state;
  const same = !!log_path && log_healthy && log_path === expected_log_path;
  const chosen = state.config?.log_path ?? log_path;
  const lines =
    log_healthy && log_path
      ? [`Journal lu${same ? ', à son emplacement habituel' : ''} : ${log_path}`]
      : ['Journal introuvable', ...(chosen ? [`Fichier choisi, illisible : ${chosen}`] : [])];
  if (expected_log_path && !same) lines.push(`Emplacement habituel : ${expected_log_path}`);
  return lines;
}
