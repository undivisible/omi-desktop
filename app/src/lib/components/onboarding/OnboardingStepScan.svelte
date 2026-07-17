<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { app } from "$lib/app.svelte";
  let { next, finish, displayNames, runScan, mobile }: { next: () => void; finish: () => Promise<void>; displayNames: string[]; runScan: () => Promise<void>; mobile: boolean; } = $props();
</script>
<div class="flex h-full flex-1 flex-col items-center justify-center gap-4 px-10 pb-24 text-center scanpane">
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">Start building your profile.</div>
  <p class="m-0 max-w-[560px] text-sm text-[var(--text-muted)]">{mobile ? "Capture meeting notes, tasks, and memories from your phone." : "Omi scans projects and recent files."}</p>
  {#if !mobile && displayNames.length}<p class="m-0 text-[var(--text-muted)] text-sm">Displays: {displayNames.join(" · ")}</p>{/if}
  <div class="w-full max-w-[560px] rounded-[28px] border border-[var(--border-subtle)] bg-[var(--bg-elevated)] p-7 text-left">
    <div class="h-2 rounded-full bg-[var(--bg-element)] overflow-hidden mb-3"><div class="h-full bg-[linear-gradient(90deg,var(--accent),var(--accent-dim))] transition-[width] duration-500" style="width:{mobile || app.scan ? 100 : app.scanning ? 55 : 12}%"></div></div>
    <div class="text-lg font-semibold mb-2">
      {#if mobile}Ready for notes.{:else if app.scanning}<span class="scan-skeleton" aria-label="Scanning workspace" aria-busy="true"></span>{:else if app.scan}{app.scan.status}{:else}Ready to scan.{/if}
    </div>
    {#if mobile}
      <div class="text-[var(--text-muted)] text-sm mb-2.5">Your notes are stored locally and ready for cloud sync when you connect it.</div>
      <button class="self-start inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer" onclick={next}>Continue <MaterialIcon name="chevron_right" size={14} /></button>
    {:else if app.scan}
      <div class="text-[var(--text-muted)] text-sm mb-2.5">{app.scan.file_count.toLocaleString()} files indexed</div>
      {#if app.scan.project_names.length}<div class="flex flex-wrap gap-2 mb-3.5">{#each app.scan.project_names.slice(0,8) as p (p)}<span class="px-2.5 py-1.5 rounded-full bg-[var(--bg-element)] border border-[var(--border-subtle)] text-xs">{p}</span>{/each}</div>{/if}
      {#if app.scan.technologies.length}<div class="flex flex-wrap gap-2 mb-3.5">{#each app.scan.technologies as t (t)}<span class="px-2.5 py-1.5 rounded-full bg-[var(--accent-dim)] border border-[var(--border-focus)] text-xs text-[var(--accent)]">{t}</span>{/each}</div>{/if}
      <button class="self-start inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer" onclick={() => void finish()}>Continue <MaterialIcon name="chevron_right" size={14} /></button>
    {:else}
      <button class="self-start inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer disabled:opacity-55" disabled={app.scanning} onclick={() => void runScan()}><MaterialIcon name="search" size={15} />{#if app.scanning}<span class="button-skeleton" aria-label="Scanning workspace" aria-busy="true"></span>{:else}Scan workspace{/if}</button>
    {/if}
  </div>
</div>

<style>
  .scan-skeleton, .button-skeleton { display:inline-block; width:100px; height:14px; border-radius:999px; background:var(--bg-element); animation:scan-pulse 1.2s ease-in-out infinite alternate; }
  .button-skeleton { width:76px; height:12px; background:color-mix(in srgb, var(--bg) 22%, transparent); }
  @keyframes scan-pulse { to { opacity:.45; } }
</style>
