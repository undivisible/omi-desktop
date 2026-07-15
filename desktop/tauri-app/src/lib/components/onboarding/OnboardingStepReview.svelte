<script lang="ts">
  import { app } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";

  let { finish }: { finish: () => Promise<void> } = $props();
</script>

<div class="flex flex-1 flex-col justify-center gap-4 px-10 pb-24">
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">Review your setup.</div>
  <p class="m-0 text-[var(--text-muted)] text-sm max-w-[560px]">You can change any of this later in Settings.</p>
  <div class="max-w-[560px] p-7 rounded-[28px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] flex flex-col gap-3">
    <div class="flex items-center gap-3"><MaterialIcon name="person" size={18} /><span>{app.settings.name || "Name not set"}</span></div>
    <div class="flex items-center gap-3"><MaterialIcon name="translate" size={18} /><span>{app.settings.languages.join(", ") || "Languages not set"}</span></div>
    <div class="flex items-center gap-3"><MaterialIcon name="auto_awesome" size={18} /><span>{app.settings.provider && app.settings.provider !== "skipped" ? `${app.settings.provider} connected` : "AI can be added later"}</span></div>
    <div class="flex items-center gap-3"><MaterialIcon name="mic" size={18} /><span>Microphone access granted</span></div>
    <button class="self-start inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer" onclick={() => void finish()}>Finish setup <MaterialIcon name="check" size={14} /></button>
  </div>
</div>
