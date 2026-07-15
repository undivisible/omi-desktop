<script lang="ts">
  import { onMount } from "svelte";
  import { emit, listen } from "@tauri-apps/api/event";
  import { app, seedHomeCardsFromMemory, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import {
    getProactiveBriefing,
    shouldSurfaceBriefing,
    type ProactiveBriefing,
  } from "$lib/proactive-briefing";
  import {
    disableNotchMode,
    chatCompletion,
    createChatThread,
    getChatThreads,
    getMemoryGraph,
    getSettings,
    isRecording,
    listeningStart,
    listeningStop,
    saveSettings,
    setNotchComposing,
    setNotchExpanded,
    startCapture,
    stopCapture,
  } from "$lib/tauri";
  import { chatProviderConfig } from "$lib/chat-provider";
  import { connectedProviders } from "$lib/provider-models";

  let expanded = $state(false);
  let composing = $state(false);
  let draft = $state("");
  let hoverTimer: number | undefined;
  let recording = $state(false);
  let morningBriefing = $state<ProactiveBriefing | null>(null);
  let floatingMessages = $state<{ sender: string; text: string; timestamp: string }[]>([]);
  let responding = $state(false);
  let onboardingDemo = $state(false);
  const floatingThreadId = "t-floating-bar";

  const activity = $derived(
    app.homeCards
      .filter((c) => c.kind === "appointment" || c.kind === "task" || c.kind === "memory")
      .slice(0, 4),
  );

  onMount(() => {
    void (async () => {
      try {
        app.settings = await getSettings();
        app.providerKeys = app.settings.providerKeys ?? {};
        const threads = await getChatThreads();
        const thread = threads.find((item) => item.id === floatingThreadId);
        if (thread) floatingMessages = thread.messages;
        else await createChatThread(floatingThreadId, "Floating Bar");
        recording = await isRecording();
        const [nodes, edges] = await getMemoryGraph(app.settings.authToken);
        app.nodes = nodes;
        app.edges = edges;
        seedHomeCardsFromMemory();
      } catch {
        /* browser */
      }
    })();
    let unlisten: (() => void) | undefined;
    void listen("proactive-briefing", () => {
      void getProactiveBriefing().then((briefing) => {
        if (!shouldSurfaceBriefing(app.settings, briefing)) return;
        morningBriefing = briefing;
        expanded = true;
        void setNotchExpanded(true);
      }).catch(() => {});
    }).then((stop) => { unlisten = stop; });
    let unlistenChat: (() => void) | undefined;
    void listen<{ thread_id: string; content: string; done?: boolean }>("chat-stream", (event) => {
      if (event.payload.thread_id !== floatingThreadId) return;
      const assistant = { sender: "assistant", text: event.payload.content, timestamp: "" };
      floatingMessages = floatingMessages.at(-1)?.sender === "assistant"
        ? [...floatingMessages.slice(0, -1), assistant]
        : [...floatingMessages, assistant];
    }).then((stop) => { unlistenChat = stop; });
    let unlistenDemo: (() => void) | undefined;
    void listen("onboarding-floating-demo-start", () => {
      onboardingDemo = true;
      expanded = true;
      void setNotchExpanded(true);
    }).then((stop) => { unlistenDemo = stop; });
    return () => { unlisten?.(); unlistenChat?.(); unlistenDemo?.(); };
  });

  function expand() {
    if (hoverTimer) clearTimeout(hoverTimer);
    if (expanded) return;
    expanded = true;
    void setNotchExpanded(true);
  }

  function onEnter() {
    expand();
  }

  function onLeave() {
    hoverTimer = window.setTimeout(() => {
      stopComposing();
      expanded = false;
      void setNotchExpanded(false);
    }, 220);
  }

  function onClosedClick() {
    expand();
  }

  function startComposing() {
    if (composing) return;
    composing = true;
    void setNotchComposing(true);
  }

  function stopComposing() {
    if (!composing) return;
    composing = false;
    void setNotchComposing(false);
  }

  async function openMain() {
    try {
      await disableNotchMode();
      app.settings.notchMode = false;
      await saveSettings(app.settings);
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Failed to open main");
    }
  }

  async function toggleCapture() {
    try {
      if (recording) await stopCapture(); else await startCapture();
      recording = await isRecording();
      showToast(recording ? "Capture started" : "Capture stopped");
    } catch (error) { showToast(error instanceof Error ? error.message : "Capture failed"); }
  }

  async function toggleListening() {
    const enable = !app.listening;
    try {
      if (enable) {
        const apiKey = app.providerKeys.deepgram?.key || app.settings.providerKeys?.deepgram?.key || "";
        if (!apiKey) throw new Error("Add a Deepgram key in Settings → Providers.");
        await listeningStart(apiKey, app.settings.systemAudioCaptureMode, app.settings.vadGate);
      } else {
        await listeningStop();
      }
      app.listening = enable;
      app.settings.listeningEnabled = enable;
      recording = await isRecording();
      await saveSettings(app.settings);
      showToast(enable ? "Listening started" : "Listening stopped");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Listening failed");
    }
  }

  async function sendQuick() {
    const t = draft.trim();
    if (!t || responding) return;
    const { provider, key, endpoint, model } = chatProviderConfig(app.settings, app.providerKeys, app.providerModels);
    if (!connectedProviders(app.settings, app.providerKeys).includes(provider)) return showToast("Connect an AI provider in Settings → Providers.");
    if (!key && provider !== "grok") return showToast("This provider needs an API key for chat.");
    if (!model) return showToast("Choose a model after connecting this provider.");
    draft = "";
    stopComposing();
    responding = true;
    const messages = [...floatingMessages, { sender: "user", text: t, timestamp: "" }];
    floatingMessages = messages;
    try {
      const system = app.settings.systemPrompt ? [{ role: "system", content: app.settings.systemPrompt }] : [];
      const result = await chatCompletion({
        threadId: floatingThreadId,
        messages: [...system, ...messages.map((message) => ({ role: message.sender === "user" ? "user" : "assistant", content: message.text }))],
        model,
        apiKey: key,
        endpoint,
        stream: true,
      });
      if (floatingMessages.at(-1)?.sender !== "assistant") {
        floatingMessages = [...floatingMessages, { sender: "assistant", text: result.content, timestamp: "" }];
      }
      await finishOnboardingDemo();
    } catch (error) {
      floatingMessages = messages.slice(0, -1);
      draft = t;
      showToast(error instanceof Error ? error.message : "Chat failed");
    } finally {
      responding = false;
    }
  }

  async function finishOnboardingDemo() {
    if (!onboardingDemo) return;
    onboardingDemo = false;
    await disableNotchMode();
    await emit("onboarding-floating-demo-complete");
  }
</script>

<div
  class="shell"
  class:expanded
  role="presentation"
  onmouseenter={onEnter}
  onmouseleave={onLeave}
  onpointerenter={onEnter}
  onpointerleave={onLeave}
>
  <div class="notch-body">
    {#if !expanded}
      <button type="button" class="closed" onclick={onClosedClick} aria-label="Expand Omi notch">
        <MaterialIcon name="auto_awesome" size={16} />
        <span class="dot" class:on={app.listening}></span>
        <span class="brand">Omi</span>
        {#if app.listening}<span class="live">live</span>{/if}
      </button>
    {:else}
      <div class="open" class:composing>
        <div class="open-head">
          <div class="open-left"><MaterialIcon name="auto_awesome" size={16} /><span class="dot" class:on={app.listening}></span><span class="brand">Omi</span></div>
          <div class="cutout" aria-hidden="true"></div>
          {#if !composing}
            <div class="actions">
              <button type="button" class="action-btn" onclick={() => void openMain()} title="Open app">
                <MaterialIcon name="open_in_full" size={14} />
              </button>
              <button type="button" class="action-btn" title={recording ? "Stop capture" : "Start capture"} onclick={() => void toggleCapture()}>
                <MaterialIcon name={recording ? "stop" : "mic"} size={14} />
              </button>
              <button type="button" class="action-btn" title={app.listening ? "Stop listening" : "Start listening"} onclick={() => void toggleListening()}>
                <MaterialIcon name="hearing" size={14} />
              </button>
            </div>
          {/if}
        </div>
        {#if !composing}<div class="activity">
          {#if morningBriefing}
            <button type="button" class="briefing" onclick={() => void openMain()}>
              <MaterialIcon name="wb_sunny" size={13} />
              <span><strong>Morning briefing</strong>{morningBriefing.summary}</span>
            </button>
          {/if}
          {#each activity as item (item.id)}
            <div class="row">
              <MaterialIcon
                name={item.kind === "appointment" ? "event" : item.kind === "task" ? "task_alt" : "psychology"}
                size={13}
              />
              <div class="meta">
                <div class="t">{item.title}</div>
                <div class="b">{item.when ? `${item.when} · ` : ""}{item.body}</div>
              </div>
            </div>
          {:else}
            <div class="empty">Upcoming from memory appears here on hover.</div>
          {/each}
        </div>{/if}
        <div class="composer">
          <input
            bind:value={draft}
            placeholder="Ask Omi…"
            aria-label="Notch input"
            onfocus={startComposing}
            onkeydown={(e) => {
              if (e.key === "Escape") stopComposing();
              if (e.key === "Enter") void sendQuick();
            }}
          />
          <button type="button" class="send" onclick={() => void sendQuick()} title="Send" disabled={responding}>
            <MaterialIcon name="arrow_upward" size={15} />
          </button>
        </div>
        {#if !composing && (responding || floatingMessages.at(-1)?.sender === "assistant")}
          <div class="reply">{responding ? "Thinking…" : floatingMessages.at(-1)?.text}</div>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .shell {
    width: 100vw;
    height: 100vh;
    margin: 0;
    padding: 0;
    background: transparent;
    color: #eeeeec;
    font-family: var(--font, system-ui);
    overflow: hidden;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    -webkit-app-region: no-drag;
  }
  .notch-body {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    /* Fully opaque so macOS delivers hover hits across the window */
    background: #000;
    border-radius: 0 0 18px 18px;
    overflow: hidden;
    transition: border-radius 180ms cubic-bezier(0.22, 1, 0.36, 1);
    box-shadow: none;
    -webkit-app-region: no-drag;
  }
  .shell.expanded .notch-body {
    border-radius: 0 0 24px 24px;
  }
  .closed {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: 8px;
    margin: 0;
    border: 0;
    padding: 0 16px;
    width: 100%;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
    -webkit-app-region: no-drag;
  }
  .dot {
    width: 6px;
    height: 6px;
    border-radius: 999px;
    background: #3a3a35;
    flex: 0 0 auto;
  }
  .dot.on {
    background: var(--accent);
    box-shadow: 0 0 8px color-mix(in srgb, var(--accent) 70%, transparent);
  }
  .brand {
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    color: #b5b3ad;
  }
  .live {
    font-size: 9px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--accent);
  }
  .open {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 0 10px 10px;
    -webkit-app-region: no-drag;
  }
  .open-head {
    display: grid;
    grid-template-columns: 1fr 180px 1fr;
    align-items: center;
    min-height: 48px;
  }
  .open-left {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .cutout {
    align-self: stretch;
    border-radius: 0 0 14px 14px;
    background: #000;
  }
  .actions {
    justify-self: end;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .action-btn {
    width: 26px;
    height: 26px;
    border: 0;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.08);
    color: #b5b3ad;
    display: grid;
    place-items: center;
    cursor: pointer;
    transition: background 120ms ease;
  }
  .action-btn:hover {
    background: rgba(255, 255, 255, 0.16);
    color: #eeeeec;
  }
  .activity {
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .row {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    padding: 4px 6px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.04);
  }
  .briefing {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    border: 0;
    width: 100%;
    padding: 5px 6px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.08);
    color: #eeeeec;
    font: inherit;
    font-size: 11px;
    text-align: left;
    cursor: pointer;
  }
  .briefing span { display: grid; gap: 1px; color: #b5b3ad; }
  .briefing strong { color: #eeeeec; }
  .t {
    font-size: 11px;
    font-weight: 600;
    color: #eeeeec;
  }
  .b {
    font-size: 10px;
    color: #6f6d66;
    margin-top: 1px;
  }
  .empty {
    font-size: 11px;
    color: #6f6d66;
    padding: 6px;
  }
  .composer {
    display: flex;
    gap: 5px;
    align-items: center;
  }
  .open.composing {
    gap: 0;
    padding: 0;
  }
  .open.composing .open-head {
    height: 32px;
    padding: 0 16px;
  }
  .open.composing .cutout,
  .open.composing .actions {
    display: none;
  }
  .open.composing .composer {
    flex: 1;
    gap: 8px;
    padding: 10px 14px 14px;
    background: #000;
  }
  .open.composing input {
    background: transparent;
    border-radius: 0;
    padding: 7px 0;
  }
  input {
    flex: 1;
    border: 0;
    outline: none;
    background: rgba(255, 255, 255, 0.06);
    color: #eeeeec;
    border-radius: 8px;
    padding: 7px 10px;
    font: inherit;
    font-size: 12px;
  }
  input::placeholder {
    color: #6f6d66;
  }
  .send {
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.1);
    color: #b5b3ad;
    display: grid;
    place-items: center;
    cursor: pointer;
    margin-left: 0;
    transition: background 120ms ease;
  }
  .open.composing .send {
    width: 30px;
    height: 30px;
    border-radius: 999px;
    background: #fff;
    color: #000;
  }
  .open.composing .send:hover {
    background: #e6e6e6;
    color: #000;
  }
  .send:hover {
    background: var(--accent-dim);
    color: var(--text);
  }
  .send:disabled {
    cursor: wait;
    opacity: 0.55;
  }
  .reply {
    padding: 0 8px 7px;
    color: #b5b3ad;
    font-size: 11px;
    line-height: 1.3;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
