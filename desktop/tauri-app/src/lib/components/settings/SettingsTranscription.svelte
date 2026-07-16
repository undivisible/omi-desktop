<script lang="ts">
  import { Input, Select, Switch } from "kumo-svelte";
  import { app } from "$lib/app.svelte";
  import { saveSettings } from "$lib/tauri";

  const PROVIDERS = [
    { value: "deepgram", label: "Deepgram (cloud, default)" },
    { value: "whisper-openai", label: "Whisper via OpenAI (cloud)" },
    { value: "whisper-coreml", label: "Whisper via CoreML/ANE (local, opt-in)" },
  ];

  function debouncedSave() {
    if (typeof window !== "undefined" && (window as any).__settingsTimer) clearTimeout((window as any).__settingsTimer);
    (window as any).__settingsTimer = setTimeout(() => saveSettings(app.settings), 300);
  }

  const LANG_NAMES = [
    "English","Spanish","French","German","Portuguese","Japanese","Italian","Dutch","Chinese (Simplified)","Korean",
    "Hindi","Arabic","Russian","Turkish","Polish","Swedish","Vietnamese","Thai","Danish","Finnish",
    "Norwegian","Greek","Hebrew","Indonesian","Ukrainian","Malay","Bengali","Cantonese",
  ];
</script>

<div class="settings-section">

                        <div class="setting-row"><span>Language mode</span>
                          <Select size="sm" value={app.settings.transcriptionAutoDetect === false ? "single" : "auto"} options={[{ value: "auto", label: "Multi-language auto" }, { value: "single", label: "Single language" }]} onValueChange={(value) => { app.settings.transcriptionAutoDetect = value === "auto"; debouncedSave(); }} aria-label="Language mode" />
                        </div>
                        <div class="setting-row"><span>Primary language</span>
                          <Select size="sm" value={app.settings.transcriptionLanguage} options={LANG_NAMES.map((value) => ({ value, label: value }))} onValueChange={(transcriptionLanguage) => { app.settings.transcriptionLanguage = String(transcriptionLanguage); debouncedSave(); }} aria-label="Primary language" />
                        </div>
                        <div class="setting-row"><span>Transcription provider</span>
                          <Select size="sm" value={app.settings.transcriptionProvider || "deepgram"} options={PROVIDERS} onValueChange={(value) => { app.settings.transcriptionProvider = String(value) as "deepgram" | "whisper-openai" | "whisper-coreml"; debouncedSave(); }} aria-label="Transcription provider" />
                        </div>
                        {#if app.settings.transcriptionProvider === "whisper-coreml"}
                          <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
                            <span>Local model path</span>
                            <Input size="sm" style="width:100%" placeholder="~/.omi/models/ggml-large-v3-turbo.bin" value={app.settings.localSttModelPath || ""} onValueChange={(value) => { app.settings.localSttModelPath = String(value); debouncedSave(); }} aria-label="Local STT model path" />
                            <span class="sub">The model file is never downloaded automatically. Download a Whisper `.bin`/`.gguf` checkpoint (e.g. `ggml-large-v3-turbo.bin`) and place it at this path.</span>
                          </div>
                          <div class="setting-row"><span>Use GPU / ANE</span>
                            <Switch size="sm" checked={app.settings.localSttUseGpu ?? true} onCheckedChange={(localSttUseGpu) => { app.settings.localSttUseGpu = localSttUseGpu; debouncedSave(); }} aria-label="Use GPU for local STT" />
                          </div>
                        {/if}
                        <div class="setting-row"><span>Local VAD gate</span>
                          <Switch size="sm" checked={app.settings.vadGate ?? true} onCheckedChange={(vadGate) => { app.settings.vadGate = vadGate; debouncedSave(); }} aria-label="Local VAD gate" />
                        </div>
                        <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
                          <span>Custom vocabulary</span>
                          <textarea class="setting-input" style="width:100%;min-height:72px" placeholder="names, brands, terms…" value={app.settings.customVocabulary || ""} oninput={(e) => { app.settings.customVocabulary = (e.target as HTMLTextAreaElement).value; debouncedSave(); }}></textarea>
                        </div>
</div>
