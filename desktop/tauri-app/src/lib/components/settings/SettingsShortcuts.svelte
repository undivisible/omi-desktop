<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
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

                        <p class="sub">Keyboard shortcuts let you control Omi without opening the window.</p>
                        <div class="recording-shortcut">
                          <div>
                            <strong>Record with this shortcut</strong>
                          </div>
                          <button type="button" class="keycap record-keycap" class:capturing={capturingShortcut} onclick={startCaptureShortcut} disabled={capturingShortcut} aria-label="Set recording shortcut">{capturingShortcut ? "Press keys…" : app.settings.recordShortcut || "⌘⇧R"}</button>
                        </div>
                        <div class="setting-row"><span>Open Omi</span><kbd class="keycap">⌘K</kbd></div>
                        <div class="setting-row"><span>Toggle notch</span><kbd class="keycap">⌘⇧N</kbd></div>
                        <div class="setting-row"><span>Ask AI</span><kbd class="keycap">⌘⇧I</kbd></div>
                        <p class="sub">The recording shortcut starts or stops listening immediately.</p>
</div>

<style>
  .recording-shortcut { align-items: center; background: var(--bg-element); border: 1px solid var(--border-subtle); border-radius: 4px; display: flex; gap: 12px; justify-content: space-between; margin: 16px 0; padding: 10px 12px; }
  .record-keycap { border: 1px solid var(--border-subtle); border-radius: 4px; color: var(--text-soft); background: var(--bg); font-size: 14px; min-width: 96px; padding: 7px 12px; }
  .record-keycap:not(:disabled):hover { background: var(--bg-active); color: var(--text); }
  .record-keycap.capturing { border-color: var(--border-focus); color: var(--text); }
</style>
