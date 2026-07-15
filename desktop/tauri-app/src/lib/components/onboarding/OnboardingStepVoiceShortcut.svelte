<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { app, showToast } from "$lib/app.svelte";
  import { saveSettings } from "$lib/tauri";

  let { next }: { next: () => Promise<void> } = $props();
  let detected = $state(false);
  let capturing = $state(false);
  const shortcut = $derived(app.settings.recordShortcut || "⌘⇧R");

  function remapShortcut() {
    if (capturing) return;
    capturing = true;
    const capture = (event: KeyboardEvent) => {
      event.preventDefault();
      if (["Meta", "Control", "Alt", "Shift"].includes(event.key)) return;
      document.removeEventListener("keydown", capture);
      const modifiers = [event.metaKey && "⌘", event.ctrlKey && "⌃", event.altKey && "⌥", event.shiftKey && "⇧"].filter(Boolean);
      if (!modifiers.length) {
        capturing = false;
        showToast("Use a modifier key with your shortcut");
        return;
      }
      app.settings.recordShortcut = [...modifiers, event.key === " " ? "Space" : event.key.length === 1 ? event.key.toUpperCase() : event.key].join("");
      capturing = false;
      void saveSettings(app.settings)
        .then(() => showToast(`Recording shortcut set to ${app.settings.recordShortcut}`))
        .catch((error) => showToast(error instanceof Error ? error.message : "Could not save shortcut"));
    };
    document.addEventListener("keydown", capture);
  }

  onMount(() => {
    let unlisten: (() => void) | undefined;
    void listen("record-shortcut", () => { detected = true; }).then((stop) => { unlisten = stop; });
    return () => unlisten?.();
  });
</script>

<div class="flex flex-col justify-center gap-4 px-10 pb-24 voice-pane">
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">Set your recording shortcut.</div>
  <p class="m-0 text-[var(--text-muted)] text-sm max-w-[560px]">This starts or stops listening. Click the keycap to change it, then press it once to test.</p>
  <div class="max-w-[560px] p-7 rounded-[28px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] flex flex-col gap-4 items-start">
    <button type="button" class="keycap h-14 min-w-36 px-5 rounded-xl bg-[var(--bg-element)] flex items-center justify-center gap-2 font-semibold cursor-pointer" class:detected onclick={remapShortcut} disabled={capturing} aria-label="Change recording shortcut">
      <MaterialIcon name={detected ? "check" : "keyboard_voice"} size={20} />{detected ? "Detected" : capturing ? "Press keys…" : shortcut}
    </button>
    <p class="m-0 text-sm text-[var(--text-muted)]">{detected ? "Your shortcut is ready." : "Press it once to confirm it works."}</p>
    {#if detected}<button class="inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer" onclick={() => void next()}>Continue <MaterialIcon name="chevron_right" size={15} /></button>{/if}
  </div>
  <button class="self-start text-sm text-[var(--text-muted)] bg-transparent border-0 cursor-pointer px-0" onclick={() => void next()}>Skip for now</button>
</div>

<style>
  .keycap.detected { background: var(--text); color: var(--bg); }
</style>
