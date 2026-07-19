<script lang="ts">
  import { onMount, tick } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { app, setThreadMessages, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import ProviderModelPicker from "$lib/components/ProviderModelPicker.svelte";
  import { connectedProviders } from "$lib/provider-models";
  import { chatProviderConfig, selectedChatModel } from "$lib/chat-provider";
  import { chatSystemPrompt } from "$lib/chat-system-prompt";
  import {
    chatCompletion,
    createChatThread,
    dictationStart,
    dictationStop,
    meetingStart,
    meetingStop,
    saveSettings,
  } from "$lib/tauri";

  let inputEl = $state<HTMLInputElement | undefined>();
  let query = $state("");
  let pickerOpen = $state(false);
  let pickerQuery = $state("");
  let pickerHighlighted = $state<{ provider: string; model: string } | null>(null);
  let micTimer: number | undefined;
  let micMode = $state<"idle" | "dictating" | "meeting">("idle");
  let micStartAt = 0;

  const activeProvider = $derived(app.settings.provider);
  const activeModel = $derived(
    selectedChatModel(activeProvider, app.settings.chatModel, app.providerKeys[activeProvider], app.providerModels),
  );
  const chatProviders = $derived(connectedProviders(app.settings, app.providerKeys));

  $effect(() => {
    if (app.floatingCommandBarOpen) {
      query = app.floatingCommandBarDraft;
      void tick().then(() => inputEl?.focus());
    } else {
      app.floatingCommandBarDraft = query;
    }
  });

  onMount(() => {
    let unlisten: (() => void) | undefined;
    void listen("show-floating-command-bar", () => {
      app.floatingCommandBarOpen = true;
    }).then((stop) => {
      unlisten = stop;
    });
    return () => unlisten?.();
  });

  function close() {
    app.floatingCommandBarDraft = query;
    app.floatingCommandBarOpen = false;
    pickerOpen = false;
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void send();
      return;
    }
    if (e.key === "Escape") {
      if (pickerOpen) {
        pickerOpen = false;
        return;
      }
      if (query) {
        query = "";
        return;
      }
      close();
    }
  }

  function onModelChange(provider: string, model: string) {
    app.settings.provider = provider;
    app.settings.chatModel = model;
    void saveSettings(app.settings);
  }

  function deepgramKey(): string {
    return (
      app.providerKeys.deepgram?.key?.trim() ||
      app.settings.providerKeys?.deepgram?.key?.trim() ||
      ""
    );
  }

  async function onMicDown(e: PointerEvent) {
    (e.currentTarget as HTMLButtonElement)?.setPointerCapture(e.pointerId);
    const key = deepgramKey();
    if (!key) {
      showToast("Add a Deepgram key in Settings → Providers.");
      return;
    }
    micStartAt = Date.now();
    micMode = "dictating";
    app.listening = true;
    try {
      await dictationStart(key, app.settings.vadGate, app.settings.audioDucking, false);
      micTimer = window.setTimeout(() => {
        if (micMode !== "dictating") return;
        void switchToMeeting(key);
      }, 2000);
    } catch (error) {
      micMode = "idle";
      app.listening = false;
      showToast(error instanceof Error ? error.message : "Could not start dictation");
    }
  }

  async function switchToMeeting(key: string) {
    if (micMode !== "dictating") return;
    try {
      await dictationStop(false);
    } catch {}
    micMode = "meeting";
    try {
      await meetingStart(key, "Floating command bar", app.settings.systemAudioCaptureMode, app.settings.vadGate);
    } catch (error) {
      micMode = "idle";
      app.listening = false;
      showToast(error instanceof Error ? error.message : "Could not start meeting");
    }
  }

  async function onMicUp() {
    if (micTimer) {
      clearTimeout(micTimer);
      micTimer = undefined;
    }
    const held = Date.now() - micStartAt;
    if (micMode === "dictating") {
      micMode = "idle";
      app.listening = false;
      try {
        const transcript = await dictationStop();
        if (transcript) {
          query = [query, transcript].filter(Boolean).join(" ");
          if (held < 2000) {
            void send();
          }
        }
      } catch (error) {
        showToast(error instanceof Error ? error.message : "Dictation failed");
      }
    } else if (micMode === "meeting") {
      micMode = "idle";
      app.listening = false;
      try {
        await meetingStop();
      } catch (error) {
        showToast(error instanceof Error ? error.message : "Could not stop meeting");
      }
    }
  }

  async function send() {
    const content = query.trim();
    if (!content || app.busy) return;
    pickerOpen = false;
    app.busy = true;
    app.floatingCommandBarOpen = false;

    const threadId = `t-${Date.now()}`;
    app.activeThreadId = threadId;
    app.chatMode = "chat";
    app.screen = "chat";

    try {
      const { provider, key, endpoint, model } = chatProviderConfig(
        app.settings,
        app.providerKeys,
        app.providerModels,
      );
      if (!connectedProviders(app.settings, app.providerKeys).includes(provider)) {
        throw new Error("Connect an AI provider in Settings → Providers.");
      }
      if (!key && provider !== "grok" && provider !== "device") {
        throw new Error("This provider needs an API key for chat.");
      }
      if (!model) throw new Error("Choose a model after connecting this provider.");

      await createChatThread(threadId, "New chat");
      app.threads = [
        {
          id: threadId,
          title: "New chat",
          preview: content.slice(0, 80),
          updatedAt: Date.now(),
          messages: [],
          embeds: [],
          pinned: false,
          projectId: null,
          isCompanion: false,
        },
        ...app.threads,
      ];

      const userMessage = { sender: "user", text: content, timestamp: "" };
      setThreadMessages(threadId, [userMessage]);

      const systemPrompt = chatSystemPrompt(app.settings.systemPrompt, app.settings);
      const result = await chatCompletion({
        threadId,
        messages: [
          { role: "system", content: systemPrompt },
          { role: "user", content: content },
        ],
        model,
        apiKey: key,
        endpoint,
        stream: false,
        engine: app.settings.engine ?? "direct",
        computerUse: app.settings.computerUseEnabled ?? false,
        systemPrompt,
        provider,
      });

      const current = app.threads.find((t) => t.id === threadId)?.messages || [userMessage];
      setThreadMessages(threadId, [
        ...current,
        { sender: "assistant", text: result.content, timestamp: "" },
      ]);

      const title = content.slice(0, 48);
      app.threads = app.threads.map((t) =>
        t.id === threadId ? { ...t, title, preview: content.slice(0, 80) } : t,
      );
      await createChatThread(threadId, title);

      app.floatingCommandBarDraft = "";
      query = "";
    } catch (error) {
      app.floatingCommandBarOpen = true;
      showToast(error instanceof Error ? error.message : "Chat failed");
    } finally {
      app.busy = false;
    }
  }
