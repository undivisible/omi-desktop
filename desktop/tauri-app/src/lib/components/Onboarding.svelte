<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { emit, listen } from "@tauri-apps/api/event";
  import { fade, fly, slide } from "svelte/transition";
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import OnboardingStepAccount from "./onboarding/OnboardingStepAccount.svelte";
  import OnboardingStepPerms from "./onboarding/OnboardingStepPerms.svelte";
  import OnboardingStepName from "./onboarding/OnboardingStepName.svelte";
  import OnboardingStepLanguages from "./onboarding/OnboardingStepLanguages.svelte";
  import OnboardingStepAi from "./onboarding/OnboardingStepAi.svelte";
  import OnboardingStepScan from "./onboarding/OnboardingStepScan.svelte";
  import OnboardingStepGoal from "./onboarding/OnboardingStepGoal.svelte";
  import OnboardingStepConsent from "./onboarding/OnboardingStepConsent.svelte";
  import OnboardingStepAcquisition from "./onboarding/OnboardingStepAcquisition.svelte";
  import OnboardingStepReview from "./onboarding/OnboardingStepReview.svelte";
  import OnboardingStepKnowledgeGraph from "./onboarding/OnboardingStepKnowledgeGraph.svelte";
  import OnboardingStepNotifications from "./onboarding/OnboardingStepNotifications.svelte";
  import OnboardingStepDevice from "./onboarding/OnboardingStepDevice.svelte";
  import OnboardingStepVoiceProfile from "./onboarding/OnboardingStepVoiceProfile.svelte";
  import OnboardingStepFloatingBar from "./onboarding/OnboardingStepFloatingBar.svelte";
  import OnboardingStepVoiceShortcut from "./onboarding/OnboardingStepVoiceShortcut.svelte";
  import OnboardingStepVoiceResponse from "./onboarding/OnboardingStepVoiceResponse.svelte";
  import { canAdvanceOnboarding, canGoBackOnboarding, desktopOnboardingSteps, mobileOnboardingSteps, onboardingDisplayName } from "$lib/onboarding-flow";
  import { embeddingProviderConfig } from "$lib/embedding-provider";
  import type { MemoryEdge, MemoryNode } from "$lib/tauri";

  import {
    getPermissionStatus,
    getLocalProfile,
    getMemoryGraph,
    getUsername,
    enableNotchMode,
    saveSettings,
    indexWorkspaceEmbeddings,
    indexFiles,
    scanFiles,
  } from "$lib/tauri";

  const langChips = [
    "English",
    "Spanish",
    "French",
    "German",
    "Portuguese",
    "Japanese",
    "Italian",
    "Dutch",
  ];
  const otherLangOptions = [
    "Cantonese",
    "Chinese",
    "Chinese (Simplified)",
    "Chinese (Traditional)",
    "Korean",
    "Hindi",
    "Arabic",
    "Russian",
    "Turkish",
    "Polish",
    "Swedish",
    "Vietnamese",
    "Thai",
    "Danish",
    "Finnish",
    "Norwegian",
    "Czech",
    "Greek",
    "Hebrew",
    "Indonesian",
    "Ukrainian",
    "Malay",
    "Filipino",
    "Bengali",
    "Tamil",
    "Urdu",
    "Persian",
  ];
  let nameInput = $state("");
  let nameSuggestions = $state<string[]>([]);
  let displayNames = $state<string[]>([]);
  let systemLangHints = $state<string[]>([]);
  let customLang = $state("");
  let showOtherLang = $state(false);
  let otherInputEl: HTMLInputElement | undefined = $state();
  let permPoll: number | undefined;
  let refreshingPerms = false;
  let graphNodes = $state<MemoryNode[]>([]);
  let graphEdges = $state<MemoryEdge[]>([]);
  let unlistenFloatingDemo: (() => void) | undefined;
  const flowStep = $derived(app.step - 1);

  async function refreshPerms() {
    if (refreshingPerms) return;
    refreshingPerms = true;
    try {
      app.settings.permissions = await getPermissionStatus(app.settings.permissions);
    } catch {
      /* browser */
    } finally {
      refreshingPerms = false;
    }
  }

  onMount(() => {
    void listen("onboarding-floating-demo-complete", () => {
      if (!app.mobile && flowStep === 5) app.step = 7;
    }).then((stop) => { unlistenFloatingDemo = stop; });
    void (async () => {
      await refreshPerms();
      // keep input empty — names only as suggestion chips from local profile
      nameInput = onboardingDisplayName(app.settings.name);
      try {
        const profile = await getLocalProfile(!app.mobile);
        nameSuggestions = profile.name_suggestions ?? [];
        if (profile.language_suggestions?.length) {
          // put found languages into selected pills (main chips or custom), not as text hints
          systemLangHints = [];
          if (app.settings.languages.length === 0) {
            app.settings.languages = [...profile.language_suggestions];
          }
        }
        if (profile.scan) {
          app.scan = profile.scan;
          app.settings.scan = profile.scan;
        }
        if (profile.display_names?.length) {
          displayNames = profile.display_names;
        }
      } catch {
        try {
          const u = (await getUsername()).trim();
          nameSuggestions = u && u.toLowerCase() !== "user" ? [u] : [];
        } catch {
          nameSuggestions = [];
        }
      }
      const prior = (app.settings.name || "").trim();
      if (prior && !nameSuggestions.some((s) => s.toLowerCase() === prior.toLowerCase())) {
        nameSuggestions = [...nameSuggestions, prior];
      }
      if (app.mobile && app.settings.onboarded && !app.settings.aiConsentGiven) app.step = 2;
    })();
    permPoll = window.setInterval(() => {
      if (flowStep === 0) void refreshPerms();
    }, 5000);
  });

  onDestroy(() => {
    if (permPoll) clearInterval(permPoll);
    unlistenFloatingDemo?.();
  });

  function toggleLang(lang: string) {
    const set = new Set(app.settings.languages);
    if (set.has(lang)) set.delete(lang);
    else set.add(lang);
    app.settings.languages = [...set];
    void saveSettings(app.settings);
  }

  function removeLang(lang: string) {
    app.settings.languages = app.settings.languages.filter((l) => l !== lang);
    void saveSettings(app.settings);
  }

  function openOther() {
    showOtherLang = true;
    customLang = "";
    queueMicrotask(() => otherInputEl?.focus());
  }

  function closeOther() {
    showOtherLang = false;
    customLang = "";
  }

  function addCustomLang(raw?: string) {
    const v = (raw ?? customLang).trim();
    if (!v) return;
    if (!app.settings.languages.includes(v) && !langChips.includes(v)) {
      app.settings.languages = [...app.settings.languages, v];
    } else if (langChips.includes(v) && !app.settings.languages.includes(v)) {
      app.settings.languages = [...app.settings.languages, v];
    }
    customLang = "";
    showOtherLang = false;
    void saveSettings(app.settings);
  }

  function onOtherKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      e.stopPropagation();
      addCustomLang();
    } else if (e.key === "Escape") {
      e.preventDefault();
      closeOther();
    }
  }

  const customLangs = $derived(app.settings.languages.filter((l) => !langChips.includes(l)));
  // dropdown = catalog + any not-yet-selected extras, never dump selected system langs as free text
  const otherChoices = $derived(
    [...new Set([...otherLangOptions, ...systemLangHints])].filter(
      (l) => !app.settings.languages.includes(l) && !langChips.includes(l),
    ),
  );

  const allPermsGranted = $derived(
    app.mobile
      ? app.settings.permissions.microphone
      : app.settings.permissions.microphone &&
          app.settings.permissions.screen &&
          app.settings.permissions.accessibility &&
          app.settings.permissions.files,
  );

  $effect(() => {
    if (!app.mobile && flowStep === 4 && !app.scan && !app.scanning) {
      void runScan();
    }
  });

  $effect(() => {
    if (flowStep === 0 && allPermsGranted) {
      const t = setTimeout(() => {
        if (flowStep === 0 && allPermsGranted) app.step = 2;
      }, 450);
      return () => clearTimeout(t);
    }
  });

  async function finish() {
    // ensure profile + keys land in settings.json
    app.busy = true;
    try {
      app.settings.name = onboardingDisplayName(nameInput) || app.settings.name;
      app.settings.scan = app.scan;
      app.settings.onboarded = true;
      await saveSettings(app.settings);
      app.onboarded = true;
      showToast("You're in");
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Save failed");
    } finally {
      app.busy = false;
    }
  }

  function skipAi() {
    app.settings.provider = app.settings.provider || "skipped";
    app.step = app.mobile ? 7 : 5;
    showToast("Skipped AI setup — add a provider anytime");
  }

  function continueAi() {
    if (!app.settings.provider || app.settings.provider === "skipped") {
      const connected = Object.entries(app.settings.oauth || {}).find(([, s]) => s === "connected");
      if (connected) app.settings.provider = connected[0];
      else {
        const saved = Object.entries(app.settings.providerKeys ?? {}).find(([, v]) => v?.key?.trim());
        if (saved) app.settings.provider = saved[0];
      }
    }
    app.step = app.mobile ? 7 : 5;
  }

  async function confirmName() {
    if (!canAdvanceOnboarding(1, nameInput, app.settings.languages)) {
      return showToast("Pick a name");
    }
    app.settings.name = onboardingDisplayName(nameInput);
    try {
      await saveSettings(app.settings);
      app.step = app.mobile ? 4 : 3;
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Save failed");
    }
  }

  async function confirmLanguages() {
    if (!canAdvanceOnboarding(2, nameInput, app.settings.languages)) {
      return showToast("Pick at least one language");
    }
    try {
      await saveSettings(app.settings);
      app.step = app.mobile ? 5 : 4;
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Save failed");
    }
  }

  async function next() {
    if (flowStep === 0) {
      app.step = 2;
      return;
    }
    if (flowStep === (app.mobile ? 2 : 1)) {
      await confirmName();
      return;
    }
    if (flowStep === (app.mobile ? 3 : 2)) {
      await confirmLanguages();
      return;
    }
    if (flowStep === (app.mobile ? 5 : 3)) {
      continueAi();
      return;
    }
    if (flowStep === (app.mobile ? 6 : 4)) {
      if (app.mobile) {
        try {
          [graphNodes, graphEdges] = await getMemoryGraph(app.settings.authToken);
        } catch {
          graphNodes = [];
          graphEdges = [];
        }
        app.step = 8;
      }
      else app.step = 6;
      return;
    }
    if (!app.mobile && flowStep === 5) { app.step = 7; return; }
    if (!app.mobile && flowStep === 6) { app.step = 8; return; }
    if (!app.mobile && flowStep === 7) { app.step = 9; return; }
    if (flowStep === 7) {
      app.step = 9;
      return;
    }
    if (flowStep === 8) {
      app.step = 10;
      return;
    }
    if (flowStep === 9) {
      if (!app.mobile) await finish();
      else app.step = 11;
      return;
    }
    if (flowStep === 10) await finish();
  }

  function previous() {
    if (canGoBackOnboarding(app.step)) app.step -= 1;
  }

  async function acceptConsent() {
    app.settings.aiConsentGiven = true;
    await saveSettings(app.settings);
    if (app.settings.onboarded) app.onboarded = true;
    else app.step = 3;
  }

  async function saveAcquisitionSource(source: string) {
    app.settings.acquisitionSource = source;
    await saveSettings(app.settings);
    app.step = 6;
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey && !(e.target instanceof HTMLTextAreaElement) && !(app.mobile && flowStep === 8) && !(!app.mobile && flowStep === 5)) {
      e.preventDefault();
      void next();
    }
  }

  async function runScan() {
    if (app.mobile) return;
    app.scanning = true;
    try {
      const snap = await scanFiles();
      app.scan = snap;
      app.settings.scan = snap;
      const indexedFiles = await indexFiles();
      showToast(`${snap.file_count} files mapped · ${indexedFiles} readable files added to memory`);
      const embedding = embeddingProviderConfig(app.settings, app.providerKeys);
      const result = await indexWorkspaceEmbeddings(
        embedding.provider,
        embedding.apiKey,
        embedding.endpoint,
        embedding.model,
      );
      showToast(result.status);
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Scan failed");
    } finally {
      app.scanning = false;
    }
  }

  async function startFloatingBarDemo() {
    try {
      await enableNotchMode();
      await emit("onboarding-floating-demo-start");
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Could not open the floating bar");
    }
  }

  const steps = $derived(app.mobile ? mobileOnboardingSteps : desktopOnboardingSteps);
  const canGoBack = $derived(canGoBackOnboarding(app.step));
