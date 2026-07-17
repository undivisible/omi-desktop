<script lang="ts">
  import { onMount } from "svelte";
  import { Button, Input, Select, Switch } from "kumo-svelte";
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import ProviderModelPicker from "$lib/components/ProviderModelPicker.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { disconnectOAuth, pollOAuth, saveSettings, startOAuth, submitOAuthCode } from "$lib/tauri";
  import { connectedProviders } from "$lib/provider-models";
  import { selectedChatModel } from "$lib/chat-provider";
  import { refreshProviderModels } from "$lib/provider-model-refresh";

  function debouncedSave() {
    if (typeof window !== "undefined" && (window as any).__settingsTimer) clearTimeout((window as any).__settingsTimer);
    (window as any).__settingsTimer = setTimeout(() => saveSettings(app.settings), 300);
  }

  const providers = $derived(connectedProviders(app.settings, app.providerKeys));
  const activeModel = $derived(selectedChatModel(app.settings.provider, app.settings.chatModel, app.providerKeys[app.settings.provider], app.providerModels));
  let modelsLoading = $state(false);
  let modelLoadError = $state("");
  let modelsOpen = $state(false);
  let modelQuery = $state("");
  let disconnecting = $state("");
  let recentlyDisconnected = $state("");
  let oauthCode = $state("");
  let mounted = true;

  async function loadModels(id: string) {
    const credential = app.providerKeys[id];
    if (id === "langgraph") return;
    if (!connectedProviders(app.settings, app.providerKeys).includes(id)) return;
    modelsLoading = true;
    modelLoadError = "";
    try {
      await refreshProviderModels(id, credential);
    } catch (error) {
      app.providerModels = { ...app.providerModels, [id]: [] };
      modelLoadError = error instanceof Error ? error.message : "Could not load provider models";
      showToast(modelLoadError);
    } finally {
      modelsLoading = false;
    }
  }

  function selectProvider(value: string) {
    app.settings.provider = value;
    modelLoadError = "";
    if (value) void loadModels(value);
    debouncedSave();
  }

  function selectDefaultModel(provider: string, model: string) {
    app.settings.provider = provider;
    app.settings.chatModel = model;
    app.providerKeys = { ...app.providerKeys, [provider]: { ...app.providerKeys[provider], key: app.providerKeys[provider]?.key || "", model } };
    app.settings.providerKeys = app.providerKeys;
    modelsOpen = false;
    modelQuery = "";
    debouncedSave();
  }

  function setLangGraphEndpoint(endpoint: string) {
    app.settings.langgraph = { ...(app.settings.langgraph || {}), endpoint };
    debouncedSave();
  }

  function setLangGraphApiKey(apiKey: string) {
    app.settings.langgraph = { ...(app.settings.langgraph || {}), apiKey };
    debouncedSave();
  }

  function setLangGraphEnabled(enabled: boolean) {
    app.settings.langgraph = { ...(app.settings.langgraph || {}), enabled };
    if (enabled) {
      app.settings.provider = "langgraph";
    } else if (app.settings.provider === "langgraph") {
      app.settings.provider = "";
    }
    debouncedSave();
  }

  onMount(() => {
    if (app.settings.provider) void loadModels(app.settings.provider);
    return () => {
      mounted = false;
    };
  });

  async function startProviderOAuth(id: string, label: string) {
    try {
      await startOAuth(id);
      showToast(`Login ${label}: opening browser…`);
      for (let attempt = 0; mounted && attempt < 180; attempt += 1) {
        await new Promise((resolve) => setTimeout(resolve, 1000));
        const status = await pollOAuth(id);
        app.settings.oauth = { ...app.settings.oauth, [id]: status };
        if (status === "connected") {
          app.settings.provider = id;
          await loadModels(id);
          await saveSettings(app.settings);
          showToast(`${label} connected`);
          return;
        }
        if (status === "failed") {
          showToast(`${label} login failed`);
          return;
        }
      }
    } catch (e) {
      showToast(e instanceof Error ? e.message : "OAuth failed");
    }
  }

  async function submitProviderCode(id: string, label: string) {
    try {
      const status = await submitOAuthCode(id, oauthCode);
      app.settings.oauth = { ...app.settings.oauth, [id]: status };
      if (status === "connected") {
        oauthCode = "";
        app.settings.provider = id;
        await loadModels(id);
        await saveSettings(app.settings);
        showToast(`${label} connected`);
      }
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Code exchange failed");
    }
  }

  async function disconnectProvider(id: string, label: string) {
    disconnecting = id;
    try {
      await disconnectOAuth(id);
      app.settings.oauth = { ...app.settings.oauth, [id]: "idle" };
      app.providerModels = { ...app.providerModels, [id]: [] };
      if (app.settings.provider === id) {
        app.settings.provider = "";
        app.settings.chatModel = "";
      }
      await saveSettings(app.settings);
      recentlyDisconnected = id;
      showToast(`${label} disconnected`);
    } catch (error) {
      showToast(error instanceof Error ? error.message : `Could not disconnect ${label}`);
    } finally {
      disconnecting = "";
    }
  }

  async function saveProvider(id: string) {
    const credential = app.providerKeys[id];
    const oauthConnected = id === "grok" && app.settings.oauth?.grok === "connected";
    if ((!credential?.key?.trim() && !oauthConnected) || id === "anthropic") return;
    if (id === "deepgram") {
      app.settings.providerKeys = app.providerKeys;
      await saveSettings(app.settings);
      showToast("Deepgram key saved");
      return;
    }
    await loadModels(id);
    app.settings.providerKeys = app.providerKeys;
    app.settings.provider = id;
    await saveSettings(app.settings);
    showToast(`${id} connected`);
  }
