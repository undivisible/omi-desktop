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
    setNotchExpanded,
    startCapture,
    stopCapture,
  } from "$lib/tauri";
  import { chatProviderConfig } from "$lib/chat-provider";
  import { connectedProviders } from "$lib/provider-models";

  let expanded = $state(false);
  let inputFocused = $state(false);
  let draft = $state("");
  let leaveTimer: number | undefined;
  let hoverTimer: number | undefined;
  let hovering = $state(false);
  let recording = $state(false);
  let morningBriefing = $state<ProactiveBriefing | null>(null);
  let floatingMessages = $state<{ sender: string; text: string; timestamp: string }[]>([]);
  let responding = $state(false);
  let onboardingDemo = $state(false);
  let chatPhase = $state<"idle" | "launching" | "skeleton" | "streaming">("idle");
  let flyingText = $state("");
  const floatingThreadId = "t-floating-bar";

  const activity = $derived(
    app.homeCards
      .filter((c) => c.kind === "appointment" || c.kind === "task" || c.kind === "memory")
      .slice(0, 4),
  );
  const inChat = $derived(chatPhase !== "idle");
  const latestAssistant = $derived(floatingMessages.at(-1)?.sender === "assistant" ? floatingMessages.at(-1)?.text ?? "" : "");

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
        expand();
      }).catch(() => {});
    }).then((stop) => { unlisten = stop; });
    let unlistenChat: (() => void) | undefined;
    void listen<{ thread_id: string; content: string; done?: boolean }>("chat-stream", (event) => {
      if (event.payload.thread_id !== floatingThreadId) return;
      if (chatPhase === "skeleton" || chatPhase === "streaming") chatPhase = "streaming";
      const assistant = { sender: "assistant", text: event.payload.content, timestamp: "" };
      floatingMessages = floatingMessages.at(-1)?.sender === "assistant"
        ? [...floatingMessages.slice(0, -1), assistant]
        : [...floatingMessages, assistant];
      if (event.payload.done) {
        chatPhase = "idle";
        flyingText = "";
      }
    }).then((stop) => { unlistenChat = stop; });
    let unlistenDemo: (() => void) | undefined;
    void listen("onboarding-floating-demo-start", () => {
      onboardingDemo = true;
      expand();
    }).then((stop) => { unlistenDemo = stop; });
    let unlistenMode: (() => void) | undefined;
    void listen<boolean>("notch-mode-changed", ({ payload }) => {
      if (payload) {
        hovering = false;
        inputFocused = false;
        chatPhase = "idle";
        flyingText = "";
        collapse(true);
      }
    }).then((stop) => { unlistenMode = stop; });
    return () => {
      if (leaveTimer) clearTimeout(leaveTimer);
      if (hoverTimer) clearTimeout(hoverTimer);
      unlisten?.();
      unlistenChat?.();
      unlistenDemo?.();
      unlistenMode?.();
    };
  });

  function expand() {
    if (leaveTimer) {
      clearTimeout(leaveTimer);
      leaveTimer = undefined;
    }
    if (expanded) return;
    expanded = true;
    void setNotchExpanded(true);
  }

  function collapse(force = false) {
    if (leaveTimer) {
      clearTimeout(leaveTimer);
      leaveTimer = undefined;
    }
    if (!force && (hovering || inputFocused || responding || inChat)) return;
    inputFocused = false;
    if (!expanded) return;
    expanded = false;
    void setNotchExpanded(false);
  }

  function onEnter() {
    hovering = true;
    if (leaveTimer) {
      clearTimeout(leaveTimer);
      leaveTimer = undefined;
    }
    if (hoverTimer) clearTimeout(hoverTimer);
    hoverTimer = window.setTimeout(() => {
      if (hovering) expand();
    }, 80);
  }

  function onLeave() {
    hovering = false;
    if (hoverTimer) {
      clearTimeout(hoverTimer);
      hoverTimer = undefined;
    }
    leaveTimer = window.setTimeout(() => collapse(), 180);
  }

  async function openMain() {
    try {
      hovering = false;
      inputFocused = false;
      chatPhase = "idle";
      flyingText = "";
      collapse(true);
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

  function sleep(ms: number) {
    return new Promise((resolve) => setTimeout(resolve, ms));
  }

  async function sendQuick() {
    const t = draft.trim();
    if (!t || responding) return;
    const { provider, key, endpoint, model } = chatProviderConfig(app.settings, app.providerKeys, app.providerModels);
    if (!connectedProviders(app.settings, app.providerKeys).includes(provider)) return showToast("Connect an AI provider in Settings → Providers.");
    if (!key && provider !== "grok") return showToast("This provider needs an API key for chat.");
    if (!model) return showToast("Choose a model after connecting this provider.");

    draft = "";
    inputFocused = false;
    flyingText = t;
    chatPhase = "launching";
    responding = true;
    expand();

    const messages = [...floatingMessages, { sender: "user", text: t, timestamp: "" }];
    floatingMessages = messages;

    await sleep(260);
    if (chatPhase === "launching") chatPhase = "skeleton";
    await sleep(180);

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
      chatPhase = "idle";
      flyingText = "";
      await finishOnboardingDemo();
    } catch (error) {
      floatingMessages = messages.slice(0, -1);
      draft = t;
      chatPhase = "idle";
      flyingText = "";
      showToast(error instanceof Error ? error.message : "Chat failed");
    } finally {
      responding = false;
      if (!hovering && !inputFocused) collapse();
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
  class="m-0 flex h-screen w-screen items-start justify-center overflow-hidden bg-transparent p-0 font-[system-ui,sans-serif] text-[#eeeeec] [-webkit-app-region:no-drag]"
  class:expanded
  role="presentation"
  onmouseenter={onEnter}
  onmouseleave={onLeave}
  onpointerenter={onEnter}
  onpointerleave={onLeave}
>
  <div
    class="relative grid h-full w-full overflow-hidden bg-black [-webkit-app-region:no-drag] transition-[border-radius] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] {expanded ? 'rounded-b-[22px]' : 'rounded-b-[14px]'}"
  >
    <div
      class="col-start-1 row-start-1 min-h-0 min-w-0 transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] {expanded ? 'pointer-events-none -translate-y-1 scale-[0.98] opacity-0' : 'pointer-events-auto translate-y-0 scale-100 opacity-100'}"
      aria-hidden={expanded}
    >
      <div class="flex h-full w-full items-center justify-start gap-2 px-4">
        <MaterialIcon name="auto_awesome" size={16} />
        <span class="h-1.5 w-1.5 shrink-0 rounded-full {app.listening ? 'bg-white shadow-[0_0_8px_rgba(255,255,255,0.45)]' : 'bg-[#3a3a35]'}"></span>
        <span class="text-[11px] font-semibold tracking-[0.04em] text-[#b5b3ad]">Omi</span>
        {#if app.listening}<span class="text-[9px] uppercase tracking-[0.06em] text-white">live</span>{/if}
      </div>
    </div>

    <div
      class="col-start-1 row-start-1 min-h-0 min-w-0 transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] {expanded ? 'pointer-events-auto translate-y-0 scale-100 opacity-100' : 'pointer-events-none translate-y-2 scale-[0.98] opacity-0'}"
      aria-hidden={!expanded}
    >
      <div class="flex h-full min-h-0 flex-col gap-2 px-3 pb-3">
        <div class="grid min-h-[42px] grid-cols-[1fr_minmax(120px,180px)_1fr] items-center">
          <div class="flex items-center gap-2">
            <MaterialIcon name="auto_awesome" size={16} />
            <span class="h-1.5 w-1.5 shrink-0 rounded-full {app.listening ? 'bg-white shadow-[0_0_8px_rgba(255,255,255,0.45)]' : 'bg-[#3a3a35]'}"></span>
            <span class="text-[11px] font-semibold tracking-[0.04em] text-[#b5b3ad]">Omi</span>
          </div>
          <div class="self-stretch rounded-b-[14px] bg-black" aria-hidden="true"></div>
          <div class="flex items-center justify-end gap-1">
            <button type="button" class="grid h-[26px] w-[26px] place-items-center rounded-lg border-0 bg-white/10 text-[#b5b3ad] transition hover:-translate-y-px hover:bg-white/15 hover:text-[#eeeeec]" onclick={() => void openMain()} title="Open app">
              <MaterialIcon name="open_in_full" size={14} />
            </button>
            <button type="button" class="grid h-[26px] w-[26px] place-items-center rounded-lg border-0 bg-white/10 text-[#b5b3ad] transition hover:-translate-y-px hover:bg-white/15 hover:text-[#eeeeec]" title={recording ? "Stop capture" : "Start capture"} onclick={() => void toggleCapture()}>
              <MaterialIcon name={recording ? "stop" : "mic"} size={14} />
            </button>
            <button type="button" class="grid h-[26px] w-[26px] place-items-center rounded-lg border-0 bg-white/10 text-[#b5b3ad] transition hover:-translate-y-px hover:bg-white/15 hover:text-[#eeeeec]" title={app.listening ? "Stop listening" : "Start listening"} onclick={() => void toggleListening()}>
              <MaterialIcon name="hearing" size={14} />
            </button>
          </div>
        </div>

        <div class="relative min-h-0 flex-1 overflow-hidden">
          <div class="flex h-full min-h-0 flex-col gap-1 overflow-auto transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] {inChat ? 'pointer-events-none -translate-y-2 scale-[0.98] opacity-0' : 'translate-y-0 scale-100 opacity-100'}">
            {#if morningBriefing}
              <button type="button" class="flex w-full items-start gap-1.5 rounded-[10px] border-0 bg-white/[0.05] px-2 py-1.5 text-left text-[11px] text-[#eeeeec] transition hover:bg-white/10" onclick={() => void openMain()}>
                <MaterialIcon name="wb_sunny" size={13} />
                <span class="grid gap-px text-[#b5b3ad]"><strong class="text-[#eeeeec]">Morning briefing</strong>{morningBriefing.summary}</span>
              </button>
            {/if}
            {#each activity as item (item.id)}
              <div class="flex items-start gap-1.5 rounded-[10px] bg-white/[0.05] px-2 py-1.5">
                <MaterialIcon name={item.kind === "appointment" ? "event" : item.kind === "task" ? "task_alt" : "psychology"} size={13} />
                <div class="min-w-0">
                  <div class="text-[11px] font-semibold text-[#eeeeec]">{item.title}</div>
                  <div class="mt-px text-[10px] text-[#6f6d66]">{item.when ? `${item.when} · ` : ""}{item.body}</div>
                </div>
              </div>
            {:else}
              <div class="px-2 py-2 text-[11px] text-[#6f6d66]">Upcoming from memory appears here on hover.</div>
            {/each}
          </div>

          <div class="absolute inset-0 flex flex-col gap-2 overflow-hidden transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] {inChat ? 'translate-y-0 opacity-100' : 'pointer-events-none translate-y-3 opacity-0'}">
            {#if flyingText}
              <div class="ml-auto max-w-[82%] rounded-[12px] bg-white/10 px-2.5 py-1.5 text-[11px] leading-snug text-[#eeeeec] transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] {chatPhase === 'launching' ? '-translate-y-1 scale-[1.01]' : 'translate-y-0'}">
                {flyingText}
              </div>
            {/if}

            {#if chatPhase === "skeleton"}
              <div class="flex max-w-[88%] flex-col gap-1.5 rounded-[12px] bg-white/[0.05] px-2.5 py-2 transition-opacity duration-300">
                <div class="h-2 w-[72%] animate-pulse rounded bg-white/15"></div>
                <div class="h-2 w-[54%] animate-pulse rounded bg-white/10"></div>
                <div class="h-2 w-[40%] animate-pulse rounded bg-white/10"></div>
              </div>
            {:else if chatPhase === "streaming" || (chatPhase === "idle" && latestAssistant)}
              <div class="max-h-20 max-w-[92%] overflow-auto rounded-[12px] bg-white/[0.05] px-2.5 py-2 text-[11px] leading-snug text-[#b5b3ad] whitespace-pre-wrap transition-opacity duration-300 {chatPhase === 'streaming' ? 'opacity-100' : 'opacity-100'}">
                {latestAssistant || "…"}
              </div>
            {/if}
          </div>
        </div>

        <div class="flex items-center gap-1.5">
          <input
            bind:value={draft}
            placeholder="Ask Omi…"
            aria-label="Notch input"
            class="min-w-0 flex-1 rounded-[10px] border-0 bg-white/[0.07] px-3 py-2 text-xs text-[#eeeeec] outline-none transition placeholder:text-[#6f6d66] focus:bg-white/10 focus:shadow-[inset_0_0_0_1px_rgba(255,255,255,0.12)]"
            onfocus={() => { inputFocused = true; expand(); }}
            onblur={() => {
              inputFocused = false;
              if (!hovering) leaveTimer = window.setTimeout(() => collapse(), 180);
            }}
            onkeydown={(e) => {
              if (e.key === "Escape") {
                inputFocused = false;
                (e.currentTarget as HTMLInputElement).blur();
                if (!hovering) collapse();
              }
              if (e.key === "Enter") void sendQuick();
            }}
          />
          <button
            type="button"
            class="grid h-7 w-7 place-items-center rounded-lg border-0 bg-white/10 text-[#b5b3ad] transition enabled:hover:-translate-y-px enabled:hover:bg-white/15 enabled:hover:text-[#eeeeec] disabled:cursor-default disabled:opacity-45"
            onclick={() => void sendQuick()}
            title="Send"
            disabled={responding}
          >
            <MaterialIcon name="arrow_upward" size={15} />
          </button>
        </div>
      </div>
    </div>
  </div>
</div>
