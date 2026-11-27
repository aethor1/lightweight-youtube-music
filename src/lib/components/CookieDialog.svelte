<script lang="ts">
  import { fade } from "svelte/transition";
  import { api } from "$lib/api";
  import { pop } from "$lib/spring";
  import { ui } from "$lib/ui.svelte";

  let { open = $bindable(false) }: { open?: boolean } = $props();
  let value = $state("");
  let err = $state("");

  async function save() {
    err = "";
    const ok = await api.setCookie(value);
    if (ok) {
      open = false;
      value = "";
      ui.notify("Signed in with cookie");
    } else err = "That cookie has no SAPISID — copy the full Cookie header from a signed-in music.youtube.com request.";
  }
</script>

{#if open}
  <div class="scrim" transition:fade={{ duration: 180 }}>
    <div class="dlg" in:pop={{ from: 0.94, preset: "snappy" }}>
      <h3>Sign in with a cookie</h3>
      <p>
        If Google blocks the sign-in window, open music.youtube.com in your browser, open DevTools → Network, click any
        <code>browse</code> request and copy the whole <code>Cookie</code> request header here.
      </p>
      <textarea bind:value placeholder="SAPISID=...; __Secure-3PAPISID=...; ..." spellcheck="false"></textarea>
      {#if err}<div class="err">{err}</div>{/if}
      <div class="row">
        <button class="ghost" onclick={() => (open = false)}>Cancel</button>
        <button class="primary press" disabled={!value.trim()} onclick={save}>Save</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.5);
    backdrop-filter: blur(6px);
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
</style>
