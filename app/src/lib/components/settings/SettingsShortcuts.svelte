<script lang="ts">
  import { Select, Switch } from "kumo-svelte";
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

  let capturingFor = $state<"record" | "agent" | null>(null);
  function startCaptureShortcut(kind: "record" | "agent") {
    capturingFor = kind;
    showToast("Press the shortcut keys now…");
    const handler = (e: KeyboardEvent) => {
      e.preventDefault(); e.stopPropagation();
      if (["Meta", "Control", "Alt", "Shift"].includes(e.key)) return;
      document.removeEventListener("keydown", handler);
      capturingFor = null;
      const mods: string[] = [];
      if (e.metaKey) mods.push("⌘");
      if (e.ctrlKey) mods.push("⌃");
      if (e.altKey) mods.push("⌥");
      if (e.shiftKey) mods.push("⇧");
      const keyName = e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key;
      const shortcut = [...mods, keyName].join("");
      if (kind === "record") {
        app.settings.recordShortcut = shortcut;
      } else {
        app.settings.agentShortcut = shortcut;
      }
      debouncedSave();
      showToast("Shortcut set to " + shortcut);
    };
    document.addEventListener("keydown", handler);
  }
</script>

<div class="settings-section">

                        <p class="sub">Keyboard shortcuts let you control Omi without opening the window.</p>
                        <div class="setting-row"><span>Record with this shortcut</span><button type="button" class="keycap" class:capturing={capturingFor === "record"} onclick={() => startCaptureShortcut("record")} disabled={capturingFor !== null} aria-label="Set recording shortcut">{capturingFor === "record" ? "Press keys…" : app.settings.recordShortcut || "⌘⇧R"}</button></div>
                        <div class="setting-row"><span>Shortcut mode</span>
                          <Select size="sm" value={app.settings.recordShortcutMode || "toggle"} options={[{ value: "toggle", label: "Tap to start/stop" }, { value: "hold", label: "Hold to talk" }]} onValueChange={(value) => { app.settings.recordShortcutMode = String(value) as "toggle" | "hold"; debouncedSave(); }} aria-label="Recording shortcut mode" />
                        </div>
                        <div class="setting-row"><span>Agent with this shortcut</span><button type="button" class="keycap" class:capturing={capturingFor === "agent"} onclick={() => startCaptureShortcut("agent")} disabled={capturingFor !== null} aria-label="Set agent shortcut">{capturingFor === "agent" ? "Press keys…" : app.settings.agentShortcut || "⌘⇧A"}</button></div>
                        <div class="setting-row"><span>Agent shortcut mode</span>
                          <Select size="sm" value={app.settings.agentShortcutMode || "hold"} options={[{ value: "toggle", label: "Tap to start/stop" }, { value: "hold", label: "Hold to talk" }]} onValueChange={(value) => { app.settings.agentShortcutMode = String(value) as "toggle" | "hold"; debouncedSave(); }} aria-label="Agent shortcut mode" />
                        </div>
                        <div class="setting-row"><span>After dictation</span>
                          <Select size="sm" value={app.settings.dictationAction || "type"} options={[{ value: "type", label: "Type at cursor" }, { value: "copy", label: "Copy to clipboard" }, { value: "none", label: "Do nothing" }]} onValueChange={(value) => { app.settings.dictationAction = String(value) as "type" | "copy" | "none"; debouncedSave(); }} aria-label="Dictation action" />
                        </div>
                        <div class="setting-row"><span>Duck audio while dictating</span>
                          <Switch size="sm" checked={app.settings.audioDucking ?? true} onCheckedChange={(audioDucking) => { app.settings.audioDucking = audioDucking; debouncedSave(); }} aria-label="Duck audio while dictating" />
                        </div>
                        <div class="setting-row"><span>Open Omi</span><span class="keycap">⌘K</span></div>
                        <div class="setting-row"><span>Toggle notch</span><span class="keycap">⌘⇧N</span></div>
                        <div class="setting-row"><span>Ask AI</span><span class="keycap">⌘⇧I</span></div>
                        <p class="sub">The recording shortcut starts or stops listening immediately. Hold-to-talk keeps recording while the shortcut is held and types the result on release. The agent shortcut sends the raw transcript to the active chat.</p>
</div>

<style>
  .keycap { align-items: center; appearance: none; background: var(--bg); border: 1px solid var(--border-subtle); border-radius: 4px; box-sizing: border-box; color: var(--text-soft); display: inline-flex; font: inherit; justify-content: center; line-height: 1.25; min-width: 52px; padding: 5px 8px; }
  button.keycap:not(:disabled):hover { background: var(--bg-active); color: var(--text); cursor: pointer; }
  button.keycap.capturing { border-color: var(--border-focus); color: var(--text); }
</style>
