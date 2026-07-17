<script lang="ts">
  import { onMount } from "svelte";
  import { fade } from "svelte/transition";
  import "../../app.css";
  import { app, showToast } from "$lib/app.svelte";
  import Toast from "$lib/components/Toast.svelte";
  import Onboarding from "$lib/components/Onboarding.svelte";
  import Workspace from "$lib/components/Workspace.svelte";
  import Notch from "$lib/components/Notch.svelte";
  import MeetingOverlay from "$lib/components/MeetingOverlay.svelte";
  import TrafficLights from "$lib/components/TrafficLights.svelte";
  import GlobalSearch from "$lib/components/GlobalSearch.svelte";
  import { listeningResumeKey } from "$lib/listening-resume";
  import { ownsRecordingShortcut, toggleListeningShortcut } from "$lib/listening-shortcut";
  import { getOAuthStatus, getSettings, listeningStart, listeningStop, restoreAuthSession, saveSettings, dictationStart, dictationStop, typeText } from "$lib/tauri";
  import { emit, listen } from "@tauri-apps/api/event";
  import { TooltipProvider } from "kumo-svelte";

  let mode = $state<"main" | "notch" | "meeting-overlay">("main");
  let ready = $state(false);
  let togglingRecordShortcut = $state(false);
  let holdingDictation = $state(false);
  let holdingAgent = $state(false);

  function deepgramKey() {
    return app.providerKeys.deepgram?.key?.trim() || app.settings.providerKeys?.deepgram?.key?.trim() || "";
  }

  async function startDictation() {
    const key = deepgramKey();
    if (!key) throw new Error("Add a Deepgram key in Settings → Providers.");
    holdingDictation = true;
    app.listening = true;
    await dictationStart(key, app.settings.vadGate, app.settings.audioDucking, app.settings.dictationContext);
  }

  async function stopDictationAndAct() {
    if (!holdingDictation) return;
    holdingDictation = false;
    app.listening = false;
    const transcript = await dictationStop();
    if (!transcript) return;
    const action = app.settings.dictationAction || "type";
    if (action === "copy") {
      await navigator.clipboard.writeText(transcript);
      showToast("Dictation copied");
    } else if (action === "type") {
      try {
        await typeText(transcript);
      } catch (error) {
        await navigator.clipboard.writeText(transcript);
        showToast(error instanceof Error ? error.message : "Could not type; copied instead");
      }
    }
  }

  async function startAgentDictation() {
    if (holdingAgent) return;
    const key = deepgramKey();
    if (!key) throw new Error("Add a Deepgram key in Settings → Providers.");
    holdingAgent = true;
    app.listening = true;
    await dictationStart(key, app.settings.vadGate, app.settings.audioDucking, app.settings.dictationContext);
  }

  async function stopAgentDictationAndSend() {
    if (!holdingAgent) return;
    holdingAgent = false;
    app.listening = false;
    const transcript = await dictationStop(false);
    if (!transcript) return;
    await emit("agent-message", transcript);
  }

  async function toggleRecordShortcut() {
    if (togglingRecordShortcut) return;
    togglingRecordShortcut = true;
    try {
      app.listening = await toggleListeningShortcut({
        listening: app.listening,
        apiKey: listeningResumeKey(app.settings),
        startListening: () => listeningStart(listeningResumeKey(app.settings), app.settings.systemAudioCaptureMode, app.settings.vadGate),
        stopListening: listeningStop,
      });
    } finally {
      togglingRecordShortcut = false;
    }
  }

  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && (e.key === "k" || e.key === "K")) {
        e.preventDefault();
        app.globalSearchOpen = !app.globalSearchOpen;
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  onMount(() => {
    let unlistenShortcut: (() => void) | undefined;
    let unlistenAgent: (() => void) | undefined;
    let unlistenNotch: (() => void) | undefined;
    let unlistenTray: (() => void)[] = [];
    void (async () => {
      let windowLabel = "main";
      try {
        const { getCurrentWindow } = await import("@tauri-apps/api/window");
        windowLabel = getCurrentWindow().label;
        mode = windowLabel === "notch" ? "notch" : windowLabel === "meeting-overlay" ? "meeting-overlay" : "main";
        if (mode === "notch") document.documentElement.classList.add("notch-window");
      } catch {
        mode = "main";
      }

      if (ownsRecordingShortcut(windowLabel)) {
        let unlistenPressed: (() => void) | undefined;
        let unlistenReleased: (() => void) | undefined;
        void listen("record-shortcut-pressed", () => {
          if (app.onboardingVoiceDemo) return;
          if ((app.settings.recordShortcutMode || "toggle") === "hold") {
            void startDictation().catch((error) => {
              holdingDictation = false;
              showToast(error instanceof Error ? error.message : "Could not start dictation.");
            });
          } else {
            void toggleRecordShortcut().catch((error) => {
              showToast(error instanceof Error ? error.message : "Could not toggle listening.");
            });
          }
        }).then((unlisten) => { unlistenPressed = unlisten; });
        void listen("record-shortcut-released", () => {
          if ((app.settings.recordShortcutMode || "toggle") === "hold") {
            void stopDictationAndAct().catch((error) => {
              showToast(error instanceof Error ? error.message : "Could not stop dictation.");
            });
          }
        }).then((unlisten) => { unlistenReleased = unlisten; });
        unlistenShortcut = () => { unlistenPressed?.(); unlistenReleased?.(); };
      }

      if (mode === "main") {
        let unlistenAgentPressed: (() => void) | undefined;
        let unlistenAgentReleased: (() => void) | undefined;
        void listen("agent-shortcut-pressed", () => {
          if (app.onboardingVoiceDemo) return;
          if ((app.settings.agentShortcutMode || "hold") === "hold") {
            if (holdingAgent) return;
            void startAgentDictation().catch((error) => {
              holdingAgent = false;
              showToast(error instanceof Error ? error.message : "Could not start dictation.");
            });
          } else if (holdingAgent) {
            void stopAgentDictationAndSend().catch((error) => {
              showToast(error instanceof Error ? error.message : "Could not stop dictation.");
            });
          } else {
            void startAgentDictation().catch((error) => {
              holdingAgent = false;
              showToast(error instanceof Error ? error.message : "Could not start dictation.");
            });
          }
        }).then((unlisten) => { unlistenAgentPressed = unlisten; });
        void listen("agent-shortcut-released", () => {
          if ((app.settings.agentShortcutMode || "hold") === "hold" && holdingAgent) {
            void stopAgentDictationAndSend().catch((error) => {
              showToast(error instanceof Error ? error.message : "Could not stop dictation.");
            });
          }
        }).then((unlisten) => { unlistenAgentReleased = unlisten; });
        unlistenAgent = () => { unlistenAgentPressed?.(); unlistenAgentReleased?.(); };
      }

      if (mode === "main") {
        void listen<boolean>("notch-mode-changed", ({ payload }) => {
          app.settings.notchMode = payload;
          void saveSettings(app.settings);
        }).then((unlisten) => unlistenNotch = unlisten);
        void listen<boolean>("tray-listening-changed", ({ payload }) => {
          app.listening = payload;
          app.settings.listeningEnabled = payload;
          void saveSettings(app.settings);
        }).then((unlisten) => unlistenTray.push(unlisten));
        void listen<string>("tray-action-error", ({ payload }) => {
          showToast(payload || "Tray action failed");
        }).then((unlisten) => unlistenTray.push(unlisten));
      }

      if (mode === "main") {
        try {
          const settings = await getSettings();
          const oauth = await getOAuthStatus().catch(() => undefined);
          settings.oauth = {
            ...settings.oauth,
            openai: oauth?.openai || "idle",
            grok: oauth?.grok || "idle",
            ...oauth,
          };
          if (!settings.provider && settings.oauth.grok === "connected") settings.provider = "grok";
          app.settings = settings;
          app.providerKeys = settings.providerKeys ?? {};
          const deepgramKey = listeningResumeKey(settings);
          if (deepgramKey && (settings.recordShortcutMode || "toggle") === "toggle") {
            try {
              await listeningStart(deepgramKey, settings.systemAudioCaptureMode, settings.vadGate);
              app.listening = true;
            } catch {
              app.listening = false;
              showToast("Could not resume listening.");
            }
          }
          app.onboarded = Boolean(settings.onboarded === true || (settings.onboarded === undefined && settings.name && settings.languages?.length)) && (!app.mobile || settings.aiConsentGiven === true);
          if (settings.scan) app.scan = settings.scan;
          void restoreAuthSession().then((session) => {
            if (session.phase === "recovery_required" && settings.firebaseEnabled) {
              showToast("Your cloud session expired. Reconnect it in Settings when needed.");
            }
          }).catch(() => {});
        } catch (err) {
          showToast(err instanceof Error ? err.message : "Could not load settings");
        }
      }
      ready = true;
    })();
    return () => {
      document.documentElement.classList.remove("notch-window");
      unlistenShortcut?.();
      unlistenAgent?.();
      unlistenNotch?.();
      for (const stop of unlistenTray) stop();
    };
  });
</script>

<TooltipProvider>
  {#if !ready}
    <div class="shell boot" role="status" aria-live="polite" aria-label="Loading Omi">
      <div class="boot-skeleton" aria-hidden="true"><span></span><span></span><span></span></div>
    </div>
  {:else if mode === "notch"}
    <Notch />
  {:else if mode === "meeting-overlay"}
    <MeetingOverlay />
  {:else}
    <div class="shell">
      {#if !app.mobile}<TrafficLights />{/if}
      <GlobalSearch />
      <div class="body">
        {#if !app.onboarded}
          <div class="fade-shell" in:fade={{ duration: 240 }}>
            <Onboarding />
          </div>
        {:else}
          <div class="fade-shell" in:fade={{ duration: 280 }}>
            <Workspace />
          </div>
        {/if}
      </div>
    </div>
  {/if}

  <Toast />
</TooltipProvider>

<style>
  :global(html),
  :global(body) {
    margin: 0;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--bg, #0f0f0f);
    color: var(--text, #fff);
    font-family: var(--font);
  }

  :global(*) {
    box-sizing: border-box;
  }

  :global(html.notch-window),
  :global(html.notch-window body),
  :global(html.meeting-overlay-window),
  :global(html.meeting-overlay-window body) {
    background: transparent;
  }

  .shell {
    width: 100vw;
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    overflow: hidden;
  }

  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .boot {
    align-items: center;
    justify-content: center;
  }
  .boot-skeleton {
    width: min(420px, 60vw);
    display: grid;
    gap: 12px;
  }
  .boot-skeleton span {
    height: 14px;
    border-radius: 4px;
    background: linear-gradient(90deg, var(--bg-secondary), var(--bg-tertiary), var(--bg-secondary));
    background-size: 200% 100%;
    animation: shimmer 1.2s ease-in-out infinite;
  }
  .boot-skeleton span:nth-child(2) { width: 76%; }
  .boot-skeleton span:nth-child(3) { width: 44%; }
  @keyframes shimmer { to { background-position: -200% 0; } }
  @media (prefers-reduced-motion: reduce) {
    .boot-skeleton span { animation: none; }
  }
  .fade-shell {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
</style>
