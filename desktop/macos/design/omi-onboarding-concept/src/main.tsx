import { For, Show, createEffect, createSignal, onCleanup } from "solid-js";
import { render } from "solid-js/web";
import omiLogo from "../../../../../app/src-tauri/assets/omi_app_icon.png";
import {
  advanceShakeProgress,
  allPermissionsGranted,
  isShakeReversal,
  moveStep,
  permissions,
  toggleLanguage,
  type Permission,
} from "./flow";
import "./index.css";

type BrowserSpeechRecognition = {
  continuous: boolean;
  interimResults: boolean;
  start: () => void;
  stop: () => void;
  onresult: ((event: BrowserSpeechRecognitionEvent) => void) | null;
  onend: (() => void) | null;
};

type BrowserSpeechRecognitionEvent = Event & {
  results: ArrayLike<{ isFinal: boolean; 0: { transcript: string } }>;
};

function PrimaryButton(props: {
  children: string;
  onClick: () => void;
  wide?: boolean;
  gradientHover?: boolean;
}) {
  return (
    <button
      class={`flex items-center justify-between bg-[#171716] text-left text-[#fffcec] shadow-[0_10px_28px_#0000002b] transition hover:-translate-y-px ${props.gradientHover ? "permission-cta" : "hover:bg-[#000354]"} ${props.wide ? "h-[76px] w-full rounded-[22px] p-2 pl-5 pr-[22px] text-[17px]" : "rounded-[14px] px-4 py-3 text-xs font-bold"}`}
      type="button"
      onClick={props.onClick}
    >
      {props.children}
      <span
        class={
          props.wide
            ? "grid size-[60px] place-items-center rounded-[15px] bg-[#fffcec] font-[Georgia,serif] text-[25px] text-[#171716]"
            : "ml-5"
        }
      >
        →
      </span>
    </button>
  );
}

function BackButton(props: { onClick: () => void }) {
  return (
    <button
      class="bg-transparent px-1 py-2 text-xs text-white/60 transition hover:text-white"
      type="button"
      onClick={props.onClick}
    >
      Back
    </button>
  );
}

