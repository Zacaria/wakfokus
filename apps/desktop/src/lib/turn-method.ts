import type { RuntimeSnapshot, UserConfig } from './types';

export function ocrStatusText(
  runtime: RuntimeSnapshot,
  config: UserConfig,
): { tone: 'warning' | 'neutral' | 'success'; text: string } {
  const detection = config.detection;
  if (runtime.permission !== 'granted')
    return { tone: 'warning', text: "Autorisez l'enregistrement de l'écran pour utiliser l'OCR." };
  if (!runtime.windows.length) return { tone: 'neutral', text: "En attente d'une fenêtre Wakfu." };
  if (
    detection.pass_detection_enabled &&
    !detection.pass_template &&
    (!detection.ocr_enabled || runtime.ocr_models_missing)
  )
    return { tone: 'warning', text: 'Calibrez le bouton Passer pour détecter votre tour.' };
  if (runtime.ocr_models_missing && detection.ocr_enabled)
    return {
      tone: 'warning',
      text: 'Modèles de lecture absents : seul le bouton Passer est détecté.',
    };
  if (!detection.pass_detection_enabled && !detection.ocr_enabled)
    return { tone: 'warning', text: "Activez au moins une détection dans l'onglet OCR." };
  if (runtime.windows.some((window) => window.screen?.in_fight))
    return { tone: 'success', text: 'Combat détecté.' };
  return { tone: 'neutral', text: "Prêt. En attente d'un combat." };
}
