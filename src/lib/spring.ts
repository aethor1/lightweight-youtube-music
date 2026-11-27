// Real spring physics, baked into easing curves so CSS transitions and Svelte
// transitions move like Figma's "spring" smart-animate presets.

export interface SpringOpts {
  stiffness: number;
  damping: number;
  mass?: number;
}

export const presets = {
  snappy: { stiffness: 945, damping: 51 },
  smooth: { stiffness: 427.5, damping: 37.5 },
  gentle: { stiffness: 247.5, damping: 28.5 },
  bouncy: { stiffness: 765, damping: 25.5 },
  lyric: { stiffness: 140, damping: 22 },
} satisfies Record<string, SpringOpts>;

export type Preset = keyof typeof presets;

const cache = new Map<string, { pts: number[]; duration: number }>();

function simulate({ stiffness, damping, mass = 1 }: SpringOpts) {
  const key = `${stiffness}/${damping}/${mass}`;
  const hit = cache.get(key);
  if (hit) return hit;
  const dt = 1 / 240;
  let x = 0;
  let v = 0;
  let t = 0;
  let rest = 0;
  const pts = [0];
  while (t < 4) {
    const f = -stiffness * (x - 1) - damping * v;
    v += (f / mass) * dt;
    x += v * dt;
    t += dt;
    pts.push(x);
    if (Math.abs(x - 1) < 0.0015 && Math.abs(v) < 0.02) {
      if (++rest > 10) break;
    } else rest = 0;
  }
  pts[pts.length - 1] = 1;
  const out = { pts, duration: t };
  cache.set(key, out);
  return out;
}

export function springCss(o: SpringOpts) {
  const { pts, duration } = simulate(o);
  const n = 56;
  const stops: string[] = [];
  for (let i = 0; i <= n; i++) stops.push(pts[Math.round((i / n) * (pts.length - 1))].toFixed(4));
  return { easing: `linear(${stops.join(", ")})`, ms: Math.round(duration * 1000) };
}

export function springEase(o: SpringOpts) {
  const { pts, duration } = simulate(o);
  return {
    ms: duration * 1000,
    ease: (t: number) => {
      const f = Math.min(1, Math.max(0, t)) * (pts.length - 1);
      const i = Math.floor(f);
      const a = pts[i];
      const b = pts[Math.min(i + 1, pts.length - 1)];
      return a + (b - a) * (f - i);
    },
  };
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
  delay?: number;
  preset?: Preset;
  blur?: number;
}

/** Spring-driven fly/scale/blur-in. Overshoot is allowed on transform, not opacity. */
export function rise(_node: Element, { y = 14, x = 0, scale = 1, delay = 0, preset = "smooth", blur = 0 }: RiseOpts = {}) {
  const { ms, ease } = springEase(presets[preset]);
  return {
    delay,
    duration: ms,
    easing: ease,
    css: (t: number, u: number) => {
      const o = Math.min(1, Math.max(0, t * 1.6));
      const s = 1 - (1 - scale) * u;
      const b = blur ? `filter: blur(${Math.max(0, u * blur)}px);` : "";
      return `transform: translate(${u * x}px, ${u * y}px) scale(${s}); opacity: ${o}; ${b}`;
    },
  };
}

/** Quick fade-out used for leaving content so new content's spring reads clearly. */
export function sink(_node: Element, { duration = 140, y = -6 }: { duration?: number; y?: number } = {}) {
  return {
    duration,
    css: (t: number, u: number) => `opacity: ${t}; transform: translateY(${u * y}px)`,
  };
}

export function pop(_node: Element, { preset = "bouncy", from = 0.6, delay = 0 }: { preset?: Preset; from?: number; delay?: number } = {}) {
  const { ms, ease } = springEase(presets[preset]);
  return {
    delay,
    duration: ms,
    easing: ease,
    css: (t: number, u: number) => `transform: scale(${1 - (1 - from) * u}); opacity: ${Math.min(1, t * 2)}`,
  };
}
