<script lang="ts">
  import {
    listLiveNotes,
    createLiveNote,
    deleteLiveNote,
    updateLiveNote,
    searchLiveNotes,
    type LiveNote,
  } from "$lib/tauri";
  import { app } from "$lib/app.svelte";
  import MaterialIcon from "./MaterialIcon.svelte";
  import { onMount } from "svelte";

  let notes = $state<LiveNote[]>([]);
  let draft = $state("");
  let searchQuery = $state("");
  let saving = $state(false);
  let editingId = $state<number | null>(null);
  let editText = $state("");

  async function load() {
    if (searchQuery.trim()) {
      notes = await searchLiveNotes(searchQuery.trim(), 200);
    } else {
      notes = await listLiveNotes(200);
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

  async function saveEdit() {
    if (editingId === null) return;
    const text = editText.trim();
    if (text) {
      await updateLiveNote(editingId, text);
    } else {
      await deleteLiveNote(editingId);
    }
    editingId = null;
    editText = "";
    await load();
  }

  function startEdit(note: LiveNote) {
    editingId = note.id;
    editText = note.text;
  }

  function cancelEdit() {
    editingId = null;
    editText = "";
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void add();
    }
  }

  function onEditKey(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void saveEdit();
    } else if (e.key === "Escape") {
      cancelEdit();
    }
  }

  function formatDate(dateStr: string): string {
    try {
      const d = new Date(dateStr);
      const now = new Date();
      const diff = now.getTime() - d.getTime();
      const mins = Math.floor(diff / 60000);
      if (mins < 1) return "just now";
      if (mins < 60) return `${mins}m ago`;
      const hours = Math.floor(mins / 60);
      if (hours < 24) return `${hours}h ago`;
      const days = Math.floor(hours / 24);
      if (days < 7) return `${days}d ago`;
      return d.toLocaleDateString();
    } catch {
      return dateStr;
    }
  }

  function firstLine(text: string): string {
    const line = text.split("\n")[0];
    return line.length > 60 ? line.slice(0, 59) + "…" : line;
  }

  function restLines(text: string): string {
    const lines = text.split("\n");
    if (lines.length < 2) return "";
    const rest = lines.slice(1).join("\n");
    return rest.length > 120 ? rest.slice(0, 119) + "…" : rest;
  }

  onMount(() => {
    void load();
  });
</script>

