<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { app } from "$lib/app.svelte";
  let { next, finish, displayNames, runScan, mobile }: { next: () => void; finish: () => Promise<void>; displayNames: string[]; runScan: () => Promise<void>; mobile: boolean; } = $props();
</script>
<div class="flex flex-col justify-center gap-4 px-10 pb-24 scanpane">
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">Start building your profile.</div>
  <p class="m-0 text-[var(--text-muted)] text-sm max-w-[560px]">{mobile ? "Capture meeting notes, tasks, and memories from your phone." : "Omi scans projects and recent files."}</p>
  {#if !mobile && displayNames.length}<p class="m-0 text-[var(--text-muted)] text-sm">Displays: {displayNames.join(" · ")}</p>{/if}
  <div class="max-w-[560px] p-7 rounded-[28px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)]">
    <div class="h-2 rounded-full bg-[var(--bg-element)] overflow-hidden mb-3"><div class="h-full bg-[linear-gradient(90deg,var(--accent),var(--accent-dim))] transition-[width] duration-500" style="width:{mobile || app.scan ? 100 : app.scanning ? 55 : 12}%"></div></div>
    <div class="text-lg font-semibold mb-2">
      {#if mobile}Ready for notes.{:else if app.scanning}Scanning...{:else if app.scan}{app.scan.status}{:else}Ready to scan.{/if}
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
      <button class="self-start inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer disabled:opacity-55" disabled={app.scanning} onclick={() => void runScan()}><MaterialIcon name="search" size={15} />{app.scanning ? "Scanning..." : "Scan workspace"}</button>
    {/if}
  </div>
</div>
