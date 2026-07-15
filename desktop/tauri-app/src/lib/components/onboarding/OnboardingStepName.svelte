<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  let {
    next, nameInput, setNameInput, nameSuggestions,
  }: {
    next: () => void;
    nameInput: string;
    setNameInput: (v: string) => void;
    nameSuggestions: string[];
  } = $props();
</script>
<div class="mx-auto flex h-full w-full flex-1 flex-col items-center justify-center gap-2.5 p-8 text-center">
  <div class="text-[clamp(32px,3.2vw,40px)]">Hi! I'm Omi!</div>
  <input class="mt-2 w-[min(720px,88vw)] border-0 bg-transparent p-0 text-center text-[clamp(40px,5.2vw,72px)] font-normal leading-snug text-[var(--text)] caret-[var(--text)] outline-none shadow-none placeholder:text-[var(--text-soft)] placeholder:opacity-55" value={nameInput} oninput={(event) => setNameInput(event.currentTarget.value)} onkeydown={(event) => { if (event.key === "Enter") { event.preventDefault(); event.stopPropagation(); next(); } }} placeholder="What's your name?" aria-label="Your name" />
  {#if nameSuggestions.length > 0}
    <div class="flex flex-wrap justify-center gap-2.5">
      {#each nameSuggestions as name (name)}
        <button type="button" class="inline-flex items-center gap-1.5 px-3 py-3 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-element)] text-[var(--text)] text-base cursor-pointer" onclick={() => setNameInput(name)}>{name}</button>
      {/each}
    </div>
  {/if}
</div>
<div class="absolute bottom-8 z-5 inline-flex items-center gap-2 text-sm text-[var(--text-muted)]" style="left: 50%; transform: translateX(-50%);">
  just press Enter <MaterialIcon name="keyboard_return" size={16} />
</div>
<div class="absolute right-9 bottom-8 z-5 flex gap-2.5 items-center">
  <button type="button" class="inline-flex items-center gap-2 rounded-full px-[18px] py-3 text-sm font-semibold cursor-pointer border border-[var(--border-subtle)] bg-[var(--bg-element)] text-[var(--text-soft)] hover:-translate-y-0.5 transition-transform" onclick={next}>Continue <MaterialIcon name="arrow_forward" size={16} /></button>
</div>