<div class="mx-auto flex h-full min-h-0 w-full max-w-[760px] flex-col" class:mobile={app.mobile}>
  <div class="min-h-0 flex-1 overflow-auto px-1 pb-4 pt-2">
    <div class="mx-auto flex max-w-[480px] flex-col items-center justify-center gap-3 text-center {app.mobile ? 'min-h-[30vh]' : 'min-h-[48vh]'}">
      <div class="grid h-12 w-12 place-items-center rounded-[14px] bg-[var(--bg-element)] text-[var(--text)]">
        <MaterialIcon name="edit_note" size={22} />
      </div>
      <div class="text-[22px] font-semibold tracking-[-0.02em] text-[var(--text)]">Notes</div>
      <p class="m-0 text-[14px] leading-relaxed text-[var(--text-muted)]">
        Quick thoughts, ideas, and reminders. Notes are saved locally and searchable.
      </p>
    </div>

    <div class="mt-2 flex flex-col gap-3">
      <div class="flex items-center gap-1.5">
        <div class="flex flex-1 items-center gap-1.5 rounded-lg bg-[var(--bg-element)] px-2.5 py-2">
          <MaterialIcon name="search" size={14} />
          <input
            class="min-w-0 flex-1 border-0 bg-transparent text-xs text-[var(--text)] outline-none placeholder:text-[var(--text-muted)]"
            type="text"
            placeholder="Search notes…"
            bind:value={searchQuery}
            oninput={() => void load()}
          />
          {#if searchQuery}
            <button type="button" class="inline-flex items-center rounded border-0 bg-transparent p-0.5 text-[var(--text-muted)] hover:text-[var(--text)]" onclick={() => { searchQuery = ''; void load(); }}>
              <MaterialIcon name="close" size={14} />
            </button>
          {/if}
        </div>
      </div>

      <div class="flex items-end gap-1.5">
        <textarea
          class="min-h-9 max-h-24 flex-1 resize-none rounded-lg border-0 bg-[var(--bg-element)] px-3 py-2 text-[13px] leading-relaxed text-[var(--text)] outline-none placeholder:text-[var(--text-muted)]"
          bind:value={draft}
          onkeydown={onKey}
          placeholder="Write a note…  (Enter to save, Shift+Enter for new line)"
          disabled={saving}
          rows="1"
          aria-label="Note text"
        ></textarea>
        <button
          type="button"
          class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border-0 bg-[var(--accent)] text-white disabled:cursor-default disabled:opacity-40 enabled:hover:opacity-85"
          onclick={() => void add()}
          disabled={saving || !draft.trim()}
          aria-label="Save note"
        >
          <MaterialIcon name="add" size={18} />
        </button>
      </div>

      <div class="flex min-h-0 flex-col gap-2">
        {#if notes.length === 0}
          <div class="py-8 text-center text-[13px] text-[var(--text-muted)]">
            {#if searchQuery}
              No notes match "{searchQuery}"
            {:else}
              No notes yet. Write one above.
            {/if}
          </div>
        {:else}
          {#each notes as note (note.id)}
            <div class="group rounded-[10px] border border-[var(--border-subtle)] bg-[var(--bg-element)] px-3.5 py-3 transition-colors hover:border-[var(--border-strong)]">
              {#if editingId === note.id}
                <textarea
                  class="min-h-16 w-full resize-none rounded-md border-0 bg-[var(--bg)] px-2.5 py-2 text-[13px] leading-relaxed text-[var(--text)] outline-none"
                  bind:value={editText}
                  onkeydown={onEditKey}
                  rows="3"
                ></textarea>
                <div class="mt-1.5 flex items-center gap-1.5">
                  <button type="button" class="inline-flex items-center gap-1 rounded border-0 bg-[var(--accent)] px-2.5 py-1 text-[11px] font-medium text-white hover:opacity-85" onclick={() => void saveEdit()}>
                    Save
                  </button>
                  <button type="button" class="inline-flex items-center rounded border-0 bg-transparent px-2.5 py-1 text-[11px] text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text)]" onclick={cancelEdit}>
                    Cancel
                  </button>
                </div>
              {:else}
                <div class="flex items-start justify-between gap-2">
                  <button type="button" class="min-w-0 flex-1 text-left" onclick={() => startEdit(note)}>
                    <div class="text-[14px] font-medium leading-snug text-[var(--text)]">{firstLine(note.text)}</div>
                    {#if restLines(note.text)}
                      <div class="mt-0.5 text-[12px] leading-relaxed text-[var(--text-muted)]">{restLines(note.text)}</div>
                    {/if}
                  </button>
                  <button
                    type="button"
                    class="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded border-0 bg-transparent text-[var(--text-muted)] opacity-0 transition-opacity hover:bg-[var(--bg-hover)] hover:text-[var(--danger)] group-hover:opacity-100"
                    onclick={() => void remove(note.id)}
                    aria-label="Delete note"
                  >
                    <MaterialIcon name="delete_outline" size={14} />
                  </button>
                </div>
                <div class="mt-1.5 flex items-center gap-2 text-[10px] text-[var(--text-muted)]">
                  <span class="rounded-sm bg-[var(--bg-hover)] px-1.5 py-0.5">{note.source}</span>
                  <span>{formatDate(note.created_at)}</span>
                </div>
              {/if}
            </div>
          {/each}
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .mobile {
    max-width: 100%;
  }
</style>
