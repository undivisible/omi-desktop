<script lang="ts">
  import { Button, Select } from "kumo-svelte";
  import { app, showToast } from "$lib/app.svelte";
  import { saveSettings, moveMeetingOverlayToPreset, showMeetingOverlay, hideMeetingOverlay } from "$lib/tauri";

  let overlayPreviewOpen = $state(false);

  const STYLES = [
    { value: "full", label: "Full" },
    { value: "minimal", label: "Minimal" },
    { value: "invisible", label: "Invisible until hover" },
  ];

  const POSITIONS = [
    { value: "top-right", label: "Top right" },
    { value: "top-left", label: "Top left" },
    { value: "bottom-right", label: "Bottom right" },
    { value: "bottom-left", label: "Bottom left" },
  ];

  function debouncedSave() {
    if (typeof window !== "undefined" && (window as any).__settingsTimer) clearTimeout((window as any).__settingsTimer);
    (window as any).__settingsTimer = setTimeout(() => saveSettings(app.settings), 300);
  }

  async function applyPreset(value: string) {
    app.settings.overlayPosition = value as "top-right" | "top-left" | "bottom-right" | "bottom-left";
    debouncedSave();
    try {
      await moveMeetingOverlayToPreset(app.settings.overlayPosition);
    } catch {
      // Overlay may not be open; ignore.
    }
  }

  async function toggleOverlayPreview() {
    try {
      if (overlayPreviewOpen) {
        await hideMeetingOverlay();
        overlayPreviewOpen = false;
      } else {
        await showMeetingOverlay();
        overlayPreviewOpen = true;
      }
    } catch (error) {
      showToast(error instanceof Error ? error.message : String(error));
    }
  }
</script>

<div class="settings-section">
  <div class="setting-row"><span>Overlay style</span>
    <Select size="sm" value={app.settings.overlayStyle || "full"} options={STYLES} onValueChange={(value) => { app.settings.overlayStyle = String(value) as "full" | "minimal" | "invisible"; debouncedSave(); }} aria-label="Overlay style" />
  </div>
  {#if (app.settings.overlayStyle || "full") !== "invisible"}
    <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
      <span>Background opacity</span>
      <input
        type="range"
        min="0.1"
        max="1"
        step="0.01"
        value={app.settings.overlayOpacity ?? 0.92}
        class="opacity-slider"
        aria-label="Overlay opacity"
        oninput={(e) => { app.settings.overlayOpacity = parseFloat((e.target as HTMLInputElement).value); debouncedSave(); }}
      />
      <span class="sub">Lower values make the overlay more transparent. In invisible mode the overlay is fully transparent and expands on hover.</span>
    </div>
  {/if}
  <div class="setting-row"><span>Position preset</span>
    <Select size="sm" value={app.settings.overlayPosition || "top-right"} options={POSITIONS} onValueChange={(value) => { void applyPreset(String(value)); }} aria-label="Overlay position preset" />
  </div>
  <div class="setting-row">
    <span></span>
    <Button type="button" size="sm" variant="secondary" onclick={() => void toggleOverlayPreview()}>{overlayPreviewOpen ? "Hide overlay" : "Preview overlay"}</Button>
  </div>
  <div class="setting-row"><span>Keyboard move</span><span class="sub">⌘←→↑↓ nudge · ⌘⇧R cycle presets</span></div>
</div>

<style>
  .opacity-slider {
    width: 100%;
    accent-color: var(--text);
    background: var(--bg-element);
    border-radius: var(--radius);
    height: 4px;
  }
</style>
