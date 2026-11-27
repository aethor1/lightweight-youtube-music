<script lang="ts">
  import { fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { api } from "$lib/api";
  import { ui } from "$lib/ui.svelte";

  let { open = $bindable(false) }: { open?: boolean } = $props();
  let value = $state("");
  let err = $state("");
  let saving = $state(false);
  let dialog = $state<HTMLDialogElement>();

  $effect(() => {
    if (open && dialog && !dialog.open) dialog.showModal();
  });

  async function save() {
    err = "";
    saving = true;
    try {
      const ok = await api.setCookie(value);
      if (ok) {
        open = false;
        value = "";
        ui.notify("Signed in with cookie");
      } else err = "That cookie has no SAPISID — copy the full Cookie header from a signed-in music.youtube.com request.";
    } catch (e) {
      err = String(e);
    } finally {
      saving = false;
    }
  }
</script>

{#if open}
  <dialog class="scrim" bind:this={dialog} aria-labelledby="cookie-title" oncancel={() => (open = false)} onclick={(e) => { if (e.target === dialog) open = false; }}>
    <div class="dlg" in:fly={{ y: 8, duration: 180, easing: cubicOut }}>
      <h3 id="cookie-title">Sign in with a cookie</h3>
      <p>
        If Google blocks the sign-in window, open music.youtube.com in your browser, open DevTools → Network, click any
        <code>browse</code> request and copy the whole <code>Cookie</code> request header here.
      </p>
      <textarea bind:value aria-label="Cookie header" placeholder="SAPISID=...; __Secure-3PAPISID=...; ..." spellcheck="false"></textarea>
      {#if err}<div class="err">{err}</div>{/if}
      <div class="row">
        <button class="ghost" onclick={() => (open = false)}>Cancel</button>
        <button class="primary" disabled={!value.trim() || saving} onclick={save}>{saving ? "Saving…" : "Save"}</button>
      </div>
    </div>
  </dialog>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 100;
    width: 100vw;
    height: 100vh;
    max-width: none;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    color: var(--text);
    display: grid;
    place-items: center;
    background: transparent;
  }
  .scrim::backdrop {
    background: rgba(0, 0, 0, 0.5);
  }
  .dlg {
    width: min(520px, 90vw);
    padding: 24px;
    border-radius: 20px;
    background: #17171b;
    border: 1px solid var(--line);
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6);
  }
  h3 {
    margin: 0 0 8px;
    font-size: 19px;
  }
  p {
    margin: 0 0 14px;
    font-size: 13.5px;
    line-height: 1.5;
    color: var(--text-2);
  }
  code {
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--surface-active);
    font-size: 12px;
  }
  textarea {
    width: 100%;
    height: 110px;
    resize: none;
    padding: 12px;
    border-radius: 12px;
    border: 1px solid var(--line);
    background: rgba(0, 0, 0, 0.3);
    color: var(--text);
    font: 12px/1.4 ui-monospace, Consolas, monospace;
    outline: none;
    user-select: text;
  }
  textarea:focus {
    border-color: var(--accent);
  }
  .err {
    margin-top: 8px;
    font-size: 12.5px;
    color: #ff8a8a;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
  button {
    height: 36px;
    padding: 0 18px;
    border-radius: 99px;
    font-weight: 600;
    font-size: 13.5px;
    transition: transform 150ms ease-out;
  }
  .ghost:hover {
    background: var(--surface-hover);
  }
  .primary {
    background: var(--text);
    color: #0b0b0e;
  }
  .primary:disabled {
    opacity: 0.4;
  }
  .primary:hover:not(:disabled) {
    background: color-mix(in srgb, var(--text) 88%, var(--bg));
  }
  button:active:not(:disabled) {
    transform: scale(0.96);
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
</style>
