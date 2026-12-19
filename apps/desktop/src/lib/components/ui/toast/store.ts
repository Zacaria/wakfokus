import { writable } from 'svelte/store';

export type ToastVariant = 'default' | 'success' | 'warning' | 'error';

export type ToastMessage = {
  id: number;
  title: string;
  description?: string;
  variant?: ToastVariant;
  duration?: number;
  action?: { label: string; run: () => void };
};

const toasts = writable<ToastMessage[]>([]);
let counter = 0;

export function toast(message: Omit<ToastMessage, 'id'>) {
  const duration = message.duration ?? 4000;
  const entry: ToastMessage = { id: ++counter, ...message, duration };
  toasts.update((items) => [...items, entry]);
  setTimeout(() => dismiss(entry.id), duration);
  return entry.id;
}

export function dismiss(id: number) {
  toasts.update((items) => items.filter((toast) => toast.id !== id));
}

export { toasts };
