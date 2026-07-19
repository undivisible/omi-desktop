<script lang="ts">
  import { onMount } from "svelte";
  import { emit, listen } from "@tauri-apps/api/event";
  import { app } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import MeetingProfileSelector from "$lib/components/meeting/MeetingProfileSelector.svelte";
  import {
    hideMeetingOverlay,
    toggleMeetingOverlayClickThrough,
    moveMeetingOverlay,
    moveMeetingOverlayToPreset,
    emergencyErase,
    chatCompletion,
    getSettings,
    saveSettings,
  } from "$lib/tauri";
  import { chatProviderConfig } from "$lib/chat-provider";
  import { chatSystemPrompt } from "$lib/chat-system-prompt";
  import { connectedProviders } from "$lib/provider-models";

  const PRESETS: Array<"top-right" | "top-left" | "bottom-right" | "bottom-left"> = [
    "top-right",
    "top-left",
    "bottom-right",
    "bottom-left",
  ];

  let clickThrough = $state(false);
  let hovered = $state(false);
  let transcript = $state("");
  let suggestions = $state<{ id: string; text: string; kind: "note" | "decision" | "action" }[]>([]);
  let screenInsight = $state<string | null>(null);

  let qaDraft = $state("");
  let qaAsking = $state(false);
  let qaHistory = $state<{ question: string; answer: string; done: boolean }[]>([]);
  const qaThreadId = "meeting-overlay-qa";

  const overlayStyle = $derived(app.settings.overlayStyle || "full");
  const overlayOpacity = $derived(app.settings.overlayOpacity ?? 0.92);

  function styleClasses() {
    const base = "overlay ";
    if (overlayStyle === "invisible") return base + "invisible";
    if (overlayStyle === "minimal") return base + "minimal";
    return base + "full";
  }

  function opacityCss() {
    if (overlayStyle === "invisible") return "0";
    return String(overlayOpacity);
  }

  function onKeyDown(e: KeyboardEvent) {
    if (!(e.metaKey || e.ctrlKey)) return;
    if (e.shiftKey && e.key.toLowerCase() === "r") {
      e.preventDefault();
      const current = app.settings.overlayPosition || "top-right";
      const next = PRESETS[(PRESETS.indexOf(current) + 1) % PRESETS.length];
      app.settings.overlayPosition = next;
      void saveSettings(app.settings);
      void moveMeetingOverlayToPreset(next);
      return;
    }
    if (e.key === "m") {
      e.preventDefault();
      clickThrough = !clickThrough;
      void toggleMeetingOverlayClickThrough(clickThrough);
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      void moveMeetingOverlay(-20, 0);
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      void moveMeetingOverlay(20, 0);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      void moveMeetingOverlay(0, -20);
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      void moveMeetingOverlay(0, 20);
    } else if (e.key === "\\") {
      e.preventDefault();
      void hideMeetingOverlay();
    } else if (e.shiftKey && (e.key === "e" || e.key === "E")) {
      e.preventDefault();
      void emergencyErase();
    }
  }

  async function askQuestion() {
    const question = qaDraft.trim();
    if (!question || qaAsking) return;
    const { provider, key, endpoint, model } = chatProviderConfig(
      app.settings,
      app.providerKeys,
      app.providerModels,
    );
    if (!connectedProviders(app.settings, app.providerKeys).includes(provider) || !model || (!key && provider !== "grok" && provider !== "device")) {
      qaHistory = [...qaHistory, { question, answer: "Connect an AI provider in Settings → Providers to use Q&A.", done: true }];
      qaDraft = "";
      return;
    }
    qaAsking = true;
    const historyEntry = { question, answer: "", done: false };
    qaHistory = [...qaHistory, historyEntry];
    qaDraft = "";

    const context = transcript.trim() || "No transcript yet.";
    const systemPrompt = `${chatSystemPrompt(app.settings.systemPrompt)}\n\nYou are answering a question about the current meeting. Use the following transcript as context:\n\n${context}`;
    try {
      await chatCompletion({
        threadId: qaThreadId,
        messages: [
          { role: "system", content: systemPrompt },
          { role: "user", content: question },
        ],
        model,
        apiKey: key,
        endpoint,
        stream: true,
        systemPrompt,
        provider,
      });
    } catch (error) {
      qaHistory = qaHistory.map((h, i) =>
        i === qaHistory.length - 1 ? { ...h, answer: error instanceof Error ? error.message : "Q&A failed", done: true } : h
      );
      qaAsking = false;
    }
  }

  onMount(() => {
    document.documentElement.classList.add("meeting-overlay-window");
    void (async () => {
      try {
        app.settings = await getSettings();
        app.providerKeys = app.settings.providerKeys ?? {};
        if (app.settings.overlayPosition) {
          await moveMeetingOverlayToPreset(app.settings.overlayPosition);
        }
      } catch {
        /* best effort */
      }
    })();

    const unlisteners: (() => void)[] = [];
    void listen<string>("meeting-overlay-transcript", ({ payload }) => {
      transcript = payload;
    }).then((u) => unlisteners.push(u));
    void listen<{ id: string; text: string; kind: "note" | "decision" | "action" }>("meeting-overlay-suggestion", ({ payload }) => {
      suggestions = [...suggestions, payload].slice(-8);
    }).then((u) => unlisteners.push(u));
    void listen<{ insights?: { text: string }[]; error?: string }>("meeting-overlay-screen-analysis", ({ payload }) => {
      if (payload?.error) {
        screenInsight = null;
        return;
      }
      const first = payload?.insights?.[0]?.text;
      screenInsight = first ?? null;
    }).then((u) => unlisteners.push(u));
    void listen("clear-sensitive-data", () => {
      transcript = "";
      suggestions = [];
      qaHistory = [];
    }).then((u) => unlisteners.push(u));
    void listen<{ thread_id: string; content: string; done?: boolean; interrupted?: boolean }>("chat-stream", (event) => {
      if (event.payload.thread_id !== qaThreadId) return;
      qaHistory = qaHistory.map((h, i) =>
        i === qaHistory.length - 1
          ? { ...h, answer: event.payload.content, done: !!event.payload.done || !!event.payload.interrupted }
          : h
      );
      if (event.payload.done || event.payload.interrupted) qaAsking = false;
    }).then((u) => unlisteners.push(u));
    return () => {
      document.documentElement.classList.remove("meeting-overlay-window");
      for (const u of unlisteners) u();
    };
  });
