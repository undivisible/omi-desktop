<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { app } from "$lib/app.svelte";

  let { next }: { next: () => Promise<void> } = $props();
  let detected = $state(false);
  const shortcut = $derived(app.settings.recordShortcut || "⌘⇧R");

  onMount(() => {
    let unlisten: (() => void) | undefined;
    void listen("record-shortcut", () => { detected = true; }).then((stop) => { unlisten = stop; });
    return () => unlisten?.();
  });
</script>

<div class="flex flex-col justify-center gap-4 px-10 pb-24 voice-pane">
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">Test your recording shortcut.</div>
  <p class="m-0 text-[var(--text-muted)] text-sm max-w-[560px]">Press {shortcut} from anywhere to start or stop listening.</p>
  <div class="max-w-[560px] p-7 rounded-[28px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] flex flex-col gap-4 items-start">
    <div class="keycap h-14 min-w-36 px-5 rounded-xl bg-[var(--bg-element)] flex items-center justify-center gap-2 font-semibold" class:detected>
      <MaterialIcon name={detected ? "check" : "keyboard_voice"} size={20} />{detected ? "Detected" : shortcut}
    </div>
    <p class="m-0 text-sm text-[var(--text-muted)]">{detected ? "Your shortcut is ready." : "Press it once to confirm it works."}</p>
    {#if detected}<button class="inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer" onclick={() => void next()}>Continue <MaterialIcon name="chevron_right" size={15} /></button>{/if}
  </div>
  <button class="self-start text-sm text-[var(--text-muted)] bg-transparent border-0 cursor-pointer px-0" onclick={() => void next()}>Skip for now</button>
</div>

<style>
  .keycap.detected { background: var(--text); color: var(--bg); }
</style>
