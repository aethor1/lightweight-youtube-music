import { api, type Item } from "./api";
import { settings } from "./settings.svelte";

const seen = new Set<string>();

/** Svelte action: hover a playable item for ~120ms to resolve its stream ahead of time (once per id per session). */
export function prewarm(node: HTMLElement, item: Item | null | undefined) {
  let it = item;
  let t: ReturnType<typeof setTimeout> | undefined;
  const enter = () => {
    if (!settings.s.prewarmNext || !it || (it.kind !== "song" && it.kind !== "video") || seen.has(it.id)) return;
    const id = it.id;
    clearTimeout(t);
    t = setTimeout(() => {
      if (!settings.s.prewarmNext || seen.has(id)) return;
      seen.add(id);
      api.prewarm(id).catch(() => {});
    }, 120);
  };
  const leave = () => clearTimeout(t);
  node.addEventListener("pointerenter", enter);
  node.addEventListener("pointerleave", leave);
  return {
    update(next: Item | null | undefined) {
      it = next;
    },
    destroy() {
      clearTimeout(t);
      node.removeEventListener("pointerenter", enter);
      node.removeEventListener("pointerleave", leave);
    },
  };
}
