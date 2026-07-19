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
  import { chatSystemPrompt } from "$lib/chat-system-prompt";
  import { connectedProviders } from "$lib/provider-models";

  let expanded = $state(false);
  let draft = $state("");
  let leaveTimer: number | undefined;
  let ignoreLeaveUntil = 0;
  let hovering = $state(false);
  let recording = $state(false);
  let morningBriefing = $state<ProactiveBriefing | null>(null);
  let floatingMessages = $state<{ sender: string; text: string; timestamp: string }[]>([]);
  let responding = $state(false);
  let onboardingDemo = $state(false);
  let chatPhase = $state<"idle" | "launching" | "skeleton" | "streaming">("idle");
  let flyingText = $state("");
  let dictating = $state(false);
  let dictationPreview = $state("");
  let composer: HTMLInputElement | undefined = $state();
  const floatingThreadId = "t-floating-bar";

  const activity = $derived(
    app.homeCards
      .filter((c) => c.kind === "appointment" || c.kind === "task" || c.kind === "memory")
      .slice(0, 8),
  );
  const inChat = $derived(chatPhase !== "idle");
  const latestAssistant = $derived(
    floatingMessages.at(-1)?.sender === "assistant" ? floatingMessages.at(-1)?.text ?? "" : "",
  );

  let carouselIdx = $state(0);
  let carouselTimer: number | undefined;

  const carouselCount = $derived(activity.length);

  $effect(() => {
    if (carouselCount <= 1) {
      if (carouselTimer) { clearInterval(carouselTimer); carouselTimer = undefined; }
      return;
    }
    if (carouselTimer) clearInterval(carouselTimer);
    carouselTimer = window.setInterval(() => {
      carouselIdx = (carouselIdx + 1) % carouselCount;
    }, 4000);
    return () => { if (carouselTimer) { clearInterval(carouselTimer); carouselTimer = undefined; } };
  });

  function carouselPrev() {
    if (carouselCount <= 1) return;
    carouselIdx = (carouselIdx - 1 + carouselCount) % carouselCount;
  }
  function carouselNext() {
    if (carouselCount <= 1) return;
    carouselIdx = (carouselIdx + 1) % carouselCount;
  }

  function composerHasFocus() {
    return Boolean(composer && document.activeElement === composer);
  }

  function busyOpen() {
    return responding || chatPhase === "launching" || chatPhase === "skeleton" || chatPhase === "streaming";
  }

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

    const stops: Array<() => void> = [];
    void listen("proactive-briefing", () => {
      void getProactiveBriefing().then((briefing) => {
        if (!shouldSurfaceBriefing(app.settings, briefing)) return;
        morningBriefing = briefing;
        expand();
      }).catch(() => {});
    }).then((stop) => stops.push(stop));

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
        if (!hovering && !composerHasFocus()) scheduleCollapse(260);
      }
    }).then((stop) => stops.push(stop));

    void listen("onboarding-floating-demo-start", () => {
      onboardingDemo = true;
      expand();
    }).then((stop) => stops.push(stop));

    void listen<boolean>("notch-mode-changed", ({ payload }) => {
      if (payload) {
        hovering = false;
        chatPhase = "idle";
        flyingText = "";
        expanded = false;
      }
    }).then((stop) => stops.push(stop));

    void listen("record-shortcut-pressed", () => {
      if ((app.settings.recordShortcutMode || "toggle") !== "hold") return;
      dictating = true;
      dictationPreview = "";
    }).then((stop) => stops.push(stop));

    void listen("record-shortcut-released", () => {
      dictating = false;
      dictationPreview = "";
    }).then((stop) => stops.push(stop));

    void listen<{ transcript: string; is_final: boolean }>("stt-transcript", (event) => {
      if (!dictating) return;
      if (event.payload.is_final) {
        dictationPreview = dictationPreview ? `${dictationPreview} ${event.payload.transcript}` : event.payload.transcript;
      } else {
        dictationPreview = event.payload.transcript;
      }
    }).then((stop) => stops.push(stop));

    // Floating NSPanel webviews sometimes drop mouseleave; catch true window exit.
    const onWindowOut = (event: MouseEvent) => {
      if (!expanded) return;
      if (event.relatedTarget) return;
      hovering = false;
      scheduleCollapse(120);
    };
    window.addEventListener("mouseout", onWindowOut);
    document.addEventListener("mouseleave", onWindowOut);

    return () => {
      clearLeave();
      window.removeEventListener("mouseout", onWindowOut);
      document.removeEventListener("mouseleave", onWindowOut);
      for (const stop of stops) stop();
    };
  });

  function clearLeave() {
    if (leaveTimer) {
      clearTimeout(leaveTimer);
      leaveTimer = undefined;
    }
  }

  function scheduleCollapse(delay = 160) {
    clearLeave();
    leaveTimer = window.setTimeout(() => {
      if (hovering || composerHasFocus() || busyOpen()) return;
      collapse(true);
    }, delay);
  }

  function expand() {
    clearLeave();
    // Ignore synthetic leave events fired while the native panel resizes open.
    ignoreLeaveUntil = Date.now() + 280;
    if (expanded) return;
    expanded = true;
    void setNotchExpanded(true);
  }

  function collapse(force = false) {
    clearLeave();
    if (!force && (hovering || composerHasFocus() || busyOpen())) return;
    if (composer && document.activeElement === composer) composer.blur();
    if (!expanded) return;
    expanded = false;
    void setNotchExpanded(false);
  }

  function onEnter() {
    hovering = true;
    clearLeave();
    expand();
  }

  function onLeave() {
    if (Date.now() < ignoreLeaveUntil) return;
    hovering = false;
    // Keep open only while the user is typing or a response is in-flight.
    if (composerHasFocus() || busyOpen()) return;
    scheduleCollapse(140);
  }

  async function openMain() {
    try {
      hovering = false;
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
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Capture failed");
    }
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
    if (!connectedProviders(app.settings, app.providerKeys).includes(provider)) {
      return showToast("Connect an AI provider in Settings → Providers.");
    }
    if (!key && provider !== "grok" && provider !== "device") return showToast("This provider needs an API key for chat.");
    if (!model) return showToast("Choose a model after connecting this provider.");

    draft = "";
    composer?.blur();
    flyingText = t;
    chatPhase = "launching";
    responding = true;
    expand();

    const messages = [...floatingMessages, { sender: "user", text: t, timestamp: "" }];
    floatingMessages = messages;

    await sleep(240);
    if (chatPhase === "launching") chatPhase = "skeleton";
    await sleep(160);

    try {
      const systemPrompt = chatSystemPrompt(app.settings.systemPrompt);
      const system = [{ role: "system", content: systemPrompt }];
      const result = await chatCompletion({
        threadId: floatingThreadId,
        messages: [
          ...system,
          ...messages.map((message) => ({
            role: message.sender === "user" ? "user" : "assistant",
            content: message.text,
          })),
        ],
        model,
        apiKey: key,
        endpoint,
        stream: true,
        systemPrompt,
        provider,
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
      if (!hovering && !composerHasFocus()) scheduleCollapse(320);
    }
  }

  async function finishOnboardingDemo() {
    if (!onboardingDemo) return;
    onboardingDemo = false;
    await disableNotchMode();
    await emit("onboarding-floating-demo-complete");
  }
</script>

<!-- One interactive stack only: no dual pointer-events layers fighting the input. -->
<div
  class="m-0 flex h-screen w-screen items-start justify-center overflow-hidden bg-transparent p-0 font-[system-ui,sans-serif] text-[#eeeeec] [-webkit-app-region:no-drag]"
  role="presentation"
  onmouseenter={onEnter}
  onmouseleave={onLeave}
  onpointerenter={onEnter}
  onpointerleave={onLeave}
>
  <div
    class="relative flex h-full w-full flex-col overflow-hidden bg-black [-webkit-app-region:no-drag] transition-[border-radius] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] {expanded ? 'rounded-b-[22px]' : 'rounded-b-[14px]'}"
  >
    {#if !expanded}
      <div class="flex h-full w-full items-center justify-start gap-2 px-4">
        <MaterialIcon name="auto_awesome" size={16} />
        <span class="h-1.5 w-1.5 shrink-0 rounded-full {(app.listening || dictating) ? 'bg-white shadow-[0_0_8px_rgba(255,255,255,0.45)]' : 'bg-[#3a3a35]'}"></span>
        <span class="text-[11px] font-semibold tracking-[0.04em] text-[#b5b3ad]">Omi</span>
        {#if app.listening || dictating}<span class="text-[9px] uppercase tracking-[0.06em] text-white">live</span>{/if}
      </div>
    {:else}
      <div class="flex h-full min-h-0 flex-col gap-2 px-3 pb-3 animate-[notchIn_220ms_cubic-bezier(0.22,1,0.36,1)]">
        {#if dictating}
          <div class="flex min-h-[28px] items-center gap-2 rounded-[10px] bg-white/[0.08] px-2.5 py-1.5 transition-all" aria-live="polite">
            <span class="h-1.5 w-1.5 shrink-0 animate-pulse rounded-full bg-white shadow-[0_0_8px_rgba(255,255,255,0.45)]"></span>
            <span class="min-w-0 flex-1 truncate text-[11px] leading-snug text-[#eeeeec]">{dictationPreview || "Listening…"}</span>
          </div>
        {/if}
        <div class="grid min-h-[42px] grid-cols-[1fr_minmax(120px,180px)_1fr] items-center">
          <div class="flex items-center gap-2">
            <MaterialIcon name="auto_awesome" size={16} />
            <span class="h-1.5 w-1.5 shrink-0 rounded-full {(app.listening || dictating) ? 'bg-white shadow-[0_0_8px_rgba(255,255,255,0.45)]' : 'bg-[#3a3a35]'}"></span>
            <span class="text-[11px] font-semibold tracking-[0.04em] text-[#b5b3ad]">Omi</span>
          </div>
          <div class="self-stretch rounded-b-[14px] bg-black" aria-hidden="true"></div>
          <div class="flex items-center justify-end gap-1">
            <button type="button" class="grid h-[26px] w-[26px] cursor-pointer place-items-center rounded-lg border-0 bg-white/10 text-[#b5b3ad] transition hover:-translate-y-px hover:bg-white/15 hover:text-[#eeeeec]" onclick={() => void openMain()} title="Open app">
              <MaterialIcon name="open_in_full" size={14} />
            </button>
            <button type="button" class="grid h-[26px] w-[26px] cursor-pointer place-items-center rounded-lg border-0 bg-white/10 text-[#b5b3ad] transition hover:-translate-y-px hover:bg-white/15 hover:text-[#eeeeec]" title={recording ? "Stop capture" : "Start capture"} onclick={() => void toggleCapture()}>
              <MaterialIcon name={recording ? "stop" : "mic"} size={14} />
            </button>
            <button type="button" class="grid h-[26px] w-[26px] cursor-pointer place-items-center rounded-lg border-0 bg-white/10 text-[#b5b3ad] transition hover:-translate-y-px hover:bg-white/15 hover:text-[#eeeeec]" title={app.listening ? "Stop listening" : "Start listening"} onclick={() => void toggleListening()}>
              <MaterialIcon name="hearing" size={14} />
            </button>
          </div>
        </div>

        <div class="relative min-h-0 flex-1 overflow-hidden">
          <div class="absolute inset-0 flex flex-col gap-1 overflow-hidden transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] {inChat ? 'pointer-events-none -translate-y-2 opacity-0' : 'translate-y-0 opacity-100'}">
            {#if morningBriefing}
              <button type="button" class="flex w-full shrink-0 cursor-pointer items-start gap-1.5 rounded-[10px] border-0 bg-white/[0.05] px-2 py-1.5 text-left text-[11px] text-[#eeeeec] transition hover:bg-white/10" onclick={() => void openMain()}>
                <MaterialIcon name="wb_sunny" size={13} />
                <span class="grid gap-px text-[#b5b3ad]"><strong class="text-[#eeeeec]">Morning briefing</strong>{morningBriefing.summary}</span>
              </button>
            {/if}
            {#if carouselCount > 0}
              <div class="relative flex min-h-0 flex-1 items-center overflow-hidden">
                <div class="flex h-full w-full transition-transform duration-500 ease-[cubic-bezier(0.22,1,0.36,1)]" style={`transform: translateX(-${carouselIdx * 100}%)`}>
                  {#each activity as item, i (item.id)}
                    <div class="flex h-full w-full shrink-0 snap-center flex-col justify-center px-1">
                      <div class="flex items-start gap-2 rounded-[12px] bg-white/[0.06] px-3 py-2.5">
                        <div class="mt-0.5 grid h-7 w-7 shrink-0 place-items-center rounded-lg bg-white/10">
                          <MaterialIcon name={item.kind === "appointment" ? "event" : item.kind === "task" ? "task_alt" : "psychology"} size={15} />
                        </div>
                        <div class="min-w-0 flex-1">
                          <div class="text-[12px] font-semibold leading-tight text-[#eeeeec]">{item.title}</div>
                          {#if item.body}
                            <div class="mt-0.5 text-[10px] leading-snug text-[#8a887f]">{item.body}</div>
                          {/if}
                          {#if item.when}
                            <div class="mt-1 text-[9px] uppercase tracking-[0.04em] text-[#6f6d66]">{item.when}</div>
                          {/if}
                        </div>
                      </div>
                    </div>
                  {/each}
                </div>
                {#if carouselCount > 1}
                  <button type="button" class="absolute left-0 top-1/2 grid h-5 w-5 -translate-y-1/2 cursor-pointer place-items-center rounded-full border-0 bg-white/10 text-[#b5b3ad] transition hover:bg-white/20 hover:text-white" onclick={carouselPrev} aria-label="Previous">
                    <MaterialIcon name="chevron_left" size={14} />
                  </button>
                  <button type="button" class="absolute right-0 top-1/2 grid h-5 w-5 -translate-y-1/2 cursor-pointer place-items-center rounded-full border-0 bg-white/10 text-[#b5b3ad] transition hover:bg-white/20 hover:text-white" onclick={carouselNext} aria-label="Next">
                    <MaterialIcon name="chevron_right" size={14} />
                  </button>
                  <div class="absolute bottom-0 left-1/2 flex -translate-x-1/2 gap-1">
                    {#each Array(carouselCount) as _, i}
                      <button type="button" class="h-1 rounded-full border-0 transition-all {i === carouselIdx ? 'w-3 bg-white/60' : 'w-1 bg-white/25'}" onclick={() => { carouselIdx = i; }} aria-label={`Go to card ${i + 1}`}></button>
                    {/each}
                  </div>
                {/if}
              </div>
            {:else}
              <div class="px-2 py-2 text-[11px] text-[#6f6d66]">Upcoming from memory appears here on hover.</div>
            {/if}
          </div>

          <div class="absolute inset-0 flex flex-col gap-2 overflow-hidden transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] {inChat ? 'translate-y-0 opacity-100' : 'pointer-events-none translate-y-3 opacity-0'}">
            {#if flyingText}
              <div class="ml-auto max-w-[82%] rounded-[12px] bg-white/10 px-2.5 py-1.5 text-[11px] leading-snug text-[#eeeeec] transition-transform duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] {chatPhase === 'launching' ? '-translate-y-2' : 'translate-y-0'}">
                {flyingText}
              </div>
            {/if}
            {#if chatPhase === "skeleton"}
              <div class="flex max-w-[88%] flex-col gap-1.5 rounded-[12px] bg-white/[0.05] px-2.5 py-2">
                <div class="h-2 w-[72%] animate-pulse rounded bg-white/15"></div>
                <div class="h-2 w-[54%] animate-pulse rounded bg-white/10"></div>
                <div class="h-2 w-[40%] animate-pulse rounded bg-white/10"></div>
              </div>
            {:else if chatPhase === "streaming" || latestAssistant}
              <div class="max-h-20 max-w-[92%] overflow-auto rounded-[12px] bg-white/[0.05] px-2.5 py-2 text-[11px] leading-snug whitespace-pre-wrap text-[#b5b3ad]">
                {latestAssistant || "…"}
              </div>
            {/if}
          </div>
        </div>

        <div class="relative z-20 flex items-center gap-1.5">
          <input
            bind:this={composer}
            bind:value={draft}
            placeholder="Ask Omi…"
            aria-label="Notch input"
            class="min-w-0 flex-1 rounded-[10px] border-0 bg-white/[0.07] px-3 py-2 text-xs text-[#eeeeec] outline-none transition placeholder:text-[#6f6d66] focus:bg-white/10 focus:shadow-[inset_0_0_0_1px_rgba(255,255,255,0.12)]"
            onpointerdown={(e) => e.stopPropagation()}
            onmousedown={(e) => e.stopPropagation()}
            onfocus={() => {
              clearLeave();
              expand();
            }}
            onblur={() => {
              if (!hovering && !busyOpen()) scheduleCollapse(180);
            }}
            onkeydown={(e) => {
              if (e.key === "Escape") {
                (e.currentTarget as HTMLInputElement).blur();
                if (!hovering) collapse(true);
              }
              if (e.key === "Enter") void sendQuick();
            }}
          />
          <button
            type="button"
            class="grid h-7 w-7 cursor-pointer place-items-center rounded-lg border-0 bg-white/10 text-[#b5b3ad] transition enabled:hover:-translate-y-px enabled:hover:bg-white/15 enabled:hover:text-[#eeeeec] disabled:cursor-default disabled:opacity-45"
            onclick={() => void sendQuick()}
            title="Send"
            disabled={responding}
          >
            <MaterialIcon name="arrow_upward" size={15} />
          </button>
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  @keyframes notchIn {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }
</style>
