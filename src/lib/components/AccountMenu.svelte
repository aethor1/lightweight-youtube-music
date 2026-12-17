<script lang="ts">
  import { KeyRound, LogIn, LogOut, Settings, UserRound } from "@lucide/svelte";
  import { api } from "$lib/api";
  import { nav } from "$lib/nav.svelte";
  import { ui } from "$lib/ui.svelte";
  import Art from "./Art.svelte";

  let { onPasteCookie }: { onPasteCookie: () => void } = $props();
  let expanded = $state(false);
  let root: HTMLDivElement;
  let trigger: HTMLButtonElement;
  let menu = $state<HTMLDivElement>();

  $effect(() => {
    if (expanded) menu?.querySelector("button")?.focus();
  });

  function escape(e: KeyboardEvent) {
    if (expanded && e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      expanded = false;
      trigger.focus();
    }
  }

  async function auth() {
    expanded = false;
    try {
      if (ui.loggedIn) await api.logout();
      else await api.login();
    } catch (e) {
      ui.notify(String(e));
    }
  }
</script>

<svelte:window onpointerdown={(e) => { if (!root.contains(e.target as Node)) expanded = false; }} />

<!-- Close when focus moves to something else. A null relatedTarget is a mouse press: WebKit doesn't focus
     clicked buttons, so pressing a menu item would close the menu before its click; outside presses are
     handled by the window pointerdown above. -->
<div class="account" bind:this={root} onfocusout={(e) => { if (e.relatedTarget && !root.contains(e.relatedTarget as Node)) expanded = false; }}>
  <button class="avatar" bind:this={trigger} aria-label="Account" aria-expanded={expanded} aria-controls="account-menu" onkeydown={escape} onclick={() => (expanded = !expanded)}>
    {#if ui.loggedIn && ui.account?.photo}
      <Art src={ui.account.photo} size={64} round />
    {:else}<UserRound size={17} />{/if}
  </button>
  {#if expanded}
    <div class="menu" id="account-menu" bind:this={menu}>
      {#if ui.loggedIn}
        <div class="who">
          <div class="name ellipsis">{ui.account?.name ?? "Signed in"}</div>
          {#if ui.account?.handle}<div class="handle ellipsis">{ui.account.handle}</div>{/if}
        </div>
      {/if}
      <button onkeydown={escape} onclick={() => { expanded = false; nav.go({ name: "settings" }); }}><Settings size={16} />Settings</button>
      <button onkeydown={escape} onclick={auth}>
        {#if ui.loggedIn}<LogOut size={16} />Sign out{:else}<LogIn size={16} />Sign in with Google{/if}
      </button>
      <button onkeydown={escape} onclick={() => { expanded = false; onPasteCookie(); }}><KeyRound size={16} />Use a cookie instead</button>
    </div>
  {/if}
</div>

<style>
  .account { position: relative; }
  .avatar { display: grid; place-items: center; width: 30px; height: 30px; border-radius: 50%; background: var(--surface-active); color: var(--text-2); }
  .menu { position: absolute; top: 40px; left: 0; width: 236px; padding: 6px; border: 1px solid var(--line); border-radius: 12px; background: var(--bg-raised); box-shadow: 0 12px 32px #0006; }
  .who { padding: 10px; margin-bottom: 4px; border-bottom: 1px solid var(--line); }
  .name { font-size: 13px; font-weight: 600; }
  .handle { margin-top: 3px; font-size: 12px; color: var(--text-3); }
  .menu button { display: flex; align-items: center; gap: 10px; width: 100%; min-height: 38px; padding: 0 10px; border-radius: 7px; text-align: left; font-size: 13px; }
  button { transition: transform 150ms ease-out; }
  button:hover { background: var(--surface-hover); color: var(--text); }
  button:active { background: var(--surface-active); transform: scale(0.97); }
  button:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
</style>
