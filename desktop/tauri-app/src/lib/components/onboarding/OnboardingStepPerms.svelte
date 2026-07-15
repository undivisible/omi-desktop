<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { app, showToast } from "$lib/app.svelte";
  import { mobilePermissionsExplanation } from "$lib/onboarding-flow";
  import {
    openPermissionPane,
    requestPermissionPrompt,
    revealAppInFinder,
    type PermissionStatus,
  } from "$lib/tauri";

  let { next }: { next: () => void } = $props();

  const permLines: {
    key: keyof PermissionStatus;
    icon: string;
    softBefore: string;
    hard: string;
    softAfter: string;
  }[] = [
    {
      key: "microphone",
      icon: "mic",
      softBefore: "I would like to ",
      hard: "access your microphone",
      softAfter: " so we can talk.",
    },
    {
      key: "screen",
      icon: "desktop_windows",
      softBefore: "I would like to ",
      hard: "access your screen",
      softAfter: " to provide relevant information and learn about who you are.",
    },
    {
      key: "accessibility",
      icon: "accessibility_new",
      softBefore: "I would like to ",
      hard: "access accessibility functions",
      softAfter: " to provide relevant information and be able to act when you ask.",
    },
    {
      key: "files",
      icon: "folder",
      softBefore: "I would like to ",
      hard: "access your files",
      softAfter: " to learn about you and map your projects and files.",
    },
  ];

  let requesting = $state<keyof PermissionStatus | null>(null);
  let stalled = $state<keyof PermissionStatus | null>(null);
  let recoveryTimer: number | undefined;
  const activePermLines = $derived(app.mobile ? permLines.filter((line) => line.key === "microphone") : permLines);

  async function requestPerm(key: keyof PermissionStatus) {
    if (recoveryTimer) window.clearTimeout(recoveryTimer);
    stalled = null;
    requesting = key;
    try {
      const p = await requestPermissionPrompt(key);
      app.settings.permissions = p;
      if (!p[key]) {
        recoveryTimer = window.setTimeout(() => (stalled = key), 1500);
        showToast(app.mobile ? "Microphone permission was not granted" : "Permission was not granted");
      } else {
        showToast("Granted");
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Permission request failed");
      recoveryTimer = window.setTimeout(() => (stalled = key), 1500);
    } finally {
      requesting = null;
    }
  }

  async function openRecovery(key: keyof PermissionStatus) {
    try {
      const [finder, privacy] = await Promise.allSettled([
        revealAppInFinder(),
        openPermissionPane(key),
      ]);
      if (finder.status === "rejected" && privacy.status === "rejected") {
        throw finder.reason;
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Could not open Privacy settings");
    }
  }
</script>

<div class="flex flex-1 flex-col items-start justify-center gap-4 px-10 pb-24 text-left perm-pane" class:mobile={app.mobile}>
  <div class="max-w-[min(980px,88vw)] text-[clamp(32px,3.2vw,40px)] font-normal leading-snug">Before we start, I need a few permissions for the best experience.</div>
  {#if app.mobile}
    <p class="m-0 max-w-[min(980px,88vw)] text-sm text-[var(--text-muted)] mobile-perm-explainer">{mobilePermissionsExplanation}</p>
  {/if}
  <div class="flex flex-col items-start gap-3">
    {#each activePermLines as line (line.key)}
      {@const done = (app.settings.permissions as Record<string, boolean>)[line.key]}
      <div class="inline-flex items-center gap-2">
        <button type="button"
          class="border-0 bg-transparent text-[var(--text)] text-[clamp(17px,1.5vw,24px)] text-left inline-flex items-center gap-3 cursor-pointer py-2 disabled:opacity-70 perm"
          disabled={requesting === line.key} onclick={() => void requestPerm(line.key)}>
          <span class="w-[34px] h-[34px] rounded-[10px] grid place-items-center bg-[var(--bg-element)] border border-[var(--border-subtle)] text-[var(--text-soft)] shrink-0 perm-icon">
            <MaterialIcon name={done ? "check" : line.icon} size={18} />
          </span>
          {#if done}
            <span class="text-[var(--success)] done-text">{line.softBefore}{line.hard}{line.softAfter}</span>
            <span class="text-[var(--success)] inline-flex"><MaterialIcon name="check" size={16} /></span>
          {:else}
            <span><span class="text-[var(--text-muted)]">{line.softBefore}</span><span class="text-[var(--text)]">{line.hard}</span><span class="text-[var(--text-muted)]">{line.softAfter}</span></span>
            {#if requesting === line.key}<span class="h-3 w-12 animate-pulse rounded bg-[var(--bg-element)]" aria-busy="true" aria-label="Requesting permission"></span>{/if}
          {/if}
        </button>
        {#if !done && stalled === line.key}<button type="button" class="border border-[var(--border-subtle)] cursor-pointer text-[var(--text)] bg-[var(--bg-element)] inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-sm" onclick={() => void openRecovery(line.key)}><MaterialIcon name="link" size={14} />Open Privacy & Finder</button>{/if}
      </div>
    {/each}
  </div>
</div>
<div class="absolute right-9 bottom-8 z-5 flex gap-2.5 items-center skip-bar" class:mobile={app.mobile}>
  <button class="inline-flex items-center gap-2 rounded-full px-[18px] py-3 text-sm font-semibold cursor-pointer border border-[var(--border-subtle)] bg-[var(--bg-element)] text-[var(--text-soft)] hover:-translate-y-0.5 transition-[transform] duration-150" onclick={next}>Skip <MaterialIcon name="arrow_forward" size={16} /></button>
</div>

<style>
  .perm-pane.mobile {
    padding-left: 20px;
    padding-right: 20px;
    padding-bottom: 88px;
  }
  .mobile-perm-explainer {
    line-height: 1.5;
  }
  .skip-bar.mobile {
    right: 16px;
    bottom: 16px;
  }
</style>
