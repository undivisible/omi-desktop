<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { saveSettings, startOAuth, setLaunchAtLogin, defaultSettings } from "$lib/tauri";

  const LANG_NAMES = [
    "English","Spanish","French","German","Portuguese","Japanese","Italian","Dutch","Chinese (Simplified)","Korean",
    "Hindi","Arabic","Russian","Turkish","Polish","Swedish","Vietnamese","Thai","Danish","Finnish",
    "Norwegian","Greek","Hebrew","Indonesian","Ukrainian","Malay","Bengali","Cantonese",
  ];
  let customLangDraft = $state("");

  function toggleLang(lang: string) {
    const cur = app.settings.languages || [];
    app.settings.languages = cur.includes(lang) ? cur.filter((l: string) => l !== lang) : [...cur, lang];
    debouncedSave();
  }

  function addCustomLang() {
    const v = customLangDraft.trim();
    if (v && !LANG_NAMES.includes(v) && !(app.settings.languages || []).includes(v)) {
      app.settings.languages = [...(app.settings.languages || []), v];
      debouncedSave();
    }
    customLangDraft = "";
  }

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
</script>

<div class="settings-section">

                        <h2>Profile</h2>
                        <div class="setting-row">
                          <span>Name</span>
                          <input type="text" class="setting-input" value={app.settings.name} oninput={(e) => { app.settings.name = (e.target as HTMLInputElement).value; debouncedSave(); }} placeholder="Your name" />
                        </div>
                        <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
                          <span>Languages</span>
                          <div class="lang-chips">
                            {#each LANG_NAMES as lang}
                              <button type="button" class="lang-chip" class:on={(app.settings.languages || []).includes(lang)} onclick={() => toggleLang(lang)}>{lang}</button>
                            {/each}
                            {#each (app.settings.languages || []).filter((l) => !LANG_NAMES.includes(l)) as custom}
                              <button type="button" class="lang-chip on" onclick={() => toggleLang(custom)}>{custom} ×</button>
                            {/each}
                          </div>
                          <div style="display:flex;gap:8px;width:100%">
                            <input type="text" class="setting-input" style="flex:1" placeholder="Add custom language" bind:value={customLangDraft} onkeydown={(e) => e.key === 'Enter' && addCustomLang()} />
                            <button type="button" class="ghost sm" onclick={addCustomLang}>Add</button>
                          </div>
                        </div>
                        <div class="setting-row">
                          <span>Files scanned</span>
                          <span class="sub">{app.settings.scan?.file_count?.toLocaleString() ?? "—"}</span>
                        </div>
                        <div class="setting-row">
                          <span>Projects mapped</span>
                          <span class="sub">{app.settings.scan?.project_names?.length ?? 0}</span>
                        </div>
</div>
