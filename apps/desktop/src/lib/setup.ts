import type { PermissionState, TurnFollowPayload } from './types';

export type SetupStepId = 'game' | 'accessibility' | 'java' | 'turn';
export type SetupStep = { id: SetupStepId; title: string; done: boolean };
export function setupSteps(turn: TurnFollowPayload, permission: PermissionState): SetupStep[] {
  const received = turn.signal === 'received' || !!turn.last_turn_at;
  return [
    { id: 'game', title: 'Trouver Wakfu', done: !!turn.game_dir },
    ...(turn.needs_accessibility
      ? [
          {
            id: 'accessibility' as const,
            title: "Autoriser l'accessibilité",
            done: permission === 'granted',
          },
        ]
      : []),
    { id: 'java', title: "Ajouter l'option Java", done: turn.signal === 'waiting' || received },
    { id: 'turn', title: 'Recevoir un premier tour', done: received },
  ];
}
export function currentStep(steps: SetupStep[]): SetupStepId | null {
  return steps.find((step) => !step.done)?.id ?? null;
}
