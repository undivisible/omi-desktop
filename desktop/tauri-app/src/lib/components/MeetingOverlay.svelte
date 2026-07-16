<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { app } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import MeetingProfileSelector from "$lib/components/meeting/MeetingProfileSelector.svelte";
  import {
    hideMeetingOverlay,
    toggleMeetingOverlayClickThrough,
    moveMeetingOverlay,
    emergencyErase,
  } from "$lib/tauri";

  let clickThrough = $state(false);
  let transcript = $state("");
  let suggestions = $state<{ id: string; text: string; kind: "note" | "decision" | "action" }[]>([]);
  let screenInsight = $state<string | null>(null);

  function onKeyDown(e: KeyboardEvent) {
    if (e.metaKey || e.ctrlKey) {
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
  }

  onMount(() => {
    document.documentElement.classList.add("meeting-overlay-window");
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
    }).then((u) => unlisteners.push(u));
    return () => {
      document.documentElement.classList.remove("meeting-overlay-window");
      for (const u of unlisteners) u();
    };
  });
</script>

<svelte:window onkeydown={onKeyDown} />

<div class="overlay">
  <div class="header">
    <div class="status">
      <span class="dot live"></span>
      <span class="label">Live</span>
    </div>
    <button
      type="button"
      class="icon-btn"
      onclick={() => { clickThrough = !clickThrough; void toggleMeetingOverlayClickThrough(clickThrough); }}
      aria-label={clickThrough ? "Disable click-through" : "Enable click-through"}
      title={clickThrough ? "Click-through on (Cmd+M)" : "Click-through off (Cmd+M)"}
    >
      <MaterialIcon name={clickThrough ? "visibility_off" : "visibility"} size={14} />
    </button>
    <button
      type="button"
      class="icon-btn"
      onclick={() => void hideMeetingOverlay()}
      aria-label="Close overlay"
      title="Close (Cmd+\)"
    >
      <MaterialIcon name="close" size={14} />
    </button>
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

  <div class="footer">
    <span class="hint">⌘M click-through · ⌘←→↑↓ move · ⌘\ close · ⌘⇧E erase</span>
  </div>
</div>

<style>
  .overlay {
    display: flex;
    flex-direction: column;
    height: 100vh;
    background: rgba(20, 18, 20, 0.92);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    border-radius: 14px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    overflow: hidden;
    color: #e8e0e0;
    font-family: system-ui, sans-serif;
    font-size: 13px;
  }
  .header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    -webkit-app-region: drag;
  }
  .profile {
    padding: 8px 10px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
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
    background: #ff4444;
    animation: pulse 1.5s ease-in-out infinite;
  }
  .label {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: #ff8888;
  }
  .icon-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    background: none;
    border: none;
    color: rgba(255, 255, 255, 0.5);
    cursor: pointer;
    padding: 2px;
    -webkit-app-region: no-drag;
  }
  .icon-btn:hover {
    color: rgba(255, 255, 255, 0.9);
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
    color: rgba(255, 255, 255, 0.85);
  }
  .transcript-empty {
    margin: 0;
    color: rgba(255, 255, 255, 0.3);
    font-size: 12px;
  }
  .screen-insight {
    margin: 8px 0 0;
    padding: 6px 8px;
    border-radius: 8px;
    background: rgba(103, 232, 249, 0.08);
    border-left: 2px solid #67e8f9;
    font-size: 12px;
    line-height: 1.4;
    color: rgba(255, 255, 255, 0.82);
    display: flex;
    align-items: flex-start;
    gap: 6px;
  }
  .screen-insight-tag {
    font-size: 9px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: #67e8f9;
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
    border-top: 1px solid rgba(255, 255, 255, 0.06);
  }
  .suggestion {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 6px 8px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.04);
  }
  .suggestion.note { border-left: 2px solid #67e8f9; }
  .suggestion.decision { border-left: 2px solid #fbbf24; }
  .suggestion.action { border-left: 2px solid #4ade80; }
  .suggestion-kind {
    font-size: 9px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: rgba(255, 255, 255, 0.5);
    flex-shrink: 0;
    padding-top: 2px;
  }
  .suggestion-text {
    font-size: 12px;
    line-height: 1.4;
    color: rgba(255, 255, 255, 0.8);
  }
  .footer {
    padding: 4px 10px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
  }
  .hint {
    font-size: 9px;
    color: rgba(255, 255, 255, 0.25);
  }
  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.3; }
  }
</style>