</script>

<svelte:window onkeydown={onKey} />

<div class="screen" class:mobile={app.mobile}>
  {#if canGoBack}
    <button class="back" class:mobile={app.mobile} onclick={previous}><MaterialIcon name="arrow_back" size={16} />Back</button>
  {/if}
  <div class="progress" class:mobile={app.mobile}>
    {#each steps as s, i (s.label)}
      <div class="pip" class:on={app.step === i} class:done={app.step > i}>
        <MaterialIcon name={app.step > i ? "check" : s.icon} size={13} />
        <span class="l">{s.label}</span>
      </div>
    {/each}
  </div>

  <div class="step-pane" in:fade={{ duration: 200 }}>
    {#key app.step}
      {#if app.step === 0}
        <OnboardingStepAccount next={() => { app.step = 1; }} />
      {:else if flowStep === 0}
        <OnboardingStepPerms {next} />
      {:else if app.mobile && flowStep === 1}
        <OnboardingStepConsent agree={acceptConsent} />
      {:else if flowStep === (app.mobile ? 2 : 1)}
        <OnboardingStepName
          next={() => void confirmName()}
          {nameInput}
          setNameInput={(v) => { nameInput = v; }}
          {nameSuggestions}
        />
      {:else if flowStep === (app.mobile ? 3 : 2)}
        <OnboardingStepLanguages
          next={() => void confirmLanguages()}
          {nameInput}
        />
      {:else if app.mobile && flowStep === 4}
        <OnboardingStepAcquisition submit={saveAcquisitionSource} />
      {:else if flowStep === (app.mobile ? 5 : 3)}
        <OnboardingStepAi next={continueAi} skip={skipAi} />
      {:else if app.mobile && flowStep === 7}
        <OnboardingStepKnowledgeGraph nodes={graphNodes} edges={graphEdges} next={() => { app.step = 9; }} />
      {:else if app.mobile && flowStep === 8}
        <OnboardingStepGoal next={() => { app.step = 10; }} />
      {:else if app.mobile && flowStep === 9}
        <OnboardingStepNotifications next={() => { app.step = 11; }} />
      {:else if app.mobile && flowStep === 10}
        <OnboardingStepReview {finish} />
      {:else if !app.mobile && flowStep === 5}
        <OnboardingStepFloatingBar start={startFloatingBarDemo} skip={next} />
      {:else if !app.mobile && flowStep === 6}
        <OnboardingStepVoiceShortcut next={next} />
      {:else if !app.mobile && flowStep === 7}
        <OnboardingStepVoiceResponse next={next} />
      {:else if !app.mobile && flowStep === 8}
        <OnboardingStepVoiceProfile next={next} />
      {:else if !app.mobile && flowStep === 9}
        <OnboardingStepDevice next={next} />
      {:else}
        <OnboardingStepScan next={next} finish={next} {displayNames} {runScan} mobile={app.mobile} />
      {/if}
    {/key}
  </div>
</div>


<style>
  .step-pane {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    position: relative;
  }
  .step-pane :global(> *) {
    flex: 1 1 0%;
    min-height: 0;
  }
  .screen {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    position: relative;
    color: var(--text);
    font-family: var(--font);
    background: var(--bg);
  }
  .progress {
    box-sizing: border-box;
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    width: 100%;
    gap: 8px;
    padding: 16px 28px 0;
  }
  .back {
    position: absolute;
    top: 16px;
    left: 20px;
    z-index: 1;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 7px 10px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-pill);
    color: var(--text-soft);
    background: var(--bg-element);
    cursor: pointer;
    font: inherit;
    font-size: 12px;
  }
  .pip {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 6px 10px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border-subtle);
    color: var(--text-muted);
    font-size: 12px;
    transition:
      border-color var(--dur-med) var(--ease-soft),
      background var(--dur-med) var(--ease-soft),
      color var(--dur-med) var(--ease-soft),
      transform var(--dur-fast) var(--ease-out),
      opacity var(--dur-med) var(--ease-soft);
  }
  .pip.on {
    color: var(--text);
    border-color: var(--border-focus);
    background: var(--accent-dim);
  }
  .pip.done {
    color: var(--success);
  }
  .progress.mobile {
    padding: 12px 12px 0;
    gap: 6px;
  }
  .progress.mobile .pip {
    padding: 5px 8px;
    font-size: 11px;
    gap: 5px;
  }
  .progress.mobile .pip .l {
    max-width: 9ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .back.mobile {
    top: 10px;
    left: 12px;
    padding: 6px 9px;
  }
  .screen.mobile .step-pane :global(.px-10) {
    padding-left: 20px;
    padding-right: 20px;
  }
  .screen.mobile .step-pane :global(.pb-24) {
    padding-bottom: 88px;
  }
  .screen.mobile .step-pane :global(.p-7) {
    padding: 18px;
  }
</style>
