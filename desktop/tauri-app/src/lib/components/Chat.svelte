<script lang="ts">
  import { app, setThreadMessages, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { chatCompletion, createChatThread, deleteChatDraft, getAudioLevel, getMemoryGraph, listProviderModels, loadChatDraft, saveChatDraft, startCapture, stopCapture, sttStart, sttStop } from "$lib/tauri";
  import { configuredModels, connectedProviders } from "$lib/provider-models";
  import { chatEndpoint, chatProviderConfig, selectedChatModel } from "$lib/chat-provider";
  import { formatRecordingDuration } from "$lib/recording-duration";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";

  let draft = $state("");
  let recording = $state(false);
  let audioLevel = $state(0);
  let levelTimer: number | undefined;
  let recordingTimer: number | undefined;
  let recordingStartedAt = 0;
  let recordingSeconds = $state(0);
  let scroller: HTMLDivElement | undefined = $state();
  let ta: HTMLTextAreaElement | undefined = $state();
  let draftTimer: number | undefined;
  let loadedDraftThreadId = $state("");
  let draftReady = $state(false);
  let liveTranscript = $state("");
  let modelsLoading = $state(false);
  const streamingThreads = new Set<string>();

  onMount(() => {
    let unlistenTranscript: (() => void) | undefined;
    let unlistenError: (() => void) | undefined;
    let unlistenChatStream: (() => void) | undefined;
    void listen<{ transcript: string; is_final: boolean }>("stt-transcript", (event) => {
      if (event.payload.is_final) {
        draft = [draft, event.payload.transcript].filter(Boolean).join(" ");
        liveTranscript = "";
      } else {
        liveTranscript = event.payload.transcript;
      }
    }).then((stop) => { unlistenTranscript = stop; });
    void listen<string>("stt-error", (event) => showToast(event.payload)).then((stop) => { unlistenError = stop; });
    void listen<{ thread_id: string; content: string; done: boolean; interrupted?: boolean }>("chat-stream", (event) => {
      const threadId = event.payload.thread_id;
      if (!threadId) return;
      streamingThreads.add(threadId);
      const messages = app.threads.find((thread) => thread.id === threadId)?.messages || [];
      const assistant = { sender: "assistant", text: event.payload.content, timestamp: "" };
      setThreadMessages(threadId, messages.at(-1)?.sender === "assistant" ? [...messages.slice(0, -1), assistant] : [...messages, assistant]);
      if (event.payload.done && event.payload.interrupted) showToast("Chat response stalled; kept the partial reply.");
    }).then((stop) => { unlistenChatStream = stop; });
    return () => { unlistenTranscript?.(); unlistenError?.(); unlistenChatStream?.(); };
  });

  function getProviderConfig() {
    return chatProviderConfig(app.settings, app.providerKeys, app.providerModels);
  }

  const activeProvider = $derived(app.settings.provider);
  const availableModels = $derived.by(() => {
    const provider = activeProvider;
    if (!provider) return [];
    return [...new Set([...(app.providerModels[provider] || []), ...configuredModels(provider, app.providerKeys[provider])])];
  });
  const activeModel = $derived(selectedChatModel(activeProvider, app.settings.chatModel, app.providerKeys[activeProvider], app.providerModels));

  async function refreshModels(provider: string) {
    const credential = app.providerKeys[provider];
    if (!connectedProviders(app.settings, app.providerKeys).includes(provider)) return;
    modelsLoading = true;
    try {
      app.providerModels = { ...app.providerModels, [provider]: await listProviderModels(provider, credential?.key, chatEndpoint(provider, credential?.endpoint)) };
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not load provider models");
    } finally {
      modelsLoading = false;
    }
  }

  async function send() {
    const content = draft.trim();
    if (!content || app.busy) return;
    const threadId = app.activeThreadId;
    app.busy = true;
    draft = "";
    try { await deleteChatDraft(threadId); } catch {}
    resize();
    const userMessage = { sender: "user", text: content, timestamp: "" };
    const threadMessages = [...(app.threads.find((thread) => thread.id === threadId)?.messages || []), userMessage];
    setThreadMessages(threadId, threadMessages);
    try {
      const { provider, key, endpoint, model } = getProviderConfig();
      if (!connectedProviders(app.settings, app.providerKeys).includes(provider)) {
        throw new Error("Connect an AI provider in Settings → Providers.");
      }
      if (!key && provider !== "grok") {
        throw new Error("This provider needs an API key for chat.");
      }
      if (!model) throw new Error("Choose a model after connecting this provider.");
      const sysMsgs = app.settings.systemPrompt ? [{ role: "system", content: app.settings.systemPrompt }] : [];
      const result = await chatCompletion({
        threadId,
        messages: [...sysMsgs, ...threadMessages.map((m) => ({ role: m.sender === "user" ? "user" : "assistant", content: m.text }))],
        model,
        apiKey: key,
        endpoint,
        stream: true,
      });
      if (!streamingThreads.delete(threadId)) {
        const currentMessages = app.threads.find((thread) => thread.id === threadId)?.messages || threadMessages;
        setThreadMessages(threadId, [...currentMessages, { sender: "assistant", text: result.content, timestamp: "" }]);
      }
      const thread = app.threads.find((thread) => thread.id === threadId);
      if (thread?.title === "New chat") {
        const title = content.slice(0, 48);
        try {
          await createChatThread(threadId, title);
          app.threads = app.threads.map((current) => current.id === threadId ? { ...current, title } : current);
        } catch {}
      }
      const [nodes, edges] = await getMemoryGraph(app.settings.authToken);
      app.nodes = nodes;
      app.edges = edges;
      queueMicrotask(() => scroller?.scrollTo({ top: scroller.scrollHeight, behavior: "smooth" }));
    } catch (err) {
      setThreadMessages(threadId, threadMessages.slice(0, -1));
      draft = content;
      showToast(err instanceof Error ? err.message : "Chat failed");
    } finally {
      app.busy = false;
      queueMicrotask(() => ta?.focus());
    }
  }

  async function toggleRecord() {
    if (!recording) {
      let captureStarted = false;
      try {
        const deepgramKey = app.providerKeys.deepgram?.key || app.settings.providerKeys?.deepgram?.key || "";
        if (!deepgramKey) throw new Error("Add a Deepgram key in Settings → Providers.");
        await startCapture();
        captureStarted = true;
        await sttStart(deepgramKey, app.settings.vadGate);
        recording = true;
        recordingStartedAt = Date.now();
        recordingSeconds = 0;
        recordingTimer = window.setInterval(() => {
          recordingSeconds = (Date.now() - recordingStartedAt) / 1000;
        }, 1000);
        showToast("Recording — speak now");
        // Poll audio level
        levelTimer = window.setInterval(async () => {
          try { audioLevel = await getAudioLevel(); } catch { audioLevel = 0; }
        }, 100);
      } catch (e) {
        if (captureStarted) await stopCapture();
        if (recordingTimer) clearInterval(recordingTimer);
        recordingTimer = undefined;
        recording = false;
        showToast(e instanceof Error ? e.message : "Recording failed");
      }
    } else {
      try { await sttStop(); await stopCapture(); } catch {}
      if (levelTimer) { clearInterval(levelTimer); levelTimer = undefined; }
      if (recordingTimer) { clearInterval(recordingTimer); recordingTimer = undefined; }
      audioLevel = 0;
      liveTranscript = "";
      recording = false;
      showToast("Recording stopped");
    }
  }

  onMount(() => () => {
    if (levelTimer) clearInterval(levelTimer);
    if (recordingTimer) clearInterval(recordingTimer);
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void send();
    }
  }

  function resize() {
    if (!ta) return;
    ta.style.height = "auto";
    ta.style.height = `${Math.min(ta.scrollHeight, 160)}px`;
  }

  $effect(() => {
    const provider = activeProvider;
    if (provider) void refreshModels(provider);
  });

  $effect(() => {
    const threadId = app.activeThreadId;
    if (!threadId || threadId === loadedDraftThreadId) return;
    loadedDraftThreadId = threadId;
    draftReady = false;
    void loadChatDraft(threadId)
      .then((savedDraft) => {
        if (app.activeThreadId === threadId) draft = savedDraft || "";
      })
      .catch(() => {})
      .finally(() => {
        if (app.activeThreadId === threadId) draftReady = true;
      });
  });

  $effect(() => {
    const threadId = app.activeThreadId;
    draft;
    queueMicrotask(resize);
    if (draftTimer) clearTimeout(draftTimer);
    if (!draftReady || !threadId) return;
    draftTimer = window.setTimeout(() => void saveChatDraft(threadId, draft), 350);
  });
</script>

<div class="chat">
  <div class="messages" bind:this={scroller}>
    {#each app.chat as msg, i (i + msg.sender + msg.text)}
      <div class="bubble" class:user={msg.sender === "user"} class:agent={msg.sender !== "user"}>
        <div class="who">{msg.sender === "user" ? "You" : "Omi"}</div>
        <div class="text">{msg.text}</div>
      </div>
    {/each}
  </div>

  <!-- Zed-style agent input: anchored bottom, soft border, inline send -->
  <div class="agent-input">
    <textarea
      bind:this={ta}
      bind:value={draft}
      onkeydown={onKey}
      oninput={resize}
      rows="1"
      placeholder={app.busy ? "Thinking…" : "Message the agent…"}
      disabled={app.busy}
      aria-label="Message the agent"
    ></textarea>
      <div class="agent-toolbar">
      <div class="toolbar-left">
        <button
          type="button"
          class="mic-btn"
          class:recording
          onclick={toggleRecord}
          aria-label={recording ? "Stop recording" : "Record audio"}
          title={recording ? "Stop recording" : "Record audio"}
        >
          <MaterialIcon name={recording ? "stop" : "mic"} size={14} />
        </button>
        {#if recording}<span class="recording-duration">{formatRecordingDuration(recordingSeconds)}</span>{/if}
        <select class="model-select" value={activeModel} onchange={(e) => { app.settings.chatModel = (e.target as HTMLSelectElement).value; }} aria-label="Chat model" disabled={!availableModels.length || modelsLoading}>
          {#if !availableModels.length}<option value="">{modelsLoading ? "Loading models…" : "Connect a provider"}</option>{/if}
          {#each availableModels as m (m)}
            <option value={m} selected={activeModel === m}>{m}</option>
          {/each}
        </select>
        <span class="hint">{app.busy ? "…" : "↵ send · ⇧↵ newline"}</span>
      </div>
      {#if liveTranscript}<div class="live-transcript">{liveTranscript}</div>{/if}
      <button
        type="button"
        class="send"
        onclick={() => void send()}
        disabled={app.busy || !draft.trim()}
        aria-label="Send"
      >
        <MaterialIcon name="arrow_upward" size={16} />
      </button>
    </div>
  </div>
</div>

<style>
  .chat {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    gap: 0;
  }
  .messages {
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 8px 4px 16px;
  }
  .bubble {
    max-width: 88%;
    padding: 12px 14px;
    border-radius: 14px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-element);
  }
  .bubble.user {
    align-self: flex-end;
    background: var(--bg-active);
  }
  .bubble.agent {
    align-self: flex-start;
  }
  .who {
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted);
    margin-bottom: 4px;
  }
  .text {
    font-size: 14px;
    line-height: 1.5;
    color: var(--text);
    white-space: pre-wrap;
  }

  /* Zed agent input */
  .agent-input {
    flex: 0 0 auto;
    margin-top: auto;
    border: 1px solid var(--border-subtle);
    border-radius: 12px;
    background: var(--bg-elevated);
    box-shadow: 0 0 0 1px rgba(255, 255, 255, 0.02) inset;
    padding: 10px 12px 8px;
    transition:
      border-color var(--dur-med) var(--ease-soft),
      box-shadow var(--dur-med) var(--ease-soft);
  }
  .agent-input:focus-within {
    border-color: var(--border-focus);
    box-shadow: 0 0 0 3px rgba(59, 158, 255, 0.12);
  }
  textarea {
    width: 100%;
    border: 0;
    outline: none;
    resize: none;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 14px;
    line-height: 1.45;
    min-height: 24px;
    max-height: 160px;
    padding: 0;
    field-sizing: content;
  }
  textarea::placeholder {
    color: var(--text-muted);
  }
  textarea:disabled {
    opacity: 0.6;
  }
  .agent-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-top: 8px;
  }
  .live-transcript { padding: 0 12px 8px; color: var(--text-muted); font-size: 12px; }
  .toolbar-left {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .mic-btn {
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.04);
    color: var(--text-muted);
    display: grid;
    place-items: center;
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease;
  }
  .mic-btn:hover {
    background: rgba(255, 255, 255, 0.1);
    color: var(--text);
  }
  .mic-btn.recording {
    background: rgba(255, 95, 87, 0.2);
    color: var(--danger);
    animation: pulse 1.2s ease infinite;
  }
  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.7; }
  }
  .hint {
    font-size: 11px;
    color: var(--text-muted);
  }
  .recording-duration {
    color: var(--danger);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
  .model-select {
    height: 24px;
    max-width: 210px;
    background: transparent;
    border: 0;
    color: var(--text-muted);
    font: 11px var(--font);
    outline: none;
  }
  .model-select:hover { color: var(--text); }
  .send {
    width: 30px;
    height: 30px;
    border: 0;
    border-radius: 8px;
    display: grid;
    place-items: center;
    background: var(--text);
    color: var(--bg);
    cursor: pointer;
    transition:
      opacity var(--dur-fast) var(--ease-soft),
      transform var(--dur-fast) var(--ease-out);
  }
  .send:hover:not(:disabled) {
    transform: translateY(-1px);
  }
  .send:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }
</style>
