import { animate, stagger as motionStagger } from 'motion';

export function motionScale(): number {
  return typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
    ? 1.6
    : 1;
}

type Nodes = Element[] | NodeListOf<Element> | HTMLCollection;
type EnterOptions = { y?: number; stagger?: number; duration?: number };
export function enter(nodes: Nodes, opts: EnterOptions = {}) {
  const scale = motionScale();
  return animate(
    Array.from(nodes),
    { opacity: [0, 1], y: [opts.y ?? 12, 0] },
    {
      duration: (opts.duration ?? 0.4) * scale,
      delay: motionStagger((opts.stagger ?? 0.05) * scale),
    },
  );
}

export function countUp(
  el: HTMLElement,
  to: number,
  format: (n: number) => string,
  duration = 0.5,
) {
  return animate(0, to, {
    duration: duration * motionScale(),
    onUpdate: (n) => {
      el.textContent = format(n);
    },
  });
}

export function revealBars(nodes: Nodes) {
  const scale = motionScale();
  return animate(
    Array.from(nodes),
    { clipPath: ['inset(0 100% 0 0)', 'inset(0 0% 0 0)'] },
    { duration: 0.5 * scale, delay: motionStagger(0.05 * scale) },
  );
}

export function enterChildren(node: HTMLElement, opts?: EnterOptions) {
  const animation = enter(node.children, opts);
  return { destroy: () => animation.stop() };
}

export function countTo(
  node: HTMLElement,
  params: { value: number; format: (n: number) => string },
) {
  let current = 0;
  let animation = animate(0, params.value, {
    duration: 0.5 * motionScale(),
    onUpdate: (n) => {
      current = n;
      node.textContent = params.format(n);
    },
  });
  return {
    update(next: typeof params) {
      animation.stop();
      params = next;
      animation = animate(current, next.value, {
        duration: 0.5 * motionScale(),
        onUpdate: (n) => {
          current = n;
          node.textContent = next.format(n);
        },
      });
    },
    destroy() {
      animation.stop();
    },
  };
}
