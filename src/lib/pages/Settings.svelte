<script lang="ts">
  import { onMount } from "svelte";
  import { api, type Settings } from "$lib/api";
  import { settings } from "$lib/settings.svelte";
  import { ui } from "$lib/ui.svelte";
  import Art from "$lib/components/Art.svelte";

  onMount(() => {
    settings.load();
  });

  const toggles: { key: keyof Settings; label: string; desc: string }[] = [
    { key: "globalHotkeys", label: "System-wide hotkeys", desc: "Ctrl+Alt+Space, Ctrl+Alt+← and → work even when the app is in the background." },
    { key: "inAppShortcuts", label: "Keyboard shortcuts in the app", desc: "Space, Ctrl+K, Ctrl+L and Shift+← / → while the app is focused." },
  ];

  async function flip(k: keyof Settings) {
    try {
      await settings.set(k, !settings.s[k]);
    } catch (e) {
      ui.notify(String(e));
      settings.load();
    }
  }
</script>

<div class="settings">
  <h1>Settings</h1>

  <section>
    <h2>Keyboard</h2>
    <div class="card">
      {#each toggles as t (t.key)}
        <div class="row">
          <div class="txt">
            <div class="label" id="lbl-{t.key}">{t.label}</div>
            <div class="desc">{t.desc}</div>
          </div>
          <button class="switch" role="switch" aria-checked={settings.s[t.key]} aria-labelledby="lbl-{t.key}" onclick={() => flip(t.key)}>
            <span class="knob"></span>
          </button>
        </div>
      {/each}
    </div>
  </section>

  <section>
    <h2>Account</h2>
    <div class="card">
      <div class="row">
        {#if ui.loggedIn}
          <div class="who">
            <div class="avatar"><Art src={ui.account?.photo} size={88} round /></div>
            <div class="txt">
              <div class="label ellipsis">{ui.account?.name ?? "Signed in"}</div>
              {#if ui.account?.handle}<div class="desc ellipsis">{ui.account.handle}</div>{/if}
            </div>
          </div>
          <button class="btn" onclick={() => api.logout().catch((e) => ui.notify(String(e)))}>Sign out</button>
        {:else}
          <div class="txt">
            <div class="label">Not signed in</div>
            <div class="desc">Sign in to see your library and make playlists.</div>
          </div>
          <button class="btn" onclick={() => api.login().catch((e) => ui.notify(String(e)))}>Sign in</button>
        {/if}
      </div>
    </div>
  </section>
</div>

<style>
  .settings {
    max-width: 640px;
  }
  h1 {
    margin: 0 0 28px;
    font-size: 36px;
    font-weight: 800;
    letter-spacing: -0.03em;
  }
  h2 {
    margin: 0 0 10px;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-2);
  }
  section {
    margin-bottom: 30px;
  }
  .card {
    border-radius: 14px;
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    padding: 14px 18px;
    min-height: 64px;
  }
  .row + .row {
    border-top: 1px solid var(--line);
  }
  .txt {
    min-width: 0;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .avatar {
    width: 38px;
    flex-shrink: 0;
  }
  .label {
    font-size: 14.5px;
    font-weight: 560;
  }
  .desc {
    margin-top: 2px;
    font-size: 13px;
    line-height: 1.4;
    color: var(--text-2);
  }
  .switch {
    position: relative;
    flex-shrink: 0;
    width: 44px;
    height: 26px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.16);
    transition: background 0.15s ease-out;
  }
  .switch:hover {
    background: rgba(255, 255, 255, 0.22);
  }
  .switch:active .knob {
    width: 24px;
  }
  .switch[aria-checked="true"] {
    background: var(--accent);
  }
  .switch[aria-checked="true"]:hover {
    filter: brightness(1.08);
  }
  .switch:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 3px;
  }
  .switch:disabled {
    opacity: 0.4;
    pointer-events: none;
  }
  .knob {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 20px;
    height: 20px;
    border-radius: 99px;
    background: #fff;
    transition:
      transform 0.15s ease-out,
      width 0.1s ease-out;
  }
  .switch[aria-checked="true"] .knob {
    transform: translateX(18px);
  }
  .switch[aria-checked="true"]:active .knob {
    transform: translateX(16px);
  }
  .btn {
    flex-shrink: 0;
    height: 36px;
    padding: 0 18px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    font-size: 13.5px;
    font-weight: 600;
    transition: background 0.15s ease-out;
  }
  .btn:hover {
    background: var(--surface-hover);
  }
  .btn:active {
    background: var(--surface-active);
  }
  .btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  .btn:disabled {
    opacity: 0.4;
    pointer-events: none;
  }
</style>
