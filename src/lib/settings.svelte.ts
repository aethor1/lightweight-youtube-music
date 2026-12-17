import { api, type Settings } from "./api";

class SettingsStore {
  s = $state<Settings>({
    globalHotkeys: false,
    inAppShortcuts: false,
    launchAtStartup: false,
    startMinimized: false,
    closeToTray: true,
    autoplayRadio: true,
    prewarmNext: true,
    accentFromArt: true,
    reduceMotion: false,
    showGreeting: true,
    nowEndpoint: true,
    spotifyLibrary: false,
    minimalist: false,
  });

  async load() {
    try {
      this.s = await api.getSettings();
    } catch {
      /* defaults */
    }
  }

  async set<K extends keyof Settings>(k: K, v: Settings[K]) {
    this.s = { ...this.s, [k]: v };
    await api.setSettings(this.s);
  }
}

export const settings = new SettingsStore();
