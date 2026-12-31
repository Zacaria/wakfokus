import type { TurnFollowPayload } from './types';

export function turnFollowText(payload: TurnFollowPayload): {
  tone: 'neutral' | 'warning' | 'success' | 'error';
  text: string;
} {
  if (payload.error) return { tone: 'error', text: payload.error };
  if (payload.signal === 'missing')
    return {
      tone: 'warning',
      text: "Signal non reçu. Jeu ouvert ? Vérifiez l'option Java du lanceur, puis relancez le jeu.",
    };
  if (payload.signal === 'waiting')
    return { tone: 'neutral', text: 'Option active dans le jeu. En attente du premier tour.' };
  if (payload.signal === 'received') {
    const date = payload.last_turn_at ? new Date(payload.last_turn_at) : null;
    if (payload.last_character && date && !Number.isNaN(date.getTime()))
      return {
        tone: 'success',
        text: `Signal reçu : tour de ${payload.last_character} à ${date.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}`,
      };
    return { tone: 'success', text: 'Signal reçu' };
  }
  return { tone: 'neutral', text: 'Suivi désactivé' };
}
