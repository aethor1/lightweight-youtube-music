import { listen } from "@tauri-apps/api/event";
import { api, img, type Item, type Snapshot } from "./api";

function hex([r, g, b]: number[]) {
  return `rgb(${r} ${g} ${b})`;
}

/** Lift too-dark accents so they stay readable on the dark UI. */
function lift([r, g, b]: number[], minL = 0.55): number[] {
  const l = (Math.max(r, g, b) + Math.min(r, g, b)) / 510;
  if (l >= minL) return [r, g, b];
  const k = (minL - l) / (1 - l);
  return [r, g, b].map((c) => Math.round(c + (255 - c) * k));
}

function darken(c: number[], f: number) {
  return c.map((x) => Math.round(x * f));
}

class PlayerStore {
  snap = $state<Snapshot>({
    queue: [],
    index: null,
    playing: false,
    loading: false,
    volume: 0.8,
    repeat: "off",
    shuffle: false,
    error: null,
    dur: 0,
  });
  /** Smoothly extrapolated playback position (seconds), updated every frame while playing. */
  pos = $state(0);
  dur = $state(0);
  current = $derived<Item | null>(this.snap.index != null ? (this.snap.queue[this.snap.index] ?? null) : null);
  art = $derived(img(this.current?.thumb, 720));
  /** Raw palette colors, for the fluid background. */
  colors = $state<string[]>(["#2a1d3a", "#142538", "#3a1f26", "#1c2a22"]);

  private base = 0;
  private baseT = 0;
  private live = false;
  private raf = 0;
  private lastThumb = "";

  async init() {
    this.apply(await api.state());
    await listen<Snapshot>("player", (e) => this.apply(e.payload));
    await listen<{ pos: number; dur: number; playing: boolean }>("pos", (e) => this.onPos(e.payload));
    this.loop();
  }

  private apply(s: Snapshot) {
    const prevId = this.current?.id;
    this.snap = s;
    if (s.dur > 0) this.dur = s.dur;
    if (this.current?.id !== prevId) {
      this.base = 0;
      this.baseT = performance.now();
      this.pos = 0;
      this.dur = s.dur || this.current?.duration || 0;
    }
    this.live = s.playing && !s.loading;
    if (!this.live) this.base = this.pos;
    this.baseT = performance.now();
    this.updatePalette();
  }

  private onPos(p: { pos: number; dur: number; playing: boolean }) {
    const now = performance.now();
    const ext = this.extrapolate(now);
    const diff = p.pos - ext;
    // Snap on big jumps (seek), otherwise nudge so the clock never stutters backwards.
    this.base = Math.abs(diff) > 0.35 || !this.live ? p.pos : ext + diff * 0.25;
    this.baseT = now;
    if (p.dur > 0) this.dur = p.dur;
    this.live = p.playing && !this.snap.loading;
    if (!this.live) this.pos = p.pos;
  }

  private extrapolate(now: number) {
    if (!this.live) return this.base;
    return Math.min(this.base + (now - this.baseT) / 1000, this.dur || Infinity);
  }

  private loop = () => {
    if (this.live) this.pos = this.extrapolate(performance.now());
    this.raf = requestAnimationFrame(this.loop);
  };

  private async updatePalette() {
    const t = this.current?.thumb;
    if (!t || t === this.lastThumb) return;
    this.lastThumb = t;
    try {
      const cols = await api.palette(t);
      if (this.lastThumb !== t || cols.length < 2) return;
      const accent = lift(cols[cols.length - 1]);
      const base = cols.slice(0, -1);
      while (base.length < 4) base.push(base[base.length % Math.max(1, base.length)] ?? accent);
      const root = document.documentElement.style;
      root.setProperty("--accent", hex(accent));
      base.slice(0, 4).forEach((c, i) => root.setProperty(`--c${i + 1}`, hex(darken(c, 0.78))));
      this.colors = base.slice(0, 4).map(hex);
    } catch {
      /* keep previous palette */
    }
  }

  // ---- actions (optimistic where it matters for feel) ----
  toggle() {
    if (!this.current) return;
    this.snap.playing = !this.snap.playing;
    this.live = this.snap.playing && !this.snap.loading;
    this.base = this.pos;
    this.baseT = performance.now();
    api.toggle();
  }
  seek(s: number) {
    s = Math.max(0, Math.min(s, this.dur || s));
    this.base = s;
    this.pos = s;
    this.baseT = performance.now();
    api.seek(s);
  }
  next = () => api.next();
  prev = () => api.prev();
  volume(v: number) {
    this.snap.volume = v;
    api.volume(v);
  }
  cycleRepeat() {
    const r = this.snap.repeat === "off" ? "all" : this.snap.repeat === "all" ? "one" : "off";
    this.snap.repeat = r;
    api.setRepeat(r);
  }
  shuffle() {
    this.snap.shuffle = !this.snap.shuffle;
    api.shuffle();
  }
}

export const player = new PlayerStore();
