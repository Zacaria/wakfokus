import { getContext, setContext } from 'svelte';
import { writable, type Writable } from 'svelte/store';

const TABS_CONTEXT = Symbol('tabs');

export type TabsContext = {
  value: Writable<string>;
  setValue: (value: string) => void;
};

export function createTabsContext(initial: string, onChange: (value: string) => void) {
  const store = writable(initial);
  const ctx: TabsContext = {
    value: store,
    setValue: (next: string) => {
      store.set(next);
      onChange(next);
    },
  };
  setContext(TABS_CONTEXT, ctx);
  return ctx;
}

export function useTabsContext() {
  const ctx = getContext<TabsContext>(TABS_CONTEXT);
  if (!ctx) {
    throw new Error('Tabs components must be used inside <Tabs>');
  }
  return ctx;
}
