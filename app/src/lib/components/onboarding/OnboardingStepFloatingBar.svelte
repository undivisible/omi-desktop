<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";

  let { start, skip }: { start: () => Promise<void>; skip: () => Promise<void> } = $props();
</script>

<div class="flex flex-1 flex-col justify-center gap-4 px-10 pb-24 floating-pane">
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">Ask Omi from anywhere.</div>
  <p class="m-0 text-[var(--text-muted)] text-sm max-w-[560px]">Open the Floating Bar and ask a real question. Omi keeps the answer in your chat history.</p>
  <div class="max-w-[560px] p-7 rounded-[28px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)]">
    <div class="flex items-center gap-3 mb-3">
      <div class="h-10 w-10 rounded-xl bg-[var(--bg-element)] flex items-center justify-center"><MaterialIcon name="chat" size={20} /></div>
      <div><div class="font-semibold">Floating Bar</div><div class="text-sm text-[var(--text-muted)]">Your quick, private chat surface</div></div>
    </div>
    <button class="inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer" onclick={() => void start()}>
      <MaterialIcon name="open_in_new" size={15} />Open Floating Bar
    </button>
  </div>
  <button class="self-start text-sm text-[var(--text-muted)] bg-transparent border-0 cursor-pointer px-0" onclick={() => void skip()}>Skip for now</button>
</div>
