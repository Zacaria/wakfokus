export function describeEvent(kind: string, characterName: string): string {
  switch (kind) {
    case 'player_turn':
      return `C'est le tour de ${characterName}`;
    case 'end_turn':
      return `Fin du tour de ${characterName}`;
    case 'active_character_observed':
      return `Personnage actif : ${characterName}`;
    case 'active_character_cleared':
      return 'Aucun personnage actif';
    case 'permission_required':
      if (characterName === 'ScreenRecordingRequired')
        return "Autorisation manquante : Enregistrement de l'écran";
      if (characterName === 'AccessibilityRequired')
        return 'Autorisation manquante : Accessibilité';
      return 'Autorisation manquante';
    case 'permission_restored':
      return 'Autorisations rétablies';
    default:
      return kind;
  }
}

const kinds = new Set([
  'player_turn',
  'end_turn',
  'active_character_observed',
  'active_character_cleared',
  'permission_required',
  'permission_restored',
]);

export function describeLogLine(line: string, locale = 'fr-FR'): { time: string; text: string } {
  const parts = line.split('\t');
  if (
    parts.length !== 3 ||
    !kinds.has(parts[1]) ||
    !/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:\d\d)$/.test(parts[0])
  )
    return { time: '', text: line };
  const date = new Date(parts[0]);
  if (Number.isNaN(date.getTime())) return { time: '', text: line };
  const detail = parts[2].replace(/ \([^)]*\)$/, '');
  const time = new Intl.DateTimeFormat(locale, {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
  }).format(date);
  return { time, text: describeEvent(parts[1], detail) };
}
