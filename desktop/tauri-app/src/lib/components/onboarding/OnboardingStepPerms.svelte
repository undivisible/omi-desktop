<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { app, showToast } from "$lib/app.svelte";
  import {
    makeSettingsDragAlias,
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
  let dragHint = $state("");
  const activePermLines = $derived(app.mobile ? permLines.filter((line) => line.key === "microphone") : permLines);

  async function requestPerm(key: keyof PermissionStatus) {
    requesting = key;
    try {
      const p = await requestPermissionPrompt(key);
      app.settings.permissions = p;
      if (!p[key]) {
        showToast(app.mobile ? "Microphone permission was not granted" : "If no dialog appeared, use drag shortcut into Settings");
      } else {
        showToast("Granted");
      }
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Permission request failed");
      try {
        await openPermissionPane(key);
      } catch {
        /* */
      }
    } finally {
      requesting = null;
    }
  }

  async function dragIntoSettings() {
    try {
      const sc = await makeSettingsDragAlias();
      dragHint = sc.path;
      showToast(`Finder ready — drag “${sc.name}” into the list`);
    } catch (err) {
      try {
        const sc = await revealAppInFinder();
        dragHint = sc.path;
        showToast("App revealed in Finder — drag into Privacy settings");
      } catch {
        showToast(err instanceof Error ? err.message : "Could not prepare drag shortcut");
      }
    }
  }
</script>

<div class="flex flex-col items-center justify-center gap-4 px-10 pb-24">
  <div class="max-w-[min(980px,88vw)] text-center text-[clamp(32px,3.2vw,40px)] font-normal leading-snug">Before we start, I need a few permissions for the best experience.</div>
  <div class="flex flex-col items-center gap-3">
    {#each activePermLines as line (line.key)}
      {@const done = (app.settings.permissions as Record<string, boolean>)[line.key]}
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
          {#if requesting === line.key}<span class="text-[var(--warn)] text-sm">waiting...</span>{/if}
        {/if}
      </button>
    {/each}
  </div>
  {#if !app.mobile}<div class="max-w-[640px] p-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-element)]">
    <div class="inline-flex items-center gap-2 font-semibold text-sm"><MaterialIcon name="drive_file_move" size={16} /><span>Permission stuck? Drag the app into System Settings</span></div>
    <p class="m-0 text-[var(--text-muted)] text-sm leading-relaxed mt-1.5">macOS Full Disk Access needs the app in the allow list.</p>
    <div class="flex flex-wrap gap-2 mt-2.5">
      <button class="border border-[var(--border-subtle)] cursor-pointer text-[var(--text)] bg-[var(--bg-element)] inline-flex items-center gap-2 rounded-lg px-3 py-2 text-sm" onclick={() => void dragIntoSettings()}><MaterialIcon name="folder" size={15} />Reveal app</button>
      <button class="border border-[var(--border-subtle)] cursor-pointer text-[var(--text)] bg-[var(--bg-element)] inline-flex items-center gap-2 rounded-lg px-3 py-2 text-sm" onclick={() => void openPermissionPane("files")}><MaterialIcon name="link" size={15} />Open Privacy</button>
    </div>
    {#if dragHint}<div class="inline-flex items-center gap-1.5 text-xs text-[var(--text-muted)] mt-2"><MaterialIcon name="content_copy" size={13} />{dragHint}</div>{/if}
  </div>{/if}
</div>
<div class="absolute right-9 bottom-8 z-5 flex gap-2.5 items-center">
  <button class="inline-flex items-center gap-2 rounded-full px-[18px] py-3 text-sm font-semibold cursor-pointer border border-[var(--border-subtle)] bg-[var(--bg-element)] text-[var(--text-soft)] hover:-translate-y-0.5 transition-[transform] duration-150" onclick={next}>Skip <MaterialIcon name="arrow_forward" size={16} /></button>
</div>