function Home(props: { focus: string; name: string }) {
  const conversations = [
    "Desktop direction",
    "Website notes",
    "Friday planning",
  ];
  const prompts = [
    "Turn today’s notes into a plan",
    "What should I do next?",
    "What did I do last week in the terminal?",
    "Draft the desktop handoff",
  ];
  const tasks = () => [
    props.focus,
    "Send the desktop direction for review",
    "Reply to the two decisions waiting in email",
    "Block an hour for the backend handoff",
  ];
  const [showOpeningGradient, setShowOpeningGradient] = createSignal(true);
  const [sidebarOpen, setSidebarOpen] = createSignal(false);
  const [cursorPosition, setCursorPosition] = createSignal({ x: 640, y: 360 });
  const [voiceActive, setVoiceActive] = createSignal(false);
  const [homeShakeProgress, setHomeShakeProgress] = createSignal(0);
  const [promptIndex, setPromptIndex] = createSignal(0);
  const [coachStep, setCoachStep] = createSignal(0);
  const [completedTasks, setCompletedTasks] = createSignal(new Set<number>());
  const [chatText, setChatText] = createSignal("");
  const [chatTurn, setChatTurn] = createSignal("");
  const greeting = () => {
    const hour = new Date().getHours();
    if (hour < 5) return `Late night, ${props.name}`;
    if (hour < 12) return `Good morning, ${props.name}`;
    if (hour < 17) return `Good afternoon, ${props.name}`;
    if (hour < 22) return `Good evening, ${props.name}`;
    return `Late night, ${props.name}`;
  };
  let lastPointerX: number | undefined;
  let lastPointerDirection = 0;
  let lastPointerReversalAt = 0;
  const promptTimer = window.setInterval(
    () => setPromptIndex((index) => (index + 1) % prompts.length),
    3200,
  );
  const openingTimer = window.setTimeout(
    () => setShowOpeningGradient(false),
    1800,
  );
  onCleanup(() => {
    window.clearInterval(promptTimer);
    window.clearTimeout(openingTimer);
  });

  const trackHomePointer = (event: PointerEvent) => {
    const bounds = (event.currentTarget as HTMLElement).getBoundingClientRect();
    setCursorPosition({
      x: event.clientX - bounds.left,
      y: event.clientY - bounds.top,
    });
    if (lastPointerX === undefined) {
      lastPointerX = event.clientX;
      return;
    }
    const movement = event.clientX - lastPointerX;
    lastPointerX = event.clientX;
    if (Math.abs(movement) < 7) return;
    const direction = Math.sign(movement);
    const now = performance.now();
    if (
      isShakeReversal(
        lastPointerDirection,
        direction,
        now - lastPointerReversalAt,
        movement,
      )
    ) {
      const progress = advanceShakeProgress(homeShakeProgress(), movement);
      setHomeShakeProgress(progress);
      if (progress === 100) setVoiceActive(true);
      lastPointerReversalAt = now;
    } else if (direction !== lastPointerDirection) {
      lastPointerReversalAt = now;
    }
    lastPointerDirection = direction;
  };

  return (
    <div class="relative h-full overflow-hidden bg-[#f7f6f1] text-[#171716]">
      <button
        class="sidebar-edge-nub absolute left-0 top-1/2 z-50 grid h-12 w-7 -translate-y-1/2 place-items-center text-[#595750]"
        classList={{ open: sidebarOpen() }}
        type="button"
        aria-label={
          sidebarOpen() ? "Close conversations" : "Open conversations"
        }
        onClick={() => setSidebarOpen((open) => !open)}
        onPointerEnter={() => setSidebarOpen(true)}
      >
        <span aria-hidden="true">›</span>
      </button>
      <aside
        class="hub-sidebar absolute inset-y-0 left-0 z-40 w-[238px] border-r border-black/5 bg-[#efeee9]/88 px-3 pb-4 pt-20 backdrop-blur-2xl"
        classList={{ open: sidebarOpen() }}
        onPointerLeave={() => setSidebarOpen(false)}
      >
        <p class="mb-3 px-3 text-[10px] font-semibold uppercase tracking-[.13em] text-[#8d8980]">
          Conversations
        </p>
        <For each={conversations}>
          {(title, index) => (
            <button
              class={`block w-full rounded-[10px] px-3 py-2.5 text-left text-xs transition hover:bg-white/70 ${index() === 0 ? "bg-white/75 font-semibold" : "text-[#706e68]"}`}
              type="button"
            >
              {title}
            </button>
          )}
        </For>
      </aside>
      <main
        class="relative flex h-full items-center justify-center overflow-hidden px-10 py-12"
        onPointerMove={trackHomePointer}
      >
        <Show when={homeShakeProgress() > 0 && !voiceActive()}>
          <div
            class="hub-cursor-glow pointer-events-none absolute z-0"
            style={{
              left: `${cursorPosition().x}px`,
              top: `${cursorPosition().y}px`,
              opacity: `${0.08 + homeShakeProgress() * 0.0064}`,
              width: `${140 + homeShakeProgress() * 3.8}px`,
              height: `${140 + homeShakeProgress() * 3.8}px`,
            }}
            aria-hidden="true"
          />
        </Show>
        <Show when={showOpeningGradient()}>
          <div
            class="hub-opening-gradient absolute inset-0"
            aria-hidden="true"
          />
        </Show>
        <section class="relative z-10 w-full max-w-[680px]">
          <div class="tailored-reveal flex flex-col items-center">
            <img
              class="omi-orbit-mark size-12 object-contain brightness-0"
              src={omiLogo}
              alt=""
            />
            <h1 class="mt-4 text-[44px] font-medium tracking-[-.045em]">
              {greeting()}!
            </h1>
          </div>
          <div class="tailored-reveal tailored-reveal-todos mt-9">
            <p class="mb-3 text-[11px] font-semibold uppercase tracking-[.13em] text-[#8d8980]">
              What matters next
            </p>
            <For each={tasks()}>
              {(task, index) => (
                <button
                  class="flex w-full items-center gap-4 border-t border-black/10 py-4 text-left"
                  classList={{ "opacity-45": completedTasks().has(index()) }}
                  type="button"
                  onClick={() =>
                    setCompletedTasks((current) => {
                      const next = new Set(current);
                      if (next.has(index())) next.delete(index());
                      else next.add(index());
                      return next;
                    })
                  }
                >
                  <span class="grid size-4 place-items-center rounded-full border border-[#8d8980] text-[10px]">
                    {completedTasks().has(index()) ? "✓" : ""}
                  </span>
                  <span
                    class="flex-1 text-sm font-semibold"
                    classList={{
                      "line-through": completedTasks().has(index()),
                    }}
                  >
                    {task}
                  </span>
                </button>
              )}
            </For>
            <button
              class="flex w-full items-start gap-4 border-y border-black/10 py-4 text-left text-[#3139fb]"
              type="button"
            >
              <span class="mt-0.5 text-sm">↳</span>
              <span class="flex-1 text-xs leading-5">
                By the way, if you bring your own keys, Omi becomes free.
              </span>
            </button>
          </div>
          <form
            class="tailored-reveal tailored-reveal-chat mt-10 grid grid-cols-[1fr_38px] items-center gap-3 rounded-[20px] border border-black/10 bg-white px-5 py-4 shadow-[0_14px_44px_#0000000a]"
            onSubmit={(event) => {
              event.preventDefault();
              const message = chatText().trim();
              if (!message) return;
              setChatTurn(message);
              setChatText("");
            }}
          >
            <input
              class="min-w-0 border-0 bg-transparent text-[15px] outline-none placeholder:text-[#8d8980]"
              placeholder={prompts[promptIndex()]}
              value={chatText()}
              onInput={(event) => setChatText(event.currentTarget.value)}
            />
            <button
              class="size-[38px] rounded-full border-0 bg-[#171716] text-white"
              type="submit"
              aria-label="Send"
            >
              ↑
            </button>
          </form>
          <Show when={chatTurn()}>
            <div class="chat-demo mt-6">
              <p class="text-right text-sm font-medium text-[#5f5d57]">
                {chatTurn()}
              </p>
              <p class="mt-4 text-[15px] leading-6">
                I pulled the next steps into a short plan you can keep working
                from.
              </p>
              <button
                class="mt-4 flex w-full items-center gap-3 rounded-[16px] border border-black/10 bg-white/75 p-4 text-left transition hover:bg-white"
                type="button"
              >
                <span class="grid size-9 place-items-center rounded-[10px] bg-[#171716] text-xs text-white">
                  ↗
                </span>
                <span>
                  <strong class="block text-sm">Today’s plan</strong>
                  <small class="text-[#8d8980]">
                    4 tasks · editable artifact
                  </small>
                </span>
              </button>
            </div>
          </Show>
        </section>
        <Show when={coachStep() < 3}>
          <button
            class={`hub-coach pointer-events-auto absolute z-40 ${coachStep() === 0 ? "top-[27%]" : coachStep() === 1 ? "top-[49%]" : "bottom-[10%]"}`}
            type="button"
            onClick={() => setCoachStep((step) => step + 1)}
          >
            {coachStep() === 0
              ? "I’ll greet you with what matters now."
              : coachStep() === 1
                ? "These come from your real context and keep themselves current."
                : "Ask me here—or shake your cursor to speak."}
          </button>
        </Show>
        <Show when={voiceActive()}>
          <div class="hub-voice-edges pointer-events-none absolute inset-3 z-20 rounded-[42px]" />
          <section class="absolute inset-x-[16%] bottom-[10%] z-30 animate-[enter_.35s_ease_both]">
            <p class="text-[11px] font-semibold uppercase tracking-[.13em] text-[#8d8980]">
              Listening
            </p>
            <p class="mt-3 text-[25px] font-medium tracking-[-.025em] text-[#171716]">
              “What tasks do I have today?”
            </p>
            <p class="mt-4 max-w-[620px] text-[15px] leading-6 text-[#5f5d57]">
              Start with the desktop handoff. I’ve moved the two waiting replies
              behind it and kept an hour open for the backend integration.
            </p>
            <button
              class="mt-5 rounded-full border border-black/10 bg-white/70 px-4 py-2 text-xs font-semibold text-[#171716]"
              type="button"
              onClick={() => {
                setVoiceActive(false);
                setHomeShakeProgress(0);
              }}
            >
              Done
            </button>
          </section>
        </Show>
      </main>
    </div>
  );
}

