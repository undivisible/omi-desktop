<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { Input, Select, Switch } from "kumo-svelte";
  import { app } from "$lib/app.svelte";
  import {
    saveSettings,
    listLocalSttModels,
    downloadLocalSttModel,
    deleteLocalSttModel,
    prepareLocalDiarization,
    type LocalSttModel,
    getUserSubscription,
    currentAuthToken,
    restoreAuthSession,
  } from "$lib/tauri";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";

  const PROVIDERS = [
    { value: "deepgram", label: "Deepgram (cloud, default)" },
    { value: "whisper-openai", label: "Whisper via OpenAI (cloud)" },
    { value: "whisper-coreml", label: "Whisper via CoreML/ANE (local, opt-in)" },
  ];
  let managedMimo = $state(false);

  function debouncedSave() {
    if (typeof window !== "undefined" && (window as any).__settingsTimer) clearTimeout((window as any).__settingsTimer);
    (window as any).__settingsTimer = setTimeout(() => saveSettings(app.settings), 300);
  }

  const LANG_NAMES = [
    "English","Spanish","French","German","Portuguese","Japanese","Italian","Dutch","Chinese (Simplified)","Korean",
    "Hindi","Arabic","Russian","Turkish","Polish","Swedish","Vietnamese","Thai","Danish","Finnish",
    "Norwegian","Greek","Hebrew","Indonesian","Ukrainian","Malay","Bengali","Cantonese",
  ];

  let models = $state<LocalSttModel[]>([]);
  let loading = $state(false);
  let downloading = $state<string | null>(null);
  let diarizeDownloading = $state<string | null>(null);
  let progress = $state<{ name: string; downloaded: number; total: number } | null>(null);
  let error = $state<string | null>(null);
  let unlistenProgress: (() => void) | null = null;

  function formatBytes(bytes: number) {
    if (bytes === 0) return "0 B";
    const k = 1024;
    const sizes = ["B", "KB", "MB", "GB"];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return `${(bytes / k ** i).toFixed(1)} ${sizes[i]}`;
  }

  async function refreshModels() {
    loading = true;
    error = null;
    try {
      models = await listLocalSttModels();
    } catch (e) {
      error = e instanceof Error ? e.message : "Could not list local models";
    } finally {
      loading = false;
    }
  }

  async function download(name: string) {
    downloading = name;
    progress = null;
    error = null;
    try {
      await downloadLocalSttModel(name);
      app.settings.localSttModel = name;
      debouncedSave();
      await refreshModels();
    } catch (e) {
      error = e instanceof Error ? e.message : "Download failed";
    } finally {
      downloading = null;
      progress = null;
    }
  }

  async function remove(name: string) {
    error = null;
    try {
      await deleteLocalSttModel(name);
      if (app.settings.localSttModel === name) {
        app.settings.localSttModel = "base.en";
        debouncedSave();
      }
      await refreshModels();
    } catch (e) {
      error = e instanceof Error ? e.message : "Delete failed";
    }
  }

  async function prepareDiarizeModel(name: string) {
    if (diarizeDownloading) return;
    diarizeDownloading = name;
    error = null;
    try {
      await prepareLocalDiarization(name);
      await refreshModels();
    } catch (e) {
      error = e instanceof Error ? e.message : "Could not prepare diarization model";
    } finally {
      diarizeDownloading = null;
    }
  }

  onMount(() => {
    void (async () => {
      if (!app.settings.authToken) return;
      try {
        const session = await restoreAuthSession();
        const token = await currentAuthToken();
        if (session.phase === "authenticated" && token) managedMimo = Boolean((await getUserSubscription(token)).managed_mimo);
      } catch {}
    })();
    void refreshModels();
    void listen<{ name: string; downloaded: number; total: number }>("local-stt-download-progress", (event) => {
      progress = event.payload;
    }).then((unlisten) => { unlistenProgress = unlisten; });
    return () => {
      if (unlistenProgress) unlistenProgress();
    };
  });
</script>

