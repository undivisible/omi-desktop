<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { fly, slide } from "svelte/transition";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { app, showToast } from "$lib/app.svelte";
  import {
    connectAnthropicSetupToken,
    getOAuthError,
    markOAuthConnected,
    pollOAuth,
    saveSettings,
    startOAuth,
    submitOAuthCode,
  } from "$lib/tauri";

  let { next, skip }: { next: () => void; skip: () => void } = $props();

  const oauthProviders = [
    { id: "openai", label: "Login with ChatGPT", icon: "smart_toy" },
    { id: "grok", label: "Login with SpaceXAI / Grok", icon: "rocket_launch" },
  ] as const;

  type KeyForm = {
    id: string;
    label: string;
    keyPh: string;
    needsUrl?: boolean;
    urlPh?: string;
    needsModel?: boolean;
    modelPh?: string;
  };
  const keyForms: KeyForm[] = [
    // Original Omi BYOK + common desktop providers
    { id: "openai", label: "OpenAI", keyPh: "sk-…" },
    { id: "gemini", label: "Google Gemini", keyPh: "AIza…" },
    { id: "deepgram", label: "Deepgram (STT)", keyPh: "…" },
    { id: "openrouter", label: "OpenRouter", keyPh: "sk-or-v1-xxxxx" },
    { id: "grok", label: "xAI / Grok", keyPh: "xai-…" },
    { id: "deepseek", label: "DeepSeek", keyPh: "sk-…" },
    { id: "mistral", label: "Mistral", keyPh: "…" },
    { id: "groq", label: "Groq", keyPh: "gsk_…" },
    { id: "together", label: "Together AI", keyPh: "…" },
    { id: "fireworks", label: "Fireworks", keyPh: "…" },
    { id: "perplexity", label: "Perplexity", keyPh: "pplx-…" },
    { id: "cohere", label: "Cohere", keyPh: "…" },
    { id: "cerebras", label: "Cerebras", keyPh: "…" },
    { id: "sambanova", label: "SambaNova", keyPh: "…" },
    { id: "opencode", label: "OpenCode Go", keyPh: "sk-xxxxx" },
    { id: "azure-openai", label: "Azure OpenAI", keyPh: "Azure key", needsUrl: true, urlPh: "https://YOUR.openai.azure.com", needsModel: true, modelPh: "deployment-name" },
    { id: "ollama", label: "Ollama", keyPh: "API Key (optional)", needsUrl: true, urlPh: "http://127.0.0.1:11434", needsModel: true, modelPh: "llama3.2" },
    { id: "lmstudio", label: "LM Studio", keyPh: "API Key (optional)", needsUrl: true, urlPh: "http://127.0.0.1:1234/v1", needsModel: true, modelPh: "local-model" },
    { id: "custom-openai", label: "Custom OpenAI-compatible", keyPh: "API Key (optional)", needsUrl: true, urlPh: "https://api.openai.com/v1", needsModel: true, modelPh: "gpt-4o-mini" },
  ];

  let showKeyPanel = $state(false);
  let expandedKey = $state("");
  let localKey = $state("");
  let localEndpoint = $state("");
  let localModel = $state("");
  let oauthPoll: number | undefined;
  let activeOauth = $state("");
  let oauthHint = $state("");
  let anthropicToken = $state("");
  let manualOauthCode = $state("");
  let providerKeys = $state<Record<string, { key: string; endpoint?: string; model?: string }>>({});

  onMount(() => {
    if (app.settings.providerKeys && Object.keys(app.settings.providerKeys).length) {
      providerKeys = { ...app.settings.providerKeys };
    }
  });

  onDestroy(() => {
    if (oauthPoll) clearInterval(oauthPoll);
  });

  const anyConnected = $derived(
    Object.values(app.settings.oauth || {}).some((s) => s === "connected") ||
      Object.values(providerKeys).some((v) => Boolean(v?.key?.trim())) ||
      Boolean(app.settings.apiKey?.trim()),
  );

  function badge(st: string) {
    if (st === "connected") return "Connected";
    if (st === "pending") return "Waiting...";
    if (st === "failed") return "Failed";
    return "Connect";
  }
  async function connectOauth(id: string) {
    activeOauth = id;
    oauthHint = "";
    app.settings.oauth = { ...app.settings.oauth, [id]: "pending" };
    // DON'T set provider here — only set on actual connect
    try {
      const url = await startOAuth(id);
      if (id === "anthropic") {
        if (url.startsWith("claude-cli://")) {
          app.settings.oauth = { ...app.settings.oauth, anthropic: "connected" };
          activeOauth = "";
          await saveSettings(app.settings);
          showToast("Claude CLI credentials imported");
          return;
        }
        oauthHint =
          "Use Claude Code CLI setup-token: run `claude` then `claude setup-token`, paste below. Existing ~/.claude login is imported automatically when present.";
        showToast("Claude: paste setup-token");
      } else if (id === "grok") {
        oauthHint =
          "If Grok shows a finish-sign-in code, copy it and paste in the box below (localhost redirect often blocked).";
        showToast("Browser opened — paste Grok code if shown");
      } else if (id === "openai") {
        oauthHint =
          "Zed-style ChatGPT OAuth (originator=zed, port 1455 or 1457). If Session expired: paste full callback URL/?code= below.";
        showToast("Browser opened — complete ChatGPT OAuth");
      } else {
        showToast("Browser opened — finish OAuth, then return");
      }
      if (oauthPoll) clearInterval(oauthPoll);
      oauthPoll = window.setInterval(() => {
        void (async () => {
          try {
            let st = await pollOAuth(id);
            if (st !== "connected") st = await markOAuthConnected(id);
            app.settings.oauth = { ...app.settings.oauth, [id]: st };
            if (st === "connected") {
              if (oauthPoll) clearInterval(oauthPoll);
              oauthPoll = undefined;
              activeOauth = "";
              await saveSettings(app.settings);
              showToast(`${id} connected`);
            } else if (st === "failed") {
              oauthHint = (await getOAuthError(id)) || "OAuth failed";
              if (oauthPoll) clearInterval(oauthPoll);
              oauthPoll = undefined;
              activeOauth = "";
            }
          } catch {
            /* keep polling */
          }
        })();
      }, 1200);
    } catch (err) {
      app.settings.oauth = { ...app.settings.oauth, [id]: "failed" };
      activeOauth = "";
      oauthHint = err instanceof Error ? err.message : "OAuth start failed";
      showToast(oauthHint);
    }
  }

  async function submitAnthropicToken() {
    try {
      const st = await connectAnthropicSetupToken(anthropicToken);
      app.settings.oauth = { ...app.settings.oauth, anthropic: st };
      if (st === "connected") {
        app.settings.provider = "anthropic";
        app.settings.apiKey = anthropicToken.trim();
        await saveSettings(app.settings);
        showToast("Claude setup-token connected");
        oauthHint = "";
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Token failed");
    }
  }

  async function submitManualCode(provider: string) {
    try {
      const st = await submitOAuthCode(provider, manualOauthCode);
      app.settings.oauth = { ...app.settings.oauth, [provider]: st };
      if (st === "connected") {
        app.settings.provider = provider;
        await saveSettings(app.settings);
        showToast(`${provider} connected via code`);
        manualOauthCode = "";
        oauthHint = "";
        activeOauth = "";
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Code exchange failed");
    }
  }

  function saveKeyCard(id: string) {
    if (!localKey.trim() && id !== "ollama") return showToast("Enter a key");
    providerKeys = { ...providerKeys, [id]: { key: localKey, endpoint: localEndpoint, model: localModel } };
    app.settings.apiKey = localKey; app.settings.endpoint = localEndpoint; app.settings.provider = id;
    app.settings.providerKeys = { ...(app.settings.providerKeys ?? {}), ...providerKeys };
    void saveSettings(app.settings); showToast(`${id} key saved`);
  }
</script>
<div class="flex flex-1 items-center justify-center gap-7 p-7 pb-[88px] min-h-0">
  <div class="mx-auto flex w-[min(560px,90vw)] flex-none flex-col items-center gap-3.5">
    <div class="text-center text-[var(--text)] text-[clamp(30px,3.2vw,40px)]">Connect your AI of choice:</div>
    <div class="flex flex-col gap-3">
      {#each oauthProviders as p (p.id)}
        {@const st = app.settings.oauth[p.id] ?? "idle"}
        <button type="button"
          class="flex justify-between items-center gap-3 p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-element)] text-[var(--text)] cursor-pointer {st==='connected'?'!border-[var(--accent)]':''} {st==='pending'?'!border-[var(--warn)]':''}"
          onclick={() => { showKeyPanel = false; void connectOauth(p.id); }} disabled={activeOauth === p.id}>
          <span class="inline-flex items-center gap-2.5"><MaterialIcon name={p.icon} size={18} />{p.label}</span>
          <span class="inline-flex items-center gap-1 text-xs" data-s={st}>
            {#if st === "connected"}<MaterialIcon name="check" size={12} />{:else if st === "pending"}<MaterialIcon name="link" size={12} />{/if}{badge(st)}
          </span>
        </button>
      {/each}
      <button type="button" class="flex justify-between items-center gap-3 p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-hover)] text-[var(--text)] cursor-pointer" onclick={() => showKeyPanel = !showKeyPanel}>
        <span class="inline-flex items-center gap-2.5"><MaterialIcon name="key" size={18} />Use an API Key</span>
        <MaterialIcon name={showKeyPanel ? "expand_more" : "chevron_right"} size={16} />
      </button>
    </div>
    {#if activeOauth === "openai" || activeOauth === "grok" || (app.settings.oauth.openai === "pending" || app.settings.oauth.grok === "pending")}
      <div class="flex flex-col gap-2 p-3 rounded-xl bg-[var(--bg-element)] border border-[var(--border-subtle)]" transition:slide={{ duration: 160 }}>
        <div class="text-xs text-[var(--text-muted)]">{activeOauth === "grok" || app.settings.oauth.grok === "pending" ? "Grok showed a code? Paste it." : "ChatGPT OAuth stuck? Paste redirect URL."}</div>
        <div class="flex gap-2 items-center">
          <input class="flex-1 border border-[var(--border-subtle)] rounded-md bg-[var(--bg)] text-[var(--text)] p-3 text-base outline-none" bind:value={manualOauthCode} placeholder="Paste code or URL" />
          <button class="border border-[var(--border-subtle)] cursor-pointer text-[var(--text)] bg-[var(--bg-element)] inline-flex items-center gap-2 rounded-lg px-3 py-2 text-sm" onclick={() => void submitManualCode(activeOauth === "grok" || app.settings.oauth.grok === "pending" ? "grok" : "openai")}>Submit</button>
        </div>
      </div>
    {/if}
    {#if oauthHint}<p class="m-0 text-[var(--warn)] text-sm">{oauthHint}</p>{/if}
  </div>
  {#if showKeyPanel}
    <aside class="w-[min(600px,46vw)] max-h-[min(800px,calc(100vh-160px))] p-5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-elevated)] flex flex-col gap-3.5 overflow-hidden" transition:fly={{ x: 24, duration: 180 }}>
      <div class="flex justify-between items-center">
        <h2 class="text-base font-semibold m-0">Use an API Key</h2>
        <div class="flex items-center gap-2">
          <button class="inline-flex items-center gap-1 border border-[var(--border-subtle)] bg-[var(--bg-active)] text-[var(--text)] rounded-full px-2.5 py-1.5 text-xs font-semibold cursor-pointer" onclick={() => { const n = keyForms.find((f) => !providerKeys[f.id]); if (n) { expandedKey = n.id; localKey = ""; localEndpoint = n.urlPh??""; localModel = n.modelPh??""; } else { expandedKey = keyForms[0]?.id??""; } }}><MaterialIcon name="add" size={16} />Add</button>
          <button class="border-0 bg-transparent text-[var(--text-soft)] cursor-pointer inline-flex items-center" onclick={() => showKeyPanel = false}><MaterialIcon name="close" size={16} /></button>
        </div>
      </div>
      {#if Object.keys(providerKeys).length}
        <div class="flex flex-wrap gap-1.5 pb-2.5">{#each Object.entries(providerKeys) as [id, val] (id)}<button class="inline-flex items-center gap-1 border border-[var(--border-subtle)] bg-[var(--bg-element)] text-[var(--text-soft)] rounded-full px-2.5 py-1 text-xs cursor-pointer {app.settings.provider===id?'!border-[var(--border-focus)] !bg-[var(--accent-dim)] !text-[var(--accent)]':''}" onclick={() => { app.settings.provider = id; app.settings.apiKey = val.key; app.settings.endpoint = val.endpoint??""; void saveSettings(app.settings); expandedKey = id; localKey = val.key; localEndpoint = val.endpoint??""; localModel = val.model??""; showToast(`${id} active`); }}><MaterialIcon name="check" size={12} />{id}</button>{/each}</div>
      {/if}
      <div class="flex-1 min-h-0 overflow-auto flex flex-col gap-2.5">
        {#each keyForms as form (form.id)}
          <div class="p-3 rounded-xl bg-white/[.03] border border-[var(--border-subtle)] {expandedKey===form.id?'!border-[var(--border)]':''} {providerKeys[form.id]?'!border-[rgba(74,222,128,.25)]':''}">
            <button class="flex justify-between items-center w-full border-0 bg-transparent text-[var(--text)] text-sm cursor-pointer py-1" onclick={() => { expandedKey = form.id; const s = providerKeys[form.id]; localKey = s?.key??""; localEndpoint = s?.endpoint??form.urlPh??""; localModel = s?.model??form.modelPh??""; }}>
              <span>{form.label}</span><span class="inline-flex items-center gap-2">{#if providerKeys[form.id]}<MaterialIcon name="check" size={14} />{/if}<MaterialIcon name={expandedKey===form.id?"expand_more":"chevron_right"} size={14} /></span>
            </button>
            {#if expandedKey === form.id}
              {#if form.needsUrl}<input class="w-full border border-[var(--border-subtle)] rounded-md bg-[var(--bg)] text-[var(--text)] p-3 text-base outline-none mb-2" bind:value={localEndpoint} placeholder={form.urlPh} />{/if}
              {#if form.needsModel}<input class="w-full border border-[var(--border-subtle)] rounded-md bg-[var(--bg)] text-[var(--text)] p-3 text-base outline-none mb-2" bind:value={localModel} placeholder={form.modelPh} />{/if}
              <input class="w-full border border-[var(--border-subtle)] rounded-md bg-[var(--bg)] text-[var(--text)] p-3 text-base outline-none mb-2" bind:value={localKey} placeholder={form.keyPh} type="password" />
              <button class="self-start border-0 rounded-md px-3.5 py-3 bg-[var(--accent)] text-white text-sm font-semibold cursor-pointer mt-2" onclick={() => saveKeyCard(form.id)}>Save {form.label}</button>
            {/if}
          </div>
        {/each}
      </div>
      <div class="pointer-events-none absolute left-0 right-0 bottom-0 h-[88px] bg-[linear-gradient(transparent,var(--bg-elevated))]"></div>
    </aside>
  {/if}
</div>
<div class="absolute right-9 bottom-8 z-5 flex gap-2.5 items-center">
  {#if anyConnected}
    <button class="inline-flex items-center gap-2 rounded-full px-[18px] py-3 text-sm font-semibold cursor-pointer border border-[var(--border-focus)] bg-[var(--accent)] text-white hover:-translate-y-0.5 transition-transform" onclick={next}>Continue <MaterialIcon name="arrow_forward" size={16} /></button>
  {:else}
    <button class="inline-flex items-center gap-2 rounded-full px-[18px] py-3 text-sm font-semibold cursor-pointer border border-[var(--border-subtle)] bg-[var(--bg-element)] text-[var(--text-soft)] hover:-translate-y-0.5 transition-transform" onclick={skip}>Skip for now <MaterialIcon name="arrow_forward" size={16} /></button>
  {/if}
</div>
<div class="absolute inline-flex items-center gap-2.5 text-[var(--text-muted)] text-[clamp(16px,1.4vw,22px)] left-12 bottom-9 max-w-[min(720px,70vw)]">Keys stay on this Mac. Using your own AI helps keep Omi free.</div>
