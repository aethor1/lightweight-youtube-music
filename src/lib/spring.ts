import { cubicOut } from "svelte/easing";

// Keep the shared transition API with short compositor-only ease-outs.

export interface SpringOpts {
  stiffness: number;
  damping: number;
  mass?: number;
}

export const presets = {
  snappy: { stiffness: 945, damping: 51 },
  smooth: { stiffness: 427.5, damping: 37.5 },
  bouncy: { stiffness: 765, damping: 25.5 },
} satisfies Record<string, SpringOpts>;

export type Preset = keyof typeof presets;

export function springCss(_o: SpringOpts) {
  return { easing: "ease-out", ms: 200 };
}

export function springEase(_o: SpringOpts) {
  return { ms: 200, ease: cubicOut };
}

export function installCssSprings() {
  const root = document.documentElement.style;
  for (const [k, o] of Object.entries(presets)) {
    const s = springCss(o);
    root.setProperty(`--spring-${k}`, s.easing);
    root.setProperty(`--spring-${k}-ms`, `${s.ms}ms`);
  }
}

// ---- Svelte transitions --------------------------------------------------

interface RiseOpts {
  y?: number;
  x?: number;
  scale?: number;
  preset?: Preset;
}

/** Short fly/scale-in, using only transform and opacity. */
export function rise(_node: Element, { y = 14, x = 0, scale = 1, preset = "smooth" }: RiseOpts = {}) {
  const { ms, ease } = springEase(presets[preset]);
  return {
    duration: ms,
    easing: ease,
    css: (t: number, u: number) => {
      const o = Math.min(1, Math.max(0, t * 1.6));
      const s = 1 - (1 - scale) * u;
      return `transform: translate(${u * x}px, ${u * y}px) scale(${s}); opacity: ${o}`;
    },
  };
}

/** Quick fade-out for leaving content. */
export function sink(_node: Element, { duration = 140, y = -6 }: { duration?: number; y?: number } = {}) {
  return {
    duration: Math.min(duration, 200),
    easing: cubicOut,
    css: (t: number, u: number) => `opacity: ${t}; transform: translateY(${u * y}px)`,
  };
}

export function pop(_node: Element, { preset = "bouncy", from = 0.6 }: { preset?: Preset; from?: number } = {}) {
  const { ms, ease } = springEase(presets[preset]);
  return {
    duration: ms,
    easing: ease,
    css: (t: number, u: number) => `transform: scale(${1 - (1 - from) * u}); opacity: ${Math.min(1, t * 2)}`,
  };
}
