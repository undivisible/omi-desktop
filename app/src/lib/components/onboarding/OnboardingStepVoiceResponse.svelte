<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { app, showToast } from "$lib/app.svelte";
  import { recordingShortcut } from "$lib/recording-shortcut";
  import { chatProviderConfig } from "$lib/chat-provider";
  import { connectedProviders } from "$lib/provider-models";
  import { chatCompletion, saveSettings, startCapture, stopCapture, sttStart, sttStop, sttTranscript } from "$lib/tauri";

  let { next }: { next: () => Promise<void> } = $props();
  let status = $state<"ready" | "listening" | "responding" | "done" | "error">("ready");
  let transcript = $state("");
  let response = $state("");
  let error = $state("");
  let capturing = $state(false);
  let removeCapture: (() => void) | undefined;
  const shortcut = $derived(app.settings.recordShortcut || "⌘⇧R");

  function remapShortcut() {
    if (capturing || status === "listening" || status === "responding") return;
    capturing = true;
    const capture = (event: KeyboardEvent) => {
      event.preventDefault();
      const value = recordingShortcut(event);
      if (value === undefined) return;
      removeCapture?.();
      removeCapture = undefined;
      capturing = false;
      if (!value) return showToast("Use a modifier key with your shortcut");
      app.settings.recordShortcut = value;
      void saveSettings(app.settings)
        .then(() => showToast(`Recording shortcut set to ${value}`))
        .catch((cause) => showToast(cause instanceof Error ? cause.message : "Could not save shortcut"));
    };
    document.addEventListener("keydown", capture);
    removeCapture = () => document.removeEventListener("keydown", capture);
  }

  function configuration() {
    const deepgramKey = app.providerKeys.deepgram?.key || app.settings.providerKeys?.deepgram?.key || "";
    const provider = chatProviderConfig(app.settings, app.providerKeys, app.providerModels);
    if (!deepgramKey) throw new Error("Add a Deepgram key in Settings → Providers.");
    if (!connectedProviders(app.settings, app.providerKeys).includes(provider.provider)) throw new Error("Connect an AI provider in Settings → Providers.");
    if (!provider.key && provider.provider !== "grok" && provider.provider !== "device") throw new Error("This provider needs an API key for chat.");
    if (!provider.model) throw new Error("Choose a model after connecting this provider.");
    return { deepgramKey, provider };
  }

  async function begin() {
    if (status !== "ready" && status !== "done" && status !== "error") return;
    try {
      const { deepgramKey } = configuration();
      error = "";
      transcript = "";
      response = "";
      await startCapture();
      await sttStart(deepgramKey, app.settings.vadGate);
      status = "listening";
    } catch (cause) {
      try { await stopCapture(); } catch {}
      error = cause instanceof Error ? cause.message : "Voice demo could not start.";
      status = "error";
    }
  }

  async function finalTranscript() {
    for (let attempt = 0; attempt < 12; attempt += 1) {
      const value = (await sttTranscript()).trim();
      if (value) return value;
      await new Promise((resolve) => window.setTimeout(resolve, 250));
    }
    return "";
  }

  async function finish() {
    if (status !== "listening") return;
    status = "responding";
    try {
      await sttStop();
      await stopCapture();
      transcript = await finalTranscript();
      if (!transcript) throw new Error("No speech was recognized. Try again.");
      const { provider } = configuration();
      const result = await chatCompletion({
        threadId: "t-onboarding-voice",
        messages: [{ role: "user", content: transcript }],
        model: provider.model,
        apiKey: provider.key,
        endpoint: provider.endpoint,
        stream: true,
        provider: provider.provider,
      });
      response = result.content.trim();
      if (!response) throw new Error("Omi did not return a response. Try again.");
      window.speechSynthesis?.cancel();
      window.speechSynthesis?.speak(new SpeechSynthesisUtterance(response));
      status = "done";
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Voice demo could not finish.";
      status = "error";
    }
  }

  onMount(() => {
    app.onboardingVoiceDemo = true;
    let unlistenPressed: (() => void) | undefined;
    let unlistenReleased: (() => void) | undefined;
    void listen("record-shortcut-pressed", () => { void begin(); }).then((stop) => { unlistenPressed = stop; });
    void listen("record-shortcut-released", () => { void finish(); }).then((stop) => { unlistenReleased = stop; });
    return () => {
      app.onboardingVoiceDemo = false;
      window.speechSynthesis?.cancel();
      unlistenPressed?.();
      unlistenReleased?.();
      if (status === "listening") void sttStop().catch(() => undefined).finally(() => void stopCapture().catch(() => undefined));
    };
  });

  onDestroy(() => removeCapture?.());
</script>

<div class="flex flex-1 flex-col justify-center gap-4 px-10 pb-24 voice-pane">
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">Hold {shortcut} and ask Omi.</div>
  <p class="m-0 text-[var(--text-muted)] text-sm max-w-[560px]">Try asking: What should I focus on next?</p>
  <div class="max-w-[560px] p-7 rounded-[28px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] flex flex-col gap-4 items-start">
    <button type="button" class="keycap h-14 min-w-36 px-5 rounded-xl bg-[var(--bg-element)] flex items-center justify-center gap-2 font-semibold cursor-pointer disabled:cursor-default" class:active={status === "listening"} onclick={remapShortcut} disabled={capturing || status === "listening" || status === "responding"} aria-label="Change recording shortcut">
      <MaterialIcon name={status === "listening" ? "graphic_eq" : "keyboard_voice"} size={20} />{status === "listening" ? "Listening" : capturing ? "Press keys…" : shortcut}
    </button>
    <p class="m-0 text-sm text-[var(--text-muted)]">{status === "ready" ? "Click the keycap to change it, then hold it while you speak." : status === "listening" ? "Listening… release when you are done." : status === "responding" ? "Omi is responding…" : status === "done" ? "Omi responded." : error}</p>
    {#if transcript}<p class="m-0 text-sm">You: {transcript}</p>{/if}
    {#if response}<p class="m-0 text-sm">Omi: {response}</p>{/if}
    {#if status === "done"}<button class="inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer" onclick={() => void next()}>Continue <MaterialIcon name="chevron_right" size={15} /></button>{/if}
    {#if status === "error"}<button class="ghost sm" onclick={() => { status = "ready"; error = ""; }}>Try again</button>{/if}
  </div>
  <button class="self-start text-sm text-[var(--text-muted)] bg-transparent border-0 cursor-pointer px-0" onclick={() => void next()}>Skip for now</button>
</div>

<style>
  .keycap.active { background: var(--text); color: var(--bg); }
</style>