</script>

<svelte:window onkeydown={onKeyDown} />

<div
  class={styleClasses()}
  class:hovered
  style:--overlay-opacity={opacityCss()}
  onmouseenter={() => (hovered = true)}
  onmouseleave={() => (hovered = false)}
  role="application"
  aria-label="Meeting overlay"
>
  <div class="header">
    <div class="status">
      <span class="dot live"></span>
      <span class="label">Live</span>
    </div>
    <div class="window-actions">
      <button
        type="button"
        class="icon-btn"
        onclick={() => { clickThrough = !clickThrough; void toggleMeetingOverlayClickThrough(clickThrough); }}
        aria-label={clickThrough ? "Disable click-through" : "Enable click-through"}
        title={clickThrough ? "Click-through on (⌘M)" : "Click-through off (⌘M)"}
      >
        <MaterialIcon name={clickThrough ? "visibility_off" : "visibility"} size={14} />
      </button>
      <button
        type="button"
        class="icon-btn"
        onclick={() => void hideMeetingOverlay()}
        aria-label="Close overlay"
        title="Close (⌘\\)"
      >
        <MaterialIcon name="close" size={14} />
      </button>
    </div>
  </div>

  <div class="profile">
    <MeetingProfileSelector />
  </div>

  <div class="transcript">
    {#if transcript}
      <p class="transcript-text">{transcript}</p>
    {:else}
      <p class="transcript-empty">Waiting for transcript…</p>
    {/if}
    {#if screenInsight}
      <p class="screen-insight"><span class="screen-insight-tag">screen</span>{screenInsight}</p>
    {/if}
  </div>

  <div class="suggestions">
    {#each suggestions as s (s.id)}
      <div class="suggestion {s.kind}">
        <span class="suggestion-kind">{s.kind}</span>
        <span class="suggestion-text">{s.text}</span>
      </div>
    {/each}
  </div>

  <div class="qa">
    {#if qaHistory.length > 0}
      <div class="qa-history">
        {#each qaHistory as entry}
          <div class="qa-pair">
            <div class="qa-question"><span class="qa-label">Q</span>{entry.question}</div>
            {#if entry.answer || entry.done}
              <div class="qa-answer"><span class="qa-label">A</span>{entry.answer || "…"}</div>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
    <div class="qa-composer">
      <input
        type="text"
        class="qa-input"
        placeholder="Ask about the meeting…"
        bind:value={qaDraft}
        disabled={qaAsking}
        onkeydown={(e) => { if (e.key === "Enter") void askQuestion(); }}
        aria-label="Ask about the meeting"
      />
      <button
        type="button"
        class="qa-send"
        disabled={!qaDraft.trim() || qaAsking}
        onclick={() => void askQuestion()}
        aria-label="Send question"
      >
        <MaterialIcon name={qaAsking ? "hourglass_top" : "send"} size={14} />
      </button>
    </div>
  </div>

  <div class="footer">
    <span class="hint">⌘M click-through · ⌘←→↑↓ move · ⌘⇧R preset · ⌘\\ close · ⌘⇧E erase</span>
  </div>
</div>

<style>
  .overlay {
    display: flex;
    flex-direction: column;
    height: 100vh;
    background: color-mix(in srgb, var(--bg-elevated) calc(var(--overlay-opacity) * 100%), transparent);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    border-radius: var(--radius-lg);
    border: 1px solid var(--border-subtle);
    overflow: hidden;
    color: var(--text);
    font-family: var(--font);
    font-size: 13px;
    transition: opacity var(--dur-fast) var(--ease-soft), background-color var(--dur-fast) var(--ease-soft);
  }
  .overlay.minimal .profile,
  .overlay.minimal .footer,
  .overlay.minimal .suggestion-kind,
  .overlay.invisible .profile,
  .overlay.invisible .footer {
    display: none;
  }
  .overlay.invisible {
    background: transparent;
    border-color: transparent;
    opacity: 0;
    pointer-events: none;
  }
  .overlay.invisible.hovered,
  .overlay.invisible:focus-within {
    background: color-mix(in srgb, var(--bg-elevated) calc(var(--overlay-opacity, 0.92) * 100%), transparent);
    border-color: var(--border-subtle);
    opacity: 1;
    pointer-events: auto;
  }
  .overlay.invisible .header,
  .overlay.invisible .transcript,
  .overlay.invisible .suggestions,
  .overlay.invisible .qa {
    opacity: 0;
  }
  .overlay.invisible.hovered .header,
  .overlay.invisible.hovered .transcript,
  .overlay.invisible.hovered .suggestions,
  .overlay.invisible.hovered .qa,
  .overlay.invisible:focus-within .header,
  .overlay.invisible:focus-within .transcript,
  .overlay.invisible:focus-within .suggestions,
  .overlay.invisible:focus-within .qa {
    opacity: 1;
  }
  .header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--border-subtle);
    -webkit-app-region: drag;
  }
  .window-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: auto;
  }
  .profile {
    padding: 8px 10px;
    border-bottom: 1px solid var(--border-subtle);
  }
  .status {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 1;
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
  }
  .dot.live {
    background: var(--danger);
    animation: pulse 1.5s ease-in-out infinite;
  }
  .label {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: color-mix(in srgb, var(--danger) 70%, var(--text));
  }
  .icon-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    background: none;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    padding: 2px;
    -webkit-app-region: no-drag;
    border-radius: var(--radius-sm);
    transition: color var(--dur-fast) var(--ease-soft), background-color var(--dur-fast) var(--ease-soft);
  }
  .icon-btn:hover {
    color: var(--text);
    background: var(--bg-hover);
  }
  .transcript {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 10px 12px;
  }
  .transcript-text {
    margin: 0;
    line-height: 1.5;
    font-size: 13px;
    color: var(--text-soft);
  }
  .transcript-empty {
    margin: 0;
    color: var(--text-muted);
    font-size: 12px;
  }
  .screen-insight {
    margin: 8px 0 0;
    padding: 6px 8px;
    border-radius: var(--radius);
    background: var(--success-tint);
    border-left: 2px solid var(--success);
    font-size: 12px;
    line-height: 1.4;
    color: var(--text-soft);
    display: flex;
    align-items: flex-start;
    gap: 6px;
  }
  .screen-insight-tag {
    font-size: 9px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--success);
    flex-shrink: 0;
    padding-top: 2px;
  }
  .suggestions {
    max-height: 40%;
    overflow-y: auto;
    padding: 6px 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    border-top: 1px solid var(--border-subtle);
  }
  .suggestion {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 6px 8px;
    border-radius: var(--radius);
    background: var(--bg-element);
  }
  .suggestion.note { border-left: 2px solid var(--success); }
  .suggestion.decision { border-left: 2px solid var(--warn); }
  .suggestion.action { border-left: 2px solid var(--ok); }
  .suggestion-kind {
    font-size: 9px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    flex-shrink: 0;
    padding-top: 2px;
  }
  .suggestion-text {
    font-size: 12px;
    line-height: 1.4;
    color: var(--text-soft);
  }
  .qa {
    border-top: 1px solid var(--border-subtle);
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .qa-history {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: 120px;
    overflow-y: auto;
  }
  .qa-pair {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .qa-question,
  .qa-answer {
    font-size: 12px;
    line-height: 1.4;
    display: flex;
    gap: 6px;
  }
  .qa-question {
    color: var(--text-soft);
  }
  .qa-answer {
    color: var(--text-muted);
  }
  .qa-label {
    font-size: 9px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    flex-shrink: 0;
    width: 12px;
  }
  .qa-composer {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .qa-input {
    flex: 1;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius);
    padding: 6px 8px;
    background: var(--bg-element);
    color: var(--text);
    font: inherit;
    font-size: 12px;
    outline: none;
  }
  .qa-input:focus {
    border-color: var(--border-focus);
  }
  .qa-send {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: var(--radius);
    background: var(--bg-element);
    color: var(--text-soft);
    cursor: pointer;
    transition: background-color var(--dur-fast) var(--ease-soft), color var(--dur-fast) var(--ease-soft);
  }
  .qa-send:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text);
  }
  .qa-send:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .footer {
    padding: 4px 10px;
    border-top: 1px solid var(--border-subtle);
  }
  .hint {
    font-size: 9px;
    color: var(--text-muted);
  }
  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.3; }
  }
</style>
