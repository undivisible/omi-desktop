<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { saveSettings, startOAuth, setLaunchAtLogin, defaultSettings } from "$lib/tauri";

  function debouncedSave() {
    if (typeof window !== "undefined" && (window as any).__settingsTimer) clearTimeout((window as any).__settingsTimer);
    (window as any).__settingsTimer = setTimeout(() => saveSettings(app.settings), 300);
  }

  function resetSetup() {
    app.settings = defaultSettings();
    app.onboarded = false;
    app.step = 0;
    saveSettings(app.settings);
  }

  let capturingShortcut = $state(false);
  function startCaptureShortcut() {
    capturingShortcut = true;
    showToast("Press the shortcut keys now…");
    const handler = (e: KeyboardEvent) => {
      e.preventDefault(); e.stopPropagation();
      if (["Meta", "Control", "Alt", "Shift"].includes(e.key)) return;
      document.removeEventListener("keydown", handler);
      capturingShortcut = false;
      const mods: string[] = [];
      if (e.metaKey) mods.push("⌘");
      if (e.ctrlKey) mods.push("⌃");
      if (e.altKey) mods.push("⌥");
      if (e.shiftKey) mods.push("⇧");
      const keyName = e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key;
      app.settings.recordShortcut = [...mods, keyName].join("");
      debouncedSave();
      showToast("Shortcut set to " + app.settings.recordShortcut);
    };
    document.addEventListener("keydown", handler);
  }
</script>

<div class="settings-section">

                        <h2>Shortcuts</h2>
                        <p class="sub">Keyboard shortcuts let you control Omi without opening the window.</p>
                        <div class="setting-row"><span>Start/stop recording</span>
                          <button type="button" class="keycap" class:capturing={capturingShortcut} onclick={startCaptureShortcut} disabled={capturingShortcut}>{capturingShortcut ? "Press keys…" : app.settings.recordShortcut || "⌘⇧R"}</button>
                        </div>
                        <div class="setting-row"><span>Open Omi</span><kbd class="keycap">⌘K</kbd></div>
                        <div class="setting-row"><span>Toggle notch</span><kbd class="keycap">⌘⇧N</kbd></div>
                        <div class="setting-row"><span>Ask AI</span><kbd class="keycap">⌘⇧I</kbd></div>
                        <p class="sub">Click the recording shortcut to capture keypress. Your choice takes effect immediately.</p>
</div>