</script>

{#if app.floatingCommandBarOpen}
  <div class="fixed bottom-6 left-1/2 z-[100] w-[min(640px,calc(100vw-48px))] -translate-x-1/2">
    <div class="flex flex-col gap-2 rounded-[22px] bg-[var(--bg-elevated)] p-2 shadow-2xl ring-1 ring-[var(--border-subtle)]">
      <div class="flex items-center gap-2">
        <input
          bind:value={query}
          bind:this={inputEl}
          type="text"
          placeholder="Ask Omi anything…"
          class="m-0 min-w-0 flex-1 bg-transparent px-3 py-2 text-sm text-[var(--text)] outline-none placeholder:text-[var(--text-muted)]"
          onkeydown={onKeydown}
        />

        <button
          type="button"
          class="shrink-0 rounded-xl px-2.5 py-1.5 text-xs text-[var(--text-soft)] transition hover:bg-[var(--bg-hover)] {pickerOpen ? 'bg-[var(--bg-active)]' : 'bg-[var(--bg-element)]'}"
          onclick={() => (pickerOpen = !pickerOpen)}
          title={activeModel ? `${activeProvider} · ${activeModel}` : "Choose a model"}
        >
          <span class="max-w-[140px] truncate">
            {activeModel ? `${activeProvider} · ${activeModel}` : "Connect a provider"}
          </span>
        </button>

        <button
          type="button"
          class="grid h-9 w-9 shrink-0 cursor-pointer place-items-center rounded-xl border-0 transition {micMode === 'idle' ? 'bg-[var(--bg-element)] text-[var(--text-soft)] hover:bg-[var(--bg-hover)]' : 'bg-[var(--color-danger)] text-white'}"
          title={micMode === "idle" ? "Hold to record" : "Stop recording"}
          onpointerdown={onMicDown}
          onpointerup={onMicUp}
        >
          <MaterialIcon name={micMode === "idle" ? "mic" : "stop"} size={18} />
        </button>
      </div>

      {#if pickerOpen}
        <div class="rounded-xl bg-[var(--bg)] p-1 ring-1 ring-[var(--border-subtle)]">
          <ProviderModelPicker
            providers={chatProviders}
            credentials={app.providerKeys}
            discovered={app.providerModels}
            provider={activeProvider}
            model={activeModel}
            bind:open={pickerOpen}
            bind:query={pickerQuery}
            bind:highlighted={pickerHighlighted}
            onValueChange={onModelChange}
          />
        </div>
      {/if}
    </div>
  </div>
{/if}
