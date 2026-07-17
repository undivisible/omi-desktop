<script lang="ts">
  import { Button, Switch } from "kumo-svelte";
  import { app, showToast } from "$lib/app.svelte";
  import { saveSettings, enableNotchMode, disableNotchMode, startCursorJiggleDetection, stopCursorJiggleDetection } from "$lib/tauri";

  async function toggleNotchPreview() {
    try {
      if (app.settings.notchMode) {
        await disableNotchMode();
        app.settings.notchMode = false;
      } else {
        await enableNotchMode();
        app.settings.notchMode = true;
      }
      await saveSettings(app.settings);
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Notch preview failed");
    }
  }

  function debouncedSave() {
    if (typeof window !== "undefined" && (window as any).__settingsTimer) clearTimeout((window as any).__settingsTimer);
    (window as any).__settingsTimer = setTimeout(() => saveSettings(app.settings), 300);
  }

</script>

<div class="settings-section">

                        <div class="setting-row">
                          <span>Notch overlay</span>
                          <Switch size="sm" checked={app.settings.notchEnabled} onCheckedChange={(notchEnabled) => { app.settings.notchEnabled = notchEnabled; debouncedSave(); }} aria-label="Notch overlay" />
                        </div>
                        <div class="setting-row">
                          <span>Cursor jiggle summon</span>
                          <Switch size="sm" checked={app.settings.cursorJiggleEnabled} onCheckedChange={async (cursorJiggleEnabled) => { app.settings.cursorJiggleEnabled = cursorJiggleEnabled; try { await saveSettings(app.settings); if (cursorJiggleEnabled) { await startCursorJiggleDetection(); } else { await stopCursorJiggleDetection(); } } catch (error) { showToast(error instanceof Error ? error.message : "Cursor jiggle update failed"); } }} aria-label="Cursor jiggle summon" />
                        </div>
                        <div class="setting-row">
                          <span>Capture</span>
                          <Switch size="sm" checked={app.settings.captureEnabled} onCheckedChange={(captureEnabled) => { app.settings.captureEnabled = captureEnabled; debouncedSave(); }} aria-label="Capture" />
                        </div>
                        <div class="setting-row">
                          <span>Listening</span>
                          <Switch size="sm" checked={app.settings.listeningEnabled} onCheckedChange={(listeningEnabled) => { app.settings.listeningEnabled = listeningEnabled; debouncedSave(); }} aria-label="Listening" />
                        </div>
                        <div class="setting-row">
                          <span></span>
                          <Button type="button" size="sm" variant="secondary" onclick={() => void toggleNotchPreview()}>{app.settings.notchMode ? "Hide notch" : "Preview notch"}</Button>
                        </div>
                        <p class="sub">Use Cmd+Shift+N to toggle notch from anywhere.</p>
</div>
