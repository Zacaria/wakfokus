import { writable } from 'svelte/store';
// Node's native TypeScript test runner requires the explicit extension.
// @ts-expect-error -- Vite resolves this TypeScript import without emitting it.
import { dismiss, toast } from './components/ui/toast/store.ts';

type Action = {
  run: () => void | Promise<void>;
  timer: ReturnType<typeof setTimeout>;
  toastId: number;
};
const pending = new Map<string, Action>();
const inFlight = new Set<string>();
export const pendingRemovals = writable<Set<string>>(new Set());

function clear(key: string, action: Action): boolean {
  if (pending.get(key) !== action) return false;
  pending.delete(key);
  clearTimeout(action.timer);
  dismiss(action.toastId);
  pendingRemovals.update((keys) => {
    const next = new Set(keys);
    next.delete(key);
    return next;
  });
  return true;
}

async function execute(key: string, action: Action): Promise<void> {
  if (pending.get(key) !== action) return;
  // Remove from the map before running, so unload and the timer cannot execute twice.
  pending.delete(key);
  inFlight.add(key);
  clearTimeout(action.timer);
  dismiss(action.toastId);
  try {
    await action.run();
  } catch {
    toast({ title: "L'action n'a pas pu être effectuée", variant: 'error' });
  } finally {
    inFlight.delete(key);
    pendingRemovals.update((keys) => {
      const next = new Set(keys);
      next.delete(key);
      return next;
    });
  }
}

export function deferWithUndo({
  key,
  message,
  run,
  delayMs = 6000,
}: {
  key: string;
  message: string;
  run: () => void | Promise<void>;
  delayMs?: number;
}): void {
  if (pending.has(key) || inFlight.has(key)) return;
  const action: Action = {
    run,
    timer: undefined as unknown as ReturnType<typeof setTimeout>,
    toastId: 0,
  };
  pending.set(key, action);
  pendingRemovals.update((keys) => new Set([...keys, key]));
  action.timer = setTimeout(() => {
    void execute(key, action);
  }, delayMs);
  action.toastId = toast({
    title: message,
    duration: delayMs,
    action: {
      label: 'Annuler',
      run: () => {
        if (clear(key, action)) toast({ title: 'Annulé', duration: 2500 });
      },
    },
  });
}

export async function flushPending(): Promise<void> {
  await Promise.all([...pending].map(([key, action]) => execute(key, action)));
}

if (typeof window !== 'undefined') {
  window.addEventListener('beforeunload', () => {
    void flushPending();
  });
  window.addEventListener('pagehide', () => {
    void flushPending();
  });
}
