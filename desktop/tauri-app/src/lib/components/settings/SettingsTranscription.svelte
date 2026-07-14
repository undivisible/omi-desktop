<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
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

  const LANG_NAMES = [
    "English","Spanish","French","German","Portuguese","Japanese","Italian","Dutch","Chinese (Simplified)","Korean",
    "Hindi","Arabic","Russian","Turkish","Polish","Swedish","Vietnamese","Thai","Danish","Finnish",
    "Norwegian","Greek","Hebrew","Indonesian","Ukrainian","Malay","Bengali","Cantonese",
  ];
</script>

<div class="settings-section">

                        <h2>Transcription</h2>
                        <div class="setting-row"><span>Language mode</span>
                          <select class="setting-select" onchange={(e) => { app.settings.transcriptionAutoDetect = (e.target as HTMLSelectElement).value === "auto"; debouncedSave(); }}>
                            <option value="auto" selected={app.settings.transcriptionAutoDetect !== false}>Multi-language auto</option>
                            <option value="single" selected={app.settings.transcriptionAutoDetect === false}>Single language</option>
                          </select>
                        </div>
                        <div class="setting-row"><span>Primary language</span>
                          <select class="setting-select" onchange={(e) => { app.settings.transcriptionLanguage = (e.target as HTMLSelectElement).value; debouncedSave(); }}>
                            {#each LANG_NAMES as lang}
                              <option value={lang} selected={app.settings.transcriptionLanguage === lang}>{lang}</option>
                            {/each}
                          </select>
                        </div>
                        <div class="setting-row"><span>Local VAD gate</span>
                          <button type="button" class="ghost sm" onclick={() => { app.settings.vadGate = !(app.settings.vadGate ?? true); debouncedSave(); }}>{(app.settings.vadGate ?? true) ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
                          <span>Custom vocabulary</span>
                          <textarea class="setting-input" style="width:100%;min-height:72px" placeholder="names, brands, terms…" value={app.settings.customVocabulary || ""} oninput={(e) => { app.settings.customVocabulary = (e.target as HTMLTextAreaElement).value; debouncedSave(); }}></textarea>
                        </div>
</div>