<div class="settings-section">
  <div class="setting-row"><span>Language mode</span>
    <Select size="sm" value={app.settings.transcriptionAutoDetect === false ? "single" : "auto"} options={[{ value: "auto", label: "Multi-language auto" }, { value: "single", label: "Single language" }]} onValueChange={(value) => { app.settings.transcriptionAutoDetect = value === "auto"; debouncedSave(); }} aria-label="Language mode" />
  </div>
  <div class="setting-row"><span>Primary language</span>
    <Select size="sm" value={app.settings.transcriptionLanguage} options={LANG_NAMES.map((value) => ({ value, label: value }))} onValueChange={(transcriptionLanguage) => { app.settings.transcriptionLanguage = String(transcriptionLanguage); debouncedSave(); }} aria-label="Primary language" />
  </div>
  <div class="setting-row"><span>Transcription provider</span>
    <Select size="sm" value={app.settings.transcriptionProvider || "deepgram"} options={[...PROVIDERS, ...(managedMimo ? [{ value: "mimo", label: "MiMo ASR (Pro)" }] : [])]} onValueChange={(value) => { app.settings.transcriptionProvider = String(value) as "deepgram" | "mimo" | "whisper-openai" | "whisper-coreml"; debouncedSave(); }} aria-label="Transcription provider" />
  </div>

  {#if app.settings.transcriptionProvider === "whisper-coreml"}
    <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
      <span>Local Whisper model</span>
      <div class="model-list">
        {#if loading}
          <div class="model-row muted">Loading models…</div>
        {:else}
          {#each models as model (model.name)}
            <div class="model-row" class:selected={app.settings.localSttModel === model.name}>
              <div class="model-info">
                <span class="model-name">{model.name}</span>
                <span class="model-size">{formatBytes(model.size)}</span>
              </div>
              <div class="model-actions">
                {#if model.downloaded}
                  <button type="button" class="ghost xs" class:on={app.settings.localSttModel === model.name} onclick={() => { app.settings.localSttModel = model.name; debouncedSave(); }} aria-label="Select {model.name}">
                    {app.settings.localSttModel === model.name ? "Selected" : "Select"}
                  </button>
                  {#if model.name !== "base.en"}
                    <button type="button" class="ghost xs danger" onclick={() => void remove(model.name)} aria-label="Delete {model.name}">
                      <MaterialIcon name="delete" size={14} />
                    </button>
                  {/if}
                {:else}
                  <button type="button" class="ghost xs" disabled={downloading === model.name} onclick={() => void download(model.name)} aria-label="Download {model.name}">
                    {#if downloading === model.name && progress?.name === model.name}
                      {progress.total > 0 ? `${Math.round((progress.downloaded / progress.total) * 100)}%` : "…"}
                    {:else}
                      Download
                    {/if}
                  </button>
                {/if}
              </div>
            </div>
          {/each}
        {/if}
      </div>
      {#if error}
        <span class="sub" style="color:var(--danger)">{error}</span>
      {/if}
      <span class="sub">Models are downloaded from the ggerganov/whisper.cpp Hugging Face repository and cached locally.</span>
    </div>

    <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
      <span>Custom model path</span>
      <Input size="sm" style="width:100%" placeholder="~/.omi/models/ggml-large-v3-turbo.bin" value={app.settings.localSttModelPath || ""} onValueChange={(value) => { app.settings.localSttModelPath = String(value); debouncedSave(); }} aria-label="Local STT model path" />
      <span class="sub">If set and the file exists, this path overrides the selected model. Useful for custom checkpoints or the local CoreML encoder bundle.</span>
    </div>
    <div class="setting-row"><span>Use GPU / ANE</span>
      <Switch size="sm" checked={app.settings.localSttUseGpu ?? true} onCheckedChange={(localSttUseGpu) => { app.settings.localSttUseGpu = localSttUseGpu; debouncedSave(); }} aria-label="Use GPU for local STT" />
    </div>

    <div class="setting-row"><span>Speaker diarization</span>
      <Switch size="sm" checked={app.settings.localSttDiarize ?? false} onCheckedChange={(localSttDiarize) => { app.settings.localSttDiarize = localSttDiarize; debouncedSave(); }} aria-label="Speaker diarization" />
    </div>
    {#if app.settings.localSttDiarize}
      <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
        <span>Diarization model</span>
        <Select size="sm" value={app.settings.localSttDiarizeModel || "small.en-tdrz"} options={models.filter((m) => m.name.includes("tdrz")).map((m) => ({ value: m.name, label: `${m.name} (${formatBytes(m.size)})${m.downloaded ? " ✓" : ""}` }))} onValueChange={(value) => { app.settings.localSttDiarizeModel = String(value); debouncedSave(); }} aria-label="Diarization model" />
        <div style="display:flex;align-items:center;gap:8px">
          {#if models.find((m) => m.name === (app.settings.localSttDiarizeModel || "small.en-tdrz"))?.downloaded}
            <span class="sub">Model ready</span>
          {:else}
            <button type="button" class="ghost xs" disabled={diarizeDownloading === (app.settings.localSttDiarizeModel || "small.en-tdrz")} onclick={() => void prepareDiarizeModel(app.settings.localSttDiarizeModel || "small.en-tdrz")}>
              {diarizeDownloading === (app.settings.localSttDiarizeModel || "small.en-tdrz") ? "Downloading…" : "Download model"}
            </button>
          {/if}
        </div>
        <span class="sub">Requires a tinydiarize-compatible Whisper model. When enabled, local transcription will label speaker turns using the selected model.</span>
      </div>
    {/if}
  {/if}

  <div class="setting-row"><span>Local VAD gate</span>
    <Switch size="sm" checked={app.settings.vadGate ?? true} onCheckedChange={(vadGate) => { app.settings.vadGate = vadGate; debouncedSave(); }} aria-label="Local VAD gate" />
  </div>
  <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
    <span>Custom vocabulary</span>
    <textarea class="setting-input" style="width:100%;min-height:72px" placeholder="names, brands, terms…" value={app.settings.customVocabulary || ""} oninput={(e) => { app.settings.customVocabulary = (e.target as HTMLTextAreaElement).value; debouncedSave(); }}></textarea>
  </div>
  <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
    <span>Dictionary (deterministic replacements)</span>
    <textarea class="setting-input" style="width:100%;min-height:72px" placeholder="raw -> replacement\nomi -> OMI" value={app.settings.dictationDictionary || ""} oninput={(e) => { app.settings.dictationDictionary = (e.target as HTMLTextAreaElement).value; debouncedSave(); }}></textarea>
    <span class="sub">One <code>raw -> replacement</code> per line. Applied after cleanup.</span>
  </div>
  <div class="setting-row"><span>Capture context for dictation</span>
    <Switch size="sm" checked={app.settings.dictationContext ?? true} onCheckedChange={(dictationContext) => { app.settings.dictationContext = dictationContext; debouncedSave(); }} aria-label="Capture context for dictation" />
  </div>
  <div class="setting-row"><span>LLM cleanup for dictation</span>
    <Switch size="sm" checked={app.settings.dictationCleanup ?? false} onCheckedChange={(dictationCleanup) => { app.settings.dictationCleanup = dictationCleanup; debouncedSave(); }} aria-label="LLM cleanup for dictation" />
  </div>
</div>

<style>
  .model-list {
    width: 100%;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius);
    background: var(--bg-elevated);
    overflow: hidden;
  }
  .model-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border-subtle);
  }
  .model-row:last-child { border-bottom: none; }
  .model-row.selected { background: var(--accent-dim); }
  .model-row.muted { color: var(--text-muted); font-size: 12px; }
  .model-info {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .model-name {
    font-size: 13px;
    color: var(--text);
    font-family: var(--mono);
  }
  .model-size {
    font-size: 11px;
    color: var(--text-muted);
  }
  .model-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }
</style>
