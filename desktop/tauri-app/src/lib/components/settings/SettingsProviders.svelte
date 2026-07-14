<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { saveSettings, startOAuth, setLaunchAtLogin, defaultSettings } from "$lib/tauri";
  import { configuredModels, connectedProviders } from "$lib/provider-models";
  import { chatEndpoint, selectedChatModel } from "$lib/chat-provider";
  import { listProviderModels } from "$lib/tauri";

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

  const providers = $derived(connectedProviders(app.settings, app.providerKeys));
  const models = $derived.by(() => {
    const provider = app.settings.provider;
    return provider ? [...new Set([...(app.providerModels[provider] || []), ...configuredModels(provider, app.providerKeys[provider])])] : [];
  });
  const activeModel = $derived(selectedChatModel(app.settings.provider, app.settings.chatModel, app.providerKeys[app.settings.provider], app.providerModels));

  async function saveProvider(id: string) {
    const credential = app.providerKeys[id];
    if (!credential?.key?.trim() || id === "anthropic") return;
    if (id === "deepgram") {
      app.settings.providerKeys = app.providerKeys;
      await saveSettings(app.settings);
      showToast("Deepgram key saved");
      return;
    }
    try {
      const models = await listProviderModels(id, credential.key, chatEndpoint(id, credential.endpoint));
      if (!models.length && !credential.model?.trim()) throw new Error("This provider returned no models");
      app.providerModels = { ...app.providerModels, [id]: models };
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not connect provider");
      return;
    }
    app.settings.providerKeys = app.providerKeys;
    app.settings.provider = id;
    await saveSettings(app.settings);
    showToast(`${id} connected`);
  }
</script>

<div class="settings-section">

                        <h2>AI providers</h2>
                        <div class="setting-row">
                          <span>Active provider</span>
                          <select class="setting-select" onchange={(e) => { app.settings.provider = (e.target as HTMLSelectElement).value; debouncedSave(); }}>
                            <option value="">None</option>
                            {#each providers as p (p)}
                              <option value={p} selected={app.settings.provider === p}>{p}</option>
                            {/each}
                          </select>
                        </div>
                        <div class="setting-row"><span>Default model</span>
                          <select class="setting-select" disabled={!models.length} onchange={(e) => { app.settings.chatModel = (e.target as HTMLSelectElement).value; debouncedSave(); }}>
                            {#if !models.length}<option value="">Connect a provider</option>{/if}
                            {#each models as model (model)}<option value={model} selected={activeModel === model}>{model}</option>{/each}
                          </select>
                        </div>
                        <h3 class="h3">OAuth login</h3>
                        {#each [{id:"openai",label:"ChatGPT",icon:"smart_toy"},{id:"grok",label:"Grok / xAI",icon:"rocket_launch"}] as prov (prov.id)}
                          <div class="setting-row">
                            <div style="display:flex;align-items:center;gap:8px"><MaterialIcon name={prov.icon} size={16} /><span>{prov.label}</span></div>
                            {#if app.settings.oauth?.[prov.id] === "connected"}
                              <span class="perm-badge granted">Connected</span>
                            {:else}
                              <button type="button" class="ghost sm" onclick={async () => { try { await startOAuth(prov.id); showToast(`Login ${prov.label}: opening browser…`); } catch(e) { showToast(e instanceof Error ? e.message : "OAuth failed"); } }}>Login</button>
                            {/if}
                          </div>
                        {/each}
                        <h3 class="h3">API keys</h3>
                        {#each [{id:"openai",label:"OpenAI",ph:"sk-…"},{id:"gemini",label:"Gemini",ph:"AIza…"},{id:"grok",label:"xAI / Grok",ph:"xai-…"},{id:"deepseek",label:"DeepSeek",ph:"sk-…"},{id:"mistral",label:"Mistral",ph:"…"},{id:"groq",label:"Groq",ph:"gsk_…"},{id:"openrouter",label:"OpenRouter",ph:"sk-or-v1-…"},{id:"together",label:"Together",ph:"…"},{id:"fireworks",label:"Fireworks",ph:"…"},{id:"perplexity",label:"Perplexity",ph:"pplx-…"},{id:"deepgram",label:"Deepgram (STT)",ph:"…"}] as prov (prov.id)}
                          <div class="setting-row">
                            <span>{prov.label}</span>
                            <div style="display:flex;gap:6px;align-items:center">
                              <input type="password" class="setting-input" style="width:180px" placeholder={prov.ph} value={app.providerKeys[prov.id]?.key || ""} oninput={(e) => { const v = (e.target as HTMLInputElement).value; app.providerKeys = { ...app.providerKeys, [prov.id]: { ...(app.providerKeys[prov.id] || {}), key: v } }; }} />
                              <button type="button" class="ghost sm" onclick={() => void saveProvider(prov.id)}>Save</button>
                            </div>
                          </div>
                        {/each}
                        <h3 class="h3">Custom OpenAI-compatible provider</h3>
                        <div class="setting-row"><span>Endpoint</span><input class="setting-input" style="width:240px" placeholder="https://api.example.com/v1" value={app.providerKeys.custom?.endpoint || ""} oninput={(e) => { app.providerKeys = { ...app.providerKeys, custom: { ...(app.providerKeys.custom || { key: "" }), endpoint: (e.target as HTMLInputElement).value } }; }} /></div>
                        <div class="setting-row"><span>API key</span><input type="password" class="setting-input" style="width:240px" value={app.providerKeys.custom?.key || ""} oninput={(e) => { app.providerKeys = { ...app.providerKeys, custom: { ...(app.providerKeys.custom || {}), key: (e.target as HTMLInputElement).value } }; }} /></div>
                        <div class="setting-row"><span>Model</span><input class="setting-input" style="width:240px" placeholder="Optional fallback model" value={app.providerKeys.custom?.model || ""} oninput={(e) => { app.providerKeys = { ...app.providerKeys, custom: { ...(app.providerKeys.custom || { key: "" }), model: (e.target as HTMLInputElement).value } }; }} /><button type="button" class="ghost sm" onclick={() => void saveProvider("custom")}>Save</button></div>
                        <button type="button" class="ghost" onclick={() => void resetSetup()}>Reset onboarding</button>
</div>