function App() {
  const [step, setStep] = createSignal(0);
  const [scan, setScan] = createSignal(0);
  const [name, setName] = createSignal("Maya");
  const [editingName, setEditingName] = createSignal(false);
  const languageOptions = [
    "English",
    "Spanish",
    "French",
    "German",
    "Japanese",
    "Mandarin",
  ];
  const [languages, setLanguages] = createSignal<string[]>([
    "English",
    "Spanish",
  ]);
  const [editingLanguages, setEditingLanguages] = createSignal(false);
  const [refiningProfile, setRefiningProfile] = createSignal(false);
  const [profileNote, setProfileNote] = createSignal("");
  const [profileNotes, setProfileNotes] = createSignal<string[]>([]);
  const [focus, setFocus] = createSignal("Ship a clear direction");
  const [shakeProgress, setShakeProgress] = createSignal(0);
  const [shakeComplete, setShakeComplete] = createSignal(false);
  const [shakeCursor, setShakeCursor] = createSignal({ x: 0, y: 0 });
  const [microphoneLevel, setMicrophoneLevel] = createSignal(0);
  const [voiceTranscript, setVoiceTranscript] = createSignal("");
  const [voiceReply, setVoiceReply] = createSignal("");
  const [voiceSessionActive, setVoiceSessionActive] = createSignal(false);
  const [home, setHome] = createSignal(false);
  const [grantedPermissions, setGrantedPermissions] = createSignal(
    new Set<Permission>(),
  );
  const [requestingPermission, setRequestingPermission] =
    createSignal<Permission>();
  const permissionRows: Array<{
    key: Permission;
    copy: string;
  }> = [
    {
      key: "microphone",
      copy: "I would like to use your microphone so we can talk.",
    },
    {
      key: "screen_recording",
      copy: "I would like to see your screen so I can give relevant help.",
    },
    {
      key: "accessibility",
      copy: "I would like accessibility access so I can act when you ask.",
    },
    {
      key: "full_disk_access",
      copy: "I would like to read your files to understand your work.",
    },
  ];

  const requestPermission = (permission: Permission) => {
    if (requestingPermission() || grantedPermissions().has(permission)) return;
    setRequestingPermission(permission);
    window.setTimeout(() => {
      setGrantedPermissions((current) => {
        const next = new Set(current);
        next.add(permission);
        return next;
      });
      setRequestingPermission();
    }, 650);
  };

  createEffect(() => {
    if (step() !== 2) return;
    setScan(4);
    let finish: number | undefined;
    const timer = window.setInterval(() => {
      setScan((value) => {
        const next = Math.min(value + 4, 100);
        if (next === 100) {
          window.clearInterval(timer);
          finish = window.setTimeout(() => setStep(3), 1200);
        }
        return next;
      });
    }, 100);
    onCleanup(() => {
      window.clearInterval(timer);
      if (finish) window.clearTimeout(finish);
    });
  });

  createEffect(() => {
    if (step() !== 4 || shakeComplete()) return;
    let lastX: number | undefined;
    let lastDirection = 0;
    let lastReversalAt = 0;
    const trackShake = (event: PointerEvent) => {
      setShakeCursor({ x: event.clientX, y: event.clientY });
      if (lastX === undefined) {
        lastX = event.clientX;
        return;
      }
      const movement = event.clientX - lastX;
      lastX = event.clientX;
      if (Math.abs(movement) < 7) return;
      const direction = Math.sign(movement);
      const now = performance.now();
      if (
        isShakeReversal(
          lastDirection,
          direction,
          now - lastReversalAt,
          movement,
        )
      ) {
        setShakeProgress((current) => {
          const next = advanceShakeProgress(current, movement);
          if (next === 100) setShakeComplete(true);
          return next;
        });
        lastReversalAt = now;
      } else if (direction !== lastDirection) {
        lastReversalAt = now;
      }
      lastDirection = direction;
    };
    const decay = window.setInterval(
      () => setShakeProgress((current) => Math.max(0, current - 8)),
      120,
    );
    window.addEventListener("pointermove", trackShake);
    onCleanup(() => {
      window.removeEventListener("pointermove", trackShake);
      window.clearInterval(decay);
    });
  });

  createEffect(() => {
    if (home() || step() !== 4 || !shakeComplete() || !voiceSessionActive())
      return;
    let cancelled = false;
    let frame = 0;
    let stream: MediaStream | undefined;
    let audioContext: AudioContext | undefined;
    void navigator.mediaDevices
      .getUserMedia({ audio: true })
      .then((nextStream) => {
        if (cancelled) {
          nextStream.getTracks().forEach((track) => track.stop());
          return;
        }
        stream = nextStream;
        audioContext = new AudioContext();
        const analyser = audioContext.createAnalyser();
        analyser.fftSize = 256;
        audioContext.createMediaStreamSource(nextStream).connect(analyser);
        const samples = new Uint8Array(analyser.frequencyBinCount);
        const update = () => {
          analyser.getByteTimeDomainData(samples);
          const energy = samples.reduce((sum, sample) => {
            const normalized = (sample - 128) / 128;
            return sum + normalized * normalized;
          }, 0);
          setMicrophoneLevel(
            Math.min(1, Math.sqrt(energy / samples.length) * 5),
          );
          frame = window.requestAnimationFrame(update);
        };
        update();
      })
      .catch(() => setMicrophoneLevel(0));
    onCleanup(() => {
      cancelled = true;
      window.cancelAnimationFrame(frame);
      stream?.getTracks().forEach((track) => track.stop());
      void audioContext?.close();
      setMicrophoneLevel(0);
    });
  });

  createEffect(() => {
    if (home() || step() !== 4 || !shakeComplete()) return;
    const speechWindow = window as typeof window & {
      SpeechRecognition?: new () => BrowserSpeechRecognition;
      webkitSpeechRecognition?: new () => BrowserSpeechRecognition;
    };
    const SpeechRecognition =
      speechWindow.SpeechRecognition ?? speechWindow.webkitSpeechRecognition;
    if (!SpeechRecognition) return;
    const recognition = new SpeechRecognition();
    let transitionTimer = 0;
    recognition.continuous = false;
    recognition.interimResults = true;
    recognition.onend = () => setVoiceSessionActive(false);
    recognition.onresult = (event) => {
      const results = Array.from(event.results);
      const transcript = results
        .map((result) => result[0].transcript)
        .join(" ");
      setVoiceTranscript(transcript);
      if (!results.some((result) => result.isFinal)) return;
      setVoiceReply(
        "Start with the desktop handoff. I’ve kept the waiting replies behind it and protected time for the backend integration.",
      );
      transitionTimer = window.setTimeout(() => setHome(true), 2200);
    };
    setVoiceSessionActive(true);
    recognition.start();
    onCleanup(() => {
      recognition.stop();
      setVoiceSessionActive(false);
      window.clearTimeout(transitionTimer);
    });
  });

  const go = (direction: -1 | 1) => setStep(moveStep(step(), direction));

  return (
    <section
      class="onboarding-panel fixed inset-0 h-dvh w-screen overflow-hidden"
      aria-label="Omi onboarding concept"
    >
      <Show
        when={home()}
        fallback={
          <>
            <div class="center-blur absolute inset-0" aria-hidden="true" />
            <div
              class="onboarding-gradient absolute"
              data-step={step()}
              data-complete={scan() === 100}
              data-shake-complete={shakeComplete()}
              aria-hidden="true"
            />
            <main class="relative z-10 flex h-full px-[clamp(45px,8vw,114px)] py-[58px]">
              <Show when={step() === 4 && shakeProgress() > 0}>
                <div
                  class="shake-glow pointer-events-none fixed z-20"
                  classList={{ "shake-glow-complete": shakeComplete() }}
                  style={{
                    left: `${shakeCursor().x}px`,
                    top: `${shakeCursor().y}px`,
                    width: `${120 + (shakeProgress() / 100) * 360}px`,
                    height: `${120 + (shakeProgress() / 100) * 360}px`,
                    opacity: (shakeProgress() / 100) * 0.84,
                    filter: `blur(${28 - (shakeProgress() / 100) * 12}px)`,
                    transform: `translate(-50%, -50%) scale(${0.7 + (shakeProgress() / 100) * 0.3})`,
                  }}
                  aria-hidden="true"
                />
              </Show>
              <Show when={step() === 0}>
                <>
                  <section class="mx-auto w-[min(820px,88%)] self-center text-center animate-[enter_.35s_ease_both]">
                    <h1 class="m-0 text-[clamp(36px,4vw,46px)] font-medium leading-[1.08] tracking-[-.045em] text-[#fffcec]">
                      Hi, I’m Omi. I’m a <strong>second brain</strong> you can{" "}
                      <em>actually trust</em>—built to{" "}
                      <strong>surface what’s important</strong> in your life and
                      help you <strong>get things done.</strong>
                    </h1>
                    <button
                      class="mx-auto mt-10 block rounded-full bg-[#fffcec] px-8 py-4 text-[16px] font-semibold text-[#171716] transition hover:scale-[1.02] hover:bg-white"
                      type="button"
                      onClick={() => go(1)}
                    >
                      Hi Omi!
                    </button>
                  </section>
                </>
              </Show>
              <Show when={step() === 1}>
                <section class="mx-auto w-[min(620px,88%)] self-center animate-[enter_.35s_ease_both]">
                  <h1 class="m-0 text-center text-[38px] font-medium leading-[1.08] tracking-[-.04em] text-[#fffcec]">
                    Before I begin
                  </h1>
                  <div class="mt-8 divide-y divide-white/15 border-y border-white/15">
                    <For each={permissionRows}>
                      {(permission) => {
                        const granted = () =>
                          grantedPermissions().has(permission.key);
                        const requesting = () =>
                          requestingPermission() === permission.key;
                        return (
                          <button
                            class="permission-row"
                            classList={{ granted: granted() }}
                            type="button"
                            disabled={Boolean(requestingPermission())}
                            onClick={() => requestPermission(permission.key)}
                          >
                            <span class="permission-status">
                              {granted() ? "✓" : ""}
                            </span>
                            <span class="flex-1">{permission.copy}</span>
                            <span class="ml-auto text-xs text-white/45">
                              {requesting()
                                ? "Waiting for macOS…"
                                : granted()
                                  ? "Granted"
                                  : "Open"}
                            </span>
                          </button>
                        );
                      }}
                    </For>
                  </div>
                  <div class="mt-7 flex items-center justify-center gap-4">
                    <div class="absolute left-[clamp(45px,8vw,114px)]">
                      <BackButton onClick={() => go(-1)} />
                    </div>
                    <button
                      class="permission-cta h-14 min-w-56 rounded-full bg-[#171716] px-8 text-center text-[15px] font-semibold text-white shadow-[0_10px_28px_#0000002b] transition enabled:hover:-translate-y-px disabled:cursor-not-allowed disabled:opacity-35"
                      type="button"
                      disabled={!allPermissionsGranted(grantedPermissions())}
                      onClick={() => go(1)}
                    >
                      Okay, let’s go!
                    </button>
                  </div>
                </section>
                <p class="absolute bottom-5 left-1/2 m-0 w-max -translate-x-1/2 text-[11px] text-white/45">
                  Omi is open source and private by design. You choose what I
                  can read.
                </p>
              </Show>
              <Show when={step() === 2}>
                <section class="mx-auto self-center text-center [text-shadow:0_1px_18px_#00000080] animate-[enter_.35s_ease_both]">
                  <h1 class="m-0 text-[30px] font-medium tracking-[-.035em] text-[#fffcec]">
                    Give me a second…
                  </h1>
                </section>
              </Show>
              <Show when={step() === 3}>
                <section
                  class={`text-center ${refiningProfile() ? "absolute bottom-[118px] left-[12%] right-[12%] top-[52px] flex flex-col justify-center" : "mx-auto w-[min(780px,76%)] self-center animate-[enter_.35s_ease_both]"}`}
                >
                  <h1 class="m-0 text-[42px] font-medium leading-[1.08] tracking-[-.04em]">
                    Here’s what I noticed.
                  </h1>
                  <p
                    class={`mx-auto mt-7 max-w-[760px] leading-[1.55] text-[#d0cec6] ${refiningProfile() ? "max-h-full overflow-y-auto px-2 text-[21px]" : "text-[24px]"}`}
                  >
                    I think you’re{" "}
                    <Show
                      when={editingName()}
                      fallback={
                        <button
                          class="rounded-md bg-[#3139fb] px-1.5 py-0.5 text-[#fffcec]"
                          type="button"
                          onClick={() => setEditingName(true)}
                        >
                          {name()}
                        </button>
                      }
                    >
                      <input
                        class="w-28 border-b border-[#96c4ff] bg-transparent px-1 text-center text-[#fffcec] outline-none"
                        value={name()}
                        onInput={(event) => setName(event.currentTarget.value)}
                        onBlur={() => setEditingName(false)}
                        autofocus
                      />
                    </Show>
                    . You speak{" "}
                    <Show
                      when={editingLanguages()}
                      fallback={
                        <button
                          class="rounded-md bg-[#3139fb] px-1.5 py-0.5 text-[#fffcec]"
                          type="button"
                          onClick={() => setEditingLanguages(true)}
                        >
                          {languages().join(" and ")}
                        </button>
                      }
                    >
                      <span class="relative inline-block align-middle">
                        <button
                          class="rounded-md bg-[#3139fb] px-2 py-0.5 text-[#fffcec]"
                          type="button"
                          aria-haspopup="listbox"
                          aria-expanded="true"
                          onClick={() => setEditingLanguages(false)}
                        >
                          {languages().join(" and ")}
                        </button>
                        <span
                          class="absolute left-1/2 top-[calc(100%+8px)] z-20 grid w-52 -translate-x-1/2 gap-1 rounded-[14px] border border-white/15 bg-[#171716]/95 p-2 text-left text-sm shadow-2xl backdrop-blur-xl"
                          role="listbox"
                          aria-label="Languages"
                          aria-multiselectable="true"
                        >
                          <For each={languageOptions}>
                            {(language) => (
                              <label class="flex cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 text-white/80 hover:bg-white/10 hover:text-white">
                                <input
                                  class="accent-[#3139fb]"
                                  type="checkbox"
                                  checked={languages().includes(language)}
                                  onChange={() =>
                                    setLanguages((current) =>
                                      toggleLanguage(current, language),
                                    )
                                  }
                                />
                                {language}
                              </label>
                            )}
                          </For>
                        </span>
                      </span>
                    </Show>
                    . You keep several systems in motion, then make one concrete
                    decision that unblocks the rest. Right now, a reviewable
                    desktop direction matters before changing the public site
                    <Show when={profileNotes().length} keyed>
                      {(revision) => (
                        <span class="profile-iteration">
                          . You also want me to remember:{" "}
                          {profileNotes()[revision - 1]}
                        </span>
                      )}
                    </Show>
                    .
                  </p>
                  <Show when={!refiningProfile()}>
                    <div class="mt-9 flex items-center justify-center gap-4">
                      <BackButton onClick={() => go(-1)} />
                      <div class="group relative h-14 w-[430px] overflow-hidden rounded-[16px] bg-[#171716] text-left text-sm shadow-[0_10px_28px_#0000002b]">
                        <div class="pointer-events-none absolute inset-0 flex items-center justify-between px-5 transition duration-300 group-hover:opacity-0 group-focus-within:opacity-0">
                          <span>Keep this profile</span>
                          <span>→</span>
                        </div>
                        <div class="pointer-events-none absolute inset-0 grid grid-cols-2 opacity-0 transition duration-300 group-hover:pointer-events-auto group-hover:opacity-100 group-focus-within:pointer-events-auto group-focus-within:opacity-100">
                          <button
                            class="border-r border-white/15 px-5 text-left hover:bg-white/10"
                            type="button"
                            onClick={() => go(1)}
                          >
                            Continue with Google
                          </button>
                          <button
                            class="px-5 text-left hover:bg-white/10"
                            type="button"
                            onClick={() => go(1)}
                          >
                            Continue with Apple
                          </button>
                        </div>
                      </div>
                    </div>
                    <button
                      class="mt-4 text-xs text-white/55 hover:text-white"
                      type="button"
                      onClick={() => setRefiningProfile(true)}
                    >
                      Let’s edit this a little more
                    </button>
                  </Show>
                  <Show when={refiningProfile()}>
                    <form
                      class="fixed bottom-7 left-1/2 z-30 grid w-[min(720px,72%)] -translate-x-1/2 grid-cols-[1fr_42px_auto] items-center gap-2 animate-[enter_.35s_ease_both]"
                      onSubmit={(event) => {
                        event.preventDefault();
                        const note = profileNote().trim();
                        if (!note) return;
                        setProfileNotes((current) => [...current, note]);
                        setProfileNote("");
                      }}
                    >
                      <input
                        class="h-12 min-w-0 border-b border-white/25 bg-transparent px-1 text-sm text-white outline-none placeholder:text-white/35 focus:border-white/60"
                        placeholder="Tell me what I missed"
                        value={profileNote()}
                        onInput={(event) =>
                          setProfileNote(event.currentTarget.value)
                        }
                        autofocus
                      />
                      <button
                        class="grid size-[42px] place-items-center rounded-full bg-white text-black"
                        type="submit"
                        aria-label="Send"
                      >
                        ↑
                      </button>
                      <button
                        class="h-12 rounded-full border border-white/15 px-5 text-sm font-semibold text-white transition hover:bg-white hover:text-black"
                        type="button"
                        onClick={() => setRefiningProfile(false)}
                      >
                        All done
                      </button>
                    </form>
                  </Show>
                </section>
              </Show>
              <Show when={step() === 4}>
                <section class="relative mx-auto w-[min(700px,70%)] self-center text-center animate-[enter_.35s_ease_both]">
                  <Show
                    when={shakeComplete()}
                    fallback={
                      <>
                        <div class="cursor-cue mx-auto mb-6 text-[34px] text-[#96c4ff]">
                          ↔
                        </div>
                        <h1 class="m-0 text-[42px] font-medium leading-[1.08] tracking-[-.04em]">
                          Shake your cursor to reach me.
                        </h1>
                        <p class="mt-5 text-sm text-white/45">
                          {Math.round(shakeProgress())}%
                        </p>
                      </>
                    }
                  >
                    <h1 class="m-0 text-[42px] font-medium leading-[1.08] tracking-[-.04em]">
                      I’m listening.
                    </h1>
                    <div class="voice-waveform mx-auto mt-7" aria-hidden="true">
                      <For each={[0, 1, 2, 3, 4]}>
                        {(bar) => (
                          <span
                            style={{
                              height: `${6 + microphoneLevel() * 32 * [0.55, 0.8, 1, 0.8, 0.55][bar]}px`,
                            }}
                          />
                        )}
                      </For>
                    </div>
                    <Show
                      when={voiceTranscript()}
                      fallback={
                        <>
                          <p class="mx-auto mt-6 max-w-[520px] text-[20px] font-medium leading-7 text-white/85">
                            Say: “What tasks do I have today?”
                          </p>
                          <p class="mx-auto mt-3 max-w-[430px] text-[13px] leading-5 text-white/45">
                            Pause when you’re done and I’ll reply.
                          </p>
                        </>
                      }
                    >
                      <div class="voice-conversation mx-auto mt-7 max-w-[560px] text-left">
                        <p class="text-[20px] font-medium leading-7 text-white/90">
                          “{voiceTranscript()}”
                        </p>
                        <Show when={voiceReply()}>
                          <p class="mt-5 text-[15px] leading-6 text-white/60">
                            {voiceReply()}
                          </p>
                        </Show>
                      </div>
                    </Show>
                    <button
                      class="mt-6 text-xs font-medium text-white/45 transition hover:text-white/80"
                      type="button"
                      onClick={() => setHome(true)}
                    >
                      Skip
                    </button>
                  </Show>
                </section>
              </Show>
            </main>
          </>
        }
      >
        <Home focus={focus()} name={name()} />
      </Show>
    </section>
  );
}

render(() => <App />, document.querySelector("#root")!);