</script>

<div class="settings-section">

                        <div class="setting-row">
                          <span>Active provider</span>
                          <Select size="sm" contentClass="rounded-md" value={app.settings.provider} options={[{ value: "", label: "None" }, ...providers.map((value) => ({ value, label: value }))]} onValueChange={(provider) => selectProvider(String(provider))} aria-label="Active provider" />
                        </div>
                        <div class="setting-row"><span>Default model</span>
                          <div class="relative min-w-[220px]">
                            <button type="button" class="inline-flex max-w-full items-center gap-1.5 border-0 bg-transparent p-0 text-[12px] text-[var(--text-muted)] cursor-pointer hover:text-[var(--text)]" onclick={() => (modelsOpen = !modelsOpen)} aria-expanded={modelsOpen} aria-label="Default model">
                              <span class="min-w-0 max-w-[180px] overflow-hidden text-ellipsis whitespace-nowrap">{modelsLoading && !activeModel ? "Loading models…" : activeModel || modelLoadError || "Connect a provider"}</span>
                              {#if app.settings.provider}<span class="capitalize text-[var(--text-soft)]">{app.settings.provider}</span>{/if}
                            </button>
                            {#if modelsOpen}
                              <div class="absolute right-0 top-[calc(100%+8px)] z-20 w-[min(420px,80vw)] overflow-hidden rounded-[10px] bg-[var(--bg-active)] shadow-[var(--shadow)]">
                                <ProviderModelPicker providers={providers} credentials={app.providerKeys} discovered={app.providerModels} provider={app.settings.provider} model={activeModel} loading={modelsLoading} placeholder={modelLoadError || "Connect a provider"} bind:open={modelsOpen} bind:query={modelQuery} onValueChange={selectDefaultModel} />
                                <div class="relative h-[48px] overflow-hidden rounded-[10px] bg-[var(--bg-elevated)]">
                                  <input class="absolute inset-0 w-full border-0 bg-transparent px-3.5 text-sm text-[var(--text)] outline-none placeholder:text-[var(--text-muted)]" type="search" bind:value={modelQuery} placeholder="Search for models..." aria-label="Search for models" />
                                </div>
                              </div>
                            {/if}
                          </div>
                        </div>
                        <h3 class="h3">OAuth login</h3>
                        {#each [{id:"openai",label:"ChatGPT",icon:"smart_toy"},{id:"grok",label:"Grok / xAI",icon:"rocket_launch"}] as prov (prov.id)}
                          <div class="setting-row">
                            <div style="display:flex;align-items:center;gap:8px"><MaterialIcon name={prov.icon} size={16} /><span>{prov.label}</span></div>
                            {#if app.settings.oauth?.[prov.id] === "connected"}
                              <Button type="button" size="sm" variant="outline" class="oauth-status" disabled={disconnecting === prov.id} onclick={() => void disconnectProvider(prov.id, prov.label)}><span class="oauth-connected">{disconnecting === prov.id ? "Disconnecting…" : "Connected"}</span><span class="oauth-disconnect">Disconnect?</span></Button>
                            {:else if app.settings.oauth?.[prov.id] === "pending"}
                              <div class="oauth-code"><Input size="sm" placeholder="Paste sign-in code" bind:value={oauthCode} /><Button type="button" size="sm" variant="secondary" onclick={() => void submitProviderCode(prov.id, prov.label)}>Finish sign-in</Button></div>
                            {:else if recentlyDisconnected === prov.id}
                              <Button type="button" size="sm" variant="outline" class="oauth-status oauth-disconnected" onmouseleave={() => (recentlyDisconnected = "")}>Disconnected</Button>
                            {:else}
                              <Button type="button" size="sm" variant="secondary" onclick={() => void startProviderOAuth(prov.id, prov.label)}>Login</Button>
                            {/if}
                          </div>
                        {/each}
                        <h3 class="h3">API keys</h3>
                        {#each [{id:"openai",label:"OpenAI",ph:"sk-…"},{id:"gemini",label:"Gemini",ph:"AIza…"},{id:"grok",label:"xAI / Grok",ph:"xai-…"},{id:"deepseek",label:"DeepSeek",ph:"sk-…"},{id:"mimo",label:"Xiaomi MiMo",ph:"…"},{id:"mistral",label:"Mistral",ph:"…"},{id:"groq",label:"Groq",ph:"gsk_…"},{id:"openrouter",label:"OpenRouter",ph:"sk-or-v1-…"},{id:"together",label:"Together",ph:"…"},{id:"fireworks",label:"Fireworks",ph:"…"},{id:"perplexity",label:"Perplexity",ph:"pplx-…"},{id:"deepgram",label:"Deepgram (STT)",ph:"…"}] as prov (prov.id)}
                          <div class="setting-row">
                            <span>{prov.label}</span>
                            <div style="display:flex;gap:6px;align-items:center">
                              <Input type="password" size="sm" style="width:180px" placeholder={prov.ph} value={app.providerKeys[prov.id]?.key || ""} onValueChange={(key) => { app.providerKeys = { ...app.providerKeys, [prov.id]: { ...(app.providerKeys[prov.id] || {}), key } }; }} />
                              <Button type="button" size="sm" variant="secondary" onclick={() => void saveProvider(prov.id)}>Save</Button>
                            </div>
                          </div>
                        {/each}
                        <h3 class="h3">Custom OpenAI-compatible provider</h3>
                        <div class="setting-row"><span>Endpoint</span><Input size="sm" style="width:240px" placeholder="https://api.example.com/v1" value={app.providerKeys.custom?.endpoint || ""} onValueChange={(endpoint) => { app.providerKeys = { ...app.providerKeys, custom: { ...(app.providerKeys.custom || { key: "" }), endpoint } }; }} /></div>
                        <div class="setting-row"><span>API key</span><Input type="password" size="sm" style="width:240px" value={app.providerKeys.custom?.key || ""} onValueChange={(key) => { app.providerKeys = { ...app.providerKeys, custom: { ...(app.providerKeys.custom || {}), key } }; }} /></div>
                        <div class="setting-row"><span>Model</span><Input size="sm" style="width:240px" placeholder="Optional fallback model" value={app.providerKeys.custom?.model || ""} onValueChange={(model) => { app.providerKeys = { ...app.providerKeys, custom: { ...(app.providerKeys.custom || { key: "" }), model } }; }} /><Button type="button" size="sm" variant="secondary" onclick={() => void saveProvider("custom")}>Save</Button></div>
                        <div class="setting-row"><span>Embedding model</span><Input size="sm" style="width:240px" placeholder="Used only for file search" value={app.providerKeys.custom?.embeddingModel || ""} onValueChange={(embeddingModel) => { app.providerKeys = { ...app.providerKeys, custom: { ...(app.providerKeys.custom || { key: "" }), embeddingModel } }; }} /></div>
                        <h3 class="h3">LangGraph</h3>
                        <div class="setting-row"><span>Endpoint</span><Input size="sm" style="width:240px" placeholder="http://localhost:8000" value={app.settings.langgraph?.endpoint || ""} onValueChange={setLangGraphEndpoint} /></div>
                        <div class="setting-row"><span>API key</span><Input type="password" size="sm" style="width:240px" placeholder="Optional bearer token" value={app.settings.langgraph?.apiKey || ""} onValueChange={setLangGraphApiKey} /></div>
                        <div class="setting-row"><span>Use LangGraph for chat</span><Switch size="sm" checked={app.settings.langgraph?.enabled ?? false} onCheckedChange={setLangGraphEnabled} aria-label="Use LangGraph for chat" /></div>
</div>

<style>
  :global(.oauth-status .oauth-disconnect) { display: none; }
  :global(.oauth-status) { color:var(--success); background:var(--success-tint); border-color:color-mix(in srgb, var(--success) 35%, var(--border-subtle)); transition:color var(--dur-fast) var(--ease-soft), background-color var(--dur-fast) var(--ease-soft), border-color var(--dur-fast) var(--ease-soft); }
  :global(.oauth-status:hover .oauth-connected) { display: none; }
  :global(.oauth-status:hover) { color:var(--warn); background:var(--warn-tint); border-color:color-mix(in srgb, var(--warn) 35%, var(--border-subtle)); }
  :global(.oauth-status:hover .oauth-disconnect) { display: inline; }
  :global(.oauth-disconnected) { color:var(--danger); background:var(--danger-tint); }
  .oauth-code { display:flex; align-items:center; gap:6px; }
</style>
