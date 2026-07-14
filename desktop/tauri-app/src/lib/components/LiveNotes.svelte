<script lang="ts">
  import { listLiveNotes, createLiveNote, deleteLiveNote, searchLiveNotes } from "$lib/tauri";
  import MaterialIcon from "./MaterialIcon.svelte";

  let notes = $state<{ id: number; text: string; source: string; created_at: string }[]>([]);
  let draft = $state("");
  let searchQuery = $state("");
  let searching = $state(false);
  let saving = $state(false);

  async function load() {
    if (searchQuery.trim()) {
      searching = true;
      notes = await searchLiveNotes(searchQuery.trim(), 100);
      searching = false;
    } else {
      notes = await listLiveNotes(100);
    }
  }

  async function add() {
    const text = draft.trim();
    if (!text || saving) return;
    saving = true;
    draft = "";
    await createLiveNote(text, "manual");
    await load();
    saving = false;
  }

  async function remove(id: number) {
    notes = notes.filter((n) => n.id !== id);
    await deleteLiveNote(id);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void add();
    }
  }

  $effect(() => { void load(); });
</script>

<div class="flex h-full min-h-0 flex-col gap-1.5">
  <div class="flex items-center gap-1.5">
    <div class="flex flex-1 items-center gap-1.5 rounded-md bg-[var(--bg-element)] px-2 py-1.5">
      <MaterialIcon name="search" size={14} />
      <input class="min-w-0 flex-1 border-0 bg-transparent text-xs text-[var(--text)] outline-none placeholder:text-[var(--text-muted)]" type="text" placeholder="Search notes…" bind:value={searchQuery} oninput={() => void load()} />
    </div>
    <button type="button" class="inline-flex h-[26px] w-[26px] items-center justify-center rounded border-0 bg-transparent text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text)]" onclick={() => void load()} aria-label="Refresh">
      <MaterialIcon name="refresh" size={14} />
    </button>
  </div>

  <div class="flex min-h-0 flex-1 flex-col gap-1 overflow-auto">
    {#if searching}
      <p class="p-6 text-center text-xs text-[var(--text-muted)]">Searching…</p>
    {:else if notes.length === 0}
      <p class="p-6 text-center text-xs text-[var(--text-muted)]">No live notes yet.</p>
    {:else}
      {#each notes as note (note.id)}
        <div class="rounded-md bg-[var(--bg-element)] px-2.5 py-2">
          <div class="whitespace-pre-wrap break-words text-[13px] leading-[1.4] text-[var(--text)]">{note.text}</div>
          <div class="mt-1 flex items-center gap-2 text-[10px] text-[var(--text-muted)]">
            <span class="rounded-sm bg-[var(--bg-hover)] px-1.5 py-0.5">{note.source}</span>
            <span>{new Date(note.created_at).toLocaleString()}</span>
            <button type="button" class="ml-auto inline-flex h-[18px] w-[18px] items-center justify-center rounded-sm border-0 bg-transparent text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--danger)]" onclick={() => void remove(note.id)} aria-label="Delete note">
              <MaterialIcon name="close" size={12} />
            </button>
          </div>
        </div>
      {/each}
    {/if}
  </div>

  <div class="flex items-end gap-1.5 py-1">
    <textarea
      class="min-h-8 max-h-20 flex-1 resize-none rounded-md border-0 bg-[var(--bg-element)] px-2.5 py-1.5 text-xs text-[var(--text)] outline-none placeholder:text-[var(--text-muted)]"
      bind:value={draft}
      onkeydown={onKey}
      placeholder="Write a note…"
      disabled={saving}
      rows="1"
      aria-label="Note text"
    ></textarea>
    <button type="button" class="inline-flex h-8 w-8 items-center justify-center rounded-md border-0 bg-[var(--accent)] text-white disabled:cursor-default disabled:opacity-40 enabled:hover:opacity-85" onclick={() => void add()} disabled={saving || !draft.trim()} aria-label="Save note">
      <MaterialIcon name="add" size={16} />
    </button>
  </div>
</div>
