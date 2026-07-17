<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { app } from "$lib/app.svelte";
  import { saveSettings } from "$lib/tauri";
  let { next, nameInput }: { next: () => void; nameInput: string } = $props();
  const langChips = ["English","Spanish","French","German","Chinese","Japanese","Korean","Portuguese","Russian","Italian"];
  let showOtherLang = $state(false);
  let customLang = $state("");
  let otherInputEl: HTMLInputElement | undefined = $state();
  function toggleLang(lang: string) {
    const set = new Set(app.settings.languages);
    if (set.has(lang)) set.delete(lang); else set.add(lang);
    app.settings.languages = [...set]; void saveSettings(app.settings);
  }
  function removeLang(lang: string) {
    app.settings.languages = app.settings.languages.filter((l) => l !== lang); void saveSettings(app.settings);
  }
  function openOther() { showOtherLang = true; customLang = ""; queueMicrotask(() => otherInputEl?.focus()); }
  function closeOther() { showOtherLang = false; customLang = ""; }
  function addCustomLang(raw?: string) {
    const val = (raw ?? customLang).trim(); if (!val) return;
    const set = new Set(app.settings.languages); set.add(val);
    app.settings.languages = [...set]; void saveSettings(app.settings); closeOther();
  }
</script>
<div class="mx-auto flex h-full w-[min(980px,100%)] flex-1 flex-col items-center justify-center gap-4 px-10 pb-24 text-center">
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">Hi {app.settings.name || nameInput}!</div>
  <div class="text-[var(--text)] text-[clamp(30px,3.2vw,40px)]">What languages do you speak?</div>
  <div class="flex flex-wrap justify-center gap-2.5">
    {#each langChips as lang (lang)}
      <button type="button" class="inline-flex items-center gap-1.5 px-3 py-3 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-element)] text-[var(--text)] text-lg cursor-pointer chip {app.settings.languages.includes(lang) ? '!border-[var(--border-focus)] !bg-[var(--bg-active)]' : ''}"
        onclick={() => toggleLang(lang)}>
        <span class="inline-flex w-0 overflow-hidden opacity-0 transition-[width,opacity] duration-150 chip-check {app.settings.languages.includes(lang) ? '!w-[14px] !opacity-100' : ''}"><MaterialIcon name="check" size={12} /></span>
        {lang}
      </button>
    {/each}
    {#each app.settings.languages.filter((l) => !langChips.includes(l)) as lang (lang)}
      <span class="inline-flex items-center gap-2 pr-2 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-element)] px-3 py-3">{lang}<button class="inline-flex items-center justify-center w-[22px] h-[22px] border-0 rounded-full bg-white/10 text-[var(--text-soft)] cursor-pointer" onclick={() => removeLang(lang)}><MaterialIcon name="close" size={12} /></button></span>
    {/each}
    {#if showOtherLang}
      <div class="relative inline-flex flex-col items-stretch min-w-[min(260px,70vw)]">
        <form class="inline-flex items-center gap-2 min-h-[48px] px-3 py-2 rounded-full border border-[var(--border-focus)] bg-[var(--bg-active)]" onsubmit={() => addCustomLang()}>
          <MaterialIcon name="language" size={14} />
          <input class="flex-1 min-w-[120px] border-0 outline-none bg-transparent text-[var(--text)] text-xl" bind:value={customLang} bind:this={otherInputEl} placeholder="Other language..." />
          <button type="button" class="inline-flex items-center justify-center w-[22px] h-[22px] border-0 rounded-full bg-white/10 text-[var(--text-soft)] cursor-pointer" onclick={closeOther}><MaterialIcon name="close" size={12} /></button>
        </form>
      </div>
    {:else}
      <button class="inline-flex items-center gap-2 px-3 py-3 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-element)] text-[var(--text-muted)] cursor-pointer gap-2" onclick={openOther}><MaterialIcon name="add" size={16} />Other</button>
    {/if}
  </div>
</div>
<div class="absolute right-9 bottom-8 z-5 flex gap-2.5">
  <button class="inline-flex items-center gap-2 rounded-full px-[18px] py-3 text-sm font-semibold cursor-pointer border border-[var(--border-subtle)] bg-[var(--bg-element)] text-[var(--text-soft)]" onclick={next}>Continue <MaterialIcon name="arrow_forward" size={16} /></button>
</div>
<style>
  .chip:hover { transform: translateY(-1px); border-color: var(--border); }
  .chip:active { transform: scale(0.98); }
</style>
