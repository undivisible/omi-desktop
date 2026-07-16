<script lang="ts">
  import { onMount } from "svelte";
  import { app, showToast } from "$lib/app.svelte";
  import { chatProviderConfig } from "$lib/chat-provider";
  import { chatSystemPrompt } from "$lib/chat-system-prompt";
  import { renderMarkdown } from "$lib/markdown";
  import {
    applyNoteOverwrite,
    chatCompletion,
    createNote,
    getNote,
    listNotesTree,
    proposeNoteOverwrite,
    searchNotes,
    type NoteOverwriteProposal,
    type NoteTreeItem,
    type VaultNote,
  } from "$lib/tauri";
  import MaterialIcon from "./MaterialIcon.svelte";

  type TreeEntry = { name: string; path: string; isDir: boolean; children?: TreeEntry[] };
  type NoteChatMessage = { role: "user" | "assistant"; text: string };
  type NoteHeading = { text: string; level: number; offset: number };

  let notes = $state<NoteTreeItem[]>([]);
  let tree = $derived(buildTree(notes));
  let selected = $state<VaultNote | null>(null);
  let content = $state("");
  let search = $state("");
  let results = $state<VaultNote[]>([]);
  let proposal = $state<NoteOverwriteProposal | null>(null);
  let newPath = $state("");
  let creating = $state(false);
  let loading = $state(true);
  let saving = $state(false);
  let preview = $state(false);
  let error = $state("");
  let draftStatus = $state("");
  let draftTimer: number | undefined;
  let notePrompt = $state("");
  let noteChat = $state<NoteChatMessage[]>([]);
  let asking = $state(false);
  let chatScroller = $state<HTMLDivElement>();
  let noteEditor = $state<HTMLTextAreaElement>();
  let wordCount = $derived(content.trim() ? content.trim().split(/\s+/).length : 0);
  let lineCount = $derived(content ? content.split("\n").length : 0);
  let changed = $derived(Boolean(selected && content !== selected.body));
  let headings = $derived(headingRows(content));

  async function refresh() {
    loading = true;
    error = "";
    try {
      notes = await listNotesTree();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not load notes.";
    } finally {
      loading = false;
    }
  }

  function draftKey(path: string) { return `omi-note-draft:${path}`; }

  async function select(path: string) {
    error = "";
    try {
      selected = await getNote(path);
      content = localStorage.getItem(draftKey(path)) ?? selected.body;
      search = "";
      results = [];
      notePrompt = "";
      noteChat = [];
      preview = false;
      draftStatus = content === selected.body ? "Saved" : "Local draft restored";
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not open note.";
    }
  }

  async function runSearch() {
    const query = search.trim();
    if (!query) { results = []; return; }
    try {
      results = (await searchNotes(query, 100)).map((hit) => ({ ...hit.note, body: "" }));
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not search notes.";
    }
  }

  async function create() {
    const path = newPath.trim().replace(/^\/+/, "");
    if (!path || creating) return;
    creating = true;
    error = "";
    try {
      const title = titleFor(path);
      selected = await createNote(path, title, "# " + title + "\n");
      content = selected.body;
      newPath = "";
      draftStatus = "Saved";
      await refresh();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not create note.";
    } finally {
      creating = false;
    }
  }

  async function review() {
    if (!selected || !changed || saving) return;
    saving = true;
    error = "";
    try {
      proposal = await proposeNoteOverwrite(selected.path, content);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not prepare this change for review.";
    } finally {
      saving = false;
    }
  }

  async function apply() {
    if (!proposal || saving) return;
    saving = true;
    try {
      selected = await applyNoteOverwrite(proposal.path, proposal.expected_old_body, proposal.proposed_body, proposal.summary);
      content = selected.body;
      localStorage.removeItem(draftKey(selected.path));
      draftStatus = "Saved";
      proposal = null;
      await refresh();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not save note.";
    } finally {
      saving = false;
    }
  }

  async function askNote() {
    const question = notePrompt.trim();
    if (!selected || !question || asking) return;
    const user = { role: "user" as const, text: question };
    notePrompt = "";
    noteChat = [...noteChat, user];
    asking = true;
    try {
      const { provider, key, endpoint, model } = chatProviderConfig(app.settings, app.providerKeys, app.providerModels, "notes");
      if (!provider || (!key && provider !== "grok") || !model) throw new Error("Connect a chat provider in Settings → Providers.");
      const noteBody = content.length > 24000 ? `${content.slice(0, 24000)}\n\n[Note truncated]` : content;
      const result = await chatCompletion({
        threadId: `note-${selected.path}`,
        messages: [
          { role: "system", content: `${chatSystemPrompt(app.settings.systemPrompt)}\n\nYou are discussing the current local note. Answer from it when possible. Suggest edits, but never claim the note changed unless the user reviews and applies a diff.` },
          { role: "user", content: `Current note: ${selected.path}\n\n${noteBody}` },
          ...noteChat.map((message) => ({ role: message.role, content: message.text })),
        ],
        model,
        apiKey: key,
        endpoint,
        engine: app.settings.engine ?? "direct",
        systemPrompt: chatSystemPrompt(app.settings.systemPrompt),
      });
      noteChat = [...noteChat, { role: "assistant", text: result.content }];
      queueMicrotask(() => chatScroller?.scrollTo({ top: chatScroller.scrollHeight, behavior: "smooth" }));
    } catch (cause) {
      showToast(cause instanceof Error ? cause.message : "Note chat failed");
      notePrompt = question;
      noteChat = noteChat.slice(0, -1);
    } finally {
      asking = false;
    }
  }

  function titleFor(path: string) { return path.split("/").at(-1)?.replace(/\.md$/i, "") || "Untitled"; }
  function summaryFor(note: VaultNote) {
    const text = note.summary || note.body.replace(/^#{1,6}\s.*$/gm, "").replace(/\s+/g, " ").trim();
    return text || "This note is ready for your local context.";
  }
  function headingRows(body: string): NoteHeading[] {
    const headings: NoteHeading[] = [];
    let offset = 0;
    for (const line of body.split("\n")) {
      const match = /^(#{1,6})\s+(.+?)\s*$/.exec(line);
      if (match) headings.push({ level: match[1].length, text: match[2], offset });
      offset += line.length + 1;
    }
    return headings;
  }
  function focusHeading(heading: NoteHeading) {
    noteEditor?.focus();
    noteEditor?.setSelectionRange(heading.offset, heading.offset + heading.text.length + heading.level + 1);
  }
  function buildTree(items: NoteTreeItem[]): TreeEntry[] {
    const roots: TreeEntry[] = [];
    const folders = new Map<string, TreeEntry>();
    for (const note of [...items].sort((a, b) => a.path.localeCompare(b.path))) {
      const parts = note.path.split("/").filter(Boolean);
      let children = roots;
      let parent = "";
      for (const part of parts.slice(0, -1)) {
        parent = parent ? `${parent}/${part}` : part;
        let folder = folders.get(parent);
        if (!folder) {
          folder = { name: part, path: parent, isDir: true, children: [] };
          folders.set(parent, folder);
          children.push(folder);
        }
        children = folder.children!;
      }
      children.push({ name: note.title || titleFor(note.path), path: note.path, isDir: false });
    }
    return roots;
  }

  $effect(() => {
    const path = selected?.path;
    const body = content;
    if (!path || body === selected?.body) return;
    if (draftTimer) clearTimeout(draftTimer);
    draftStatus = "Saving local draft…";
    draftTimer = window.setTimeout(() => {
      localStorage.setItem(draftKey(path), body);
      draftStatus = "Local draft saved";
    }, 350);
  });

  onMount(() => { void refresh(); return () => { if (draftTimer) clearTimeout(draftTimer); }; });
</script>

<div class="notes-shell">
  <aside class="notes-tree" aria-label="Note files">
    <div class="notes-heading"><span>Notes</span><button type="button" aria-label="New note" onclick={() => { newPath = "Untitled.md"; }}><MaterialIcon name="note_add" size={17} /></button></div>
    <div class="notes-search"><MaterialIcon name="search" size={15} /><input bind:value={search} oninput={() => void runSearch()} placeholder="Search notes" aria-label="Search notes" /></div>
    {#if newPath}<form class="new-note" onsubmit={(event) => { event.preventDefault(); void create(); }}><input bind:value={newPath} aria-label="New note path" /><button type="submit" disabled={creating}>Create</button></form>{/if}
    <div class="tree-list">
      {#if search.trim()}{#each results as note (note.path)}<button type="button" class:active={selected?.path === note.path} onclick={() => void select(note.path)}><MaterialIcon name="description" size={15} />{note.title || titleFor(note.path)}</button>{/each}
      {:else if loading}<div class="empty">Loading notes…</div>
      {:else}{#each tree as item (item.path)}{@render TreeItem(item, selected?.path, select)}{/each}{#if !tree.length}<div class="empty">Create your first note.</div>{/if}{/if}
    </div>
  </aside>

  <main class="note-editor">
    {#if selected}
      <header class="editor-header"><div class="title"><h1>{selected.title || titleFor(selected.path)}</h1><span>{selected.path}</span></div><div class="editor-actions"><span class="draft-status">{draftStatus}</span><button type="button" class:active={preview} onclick={() => { preview = !preview; }}>{preview ? "Edit" : "Preview"}</button><button type="button" class="save" onclick={() => void review()} disabled={saving || !changed}>Review changes</button></div></header>
      <section class="summary"><MaterialIcon name="auto_awesome" size={15} /><p>{summaryFor(selected)}</p></section>
      {#if preview}<article class="markdown-preview">{@html renderMarkdown(content)}</article>{:else}<textarea bind:this={noteEditor} bind:value={content} aria-label={`Edit ${selected.title || titleFor(selected.path)}`} placeholder="Start writing…" spellcheck="true"></textarea>{/if}
      <footer class="editor-stats"><span>{wordCount} words</span><span>{lineCount} lines</span><span>{content.length} characters</span><span>Markdown</span></footer>
    {:else}<div class="empty-editor"><MaterialIcon name="sticky_note_2" size={30} /><h1>Your local vault</h1><p>Open a note or create one to start writing.</p></div>{/if}
    {#if error}<p class="notes-error" role="alert">{error}</p>{/if}
  </main>

  <aside class="note-context">
    <div class="context-heading"><div><MaterialIcon name="forum" size={18} /><h2>Chat with note</h2></div>{#if selected}<span>{selected.title || titleFor(selected.path)}</span>{/if}</div>
    {#if selected}
      {#if headings.length}<section class="note-outline" aria-label="Note outline"><span>Outline</span>{#each headings as heading (`${heading.offset}-${heading.text}`)}<button type="button" style={`padding-left:${6 + (heading.level - 1) * 10}px`} onclick={() => focusHeading(heading)}>{heading.text}</button>{/each}</section>{/if}
      <div class="note-chat" bind:this={chatScroller}>{#if !noteChat.length}<p class="chat-empty">Ask about this note, brainstorm it, or request a change. Changes always stay in review.</p>{/if}{#each noteChat as message, index (`${message.role}-${index}`)}<div class="note-message" class:user={message.role === "user"}>{#if message.role === "assistant"}{@html renderMarkdown(message.text)}{:else}{message.text}{/if}</div>{/each}</div>
      <form class="note-composer" onsubmit={(event) => { event.preventDefault(); void askNote(); }}><textarea bind:value={notePrompt} onkeydown={(event) => { if (event.key === "Enter" && !event.shiftKey) { event.preventDefault(); void askNote(); } }} placeholder="Ask about this note…" aria-label="Ask Omi about this note" disabled={asking}></textarea><button type="submit" disabled={asking || !notePrompt.trim()} aria-label="Send note chat"><MaterialIcon name={asking ? "progress_activity" : "arrow_upward"} size={16} /></button></form>
    {:else}<p class="chat-empty">Open a note to use it as private local chat context.</p>{/if}
  </aside>
</div>

{#if proposal}
  <div class="modal-backdrop" role="presentation"><div class="review-modal" role="dialog" aria-modal="true" aria-labelledby="review-title"><header><div><h2 id="review-title">Review note changes</h2><p>{proposal.path}</p></div><button type="button" aria-label="Close review" onclick={() => { proposal = null; }}><MaterialIcon name="close" size={18} /></button></header><div class="diff"><div><h3>Current</h3><pre>{proposal.expected_old_body}</pre></div><div><h3>Proposed</h3><pre>{proposal.proposed_body}</pre></div></div><footer><button type="button" onclick={() => { proposal = null; }}>Cancel</button><button type="button" class="save" onclick={() => void apply()} disabled={saving}>Apply changes</button></footer></div></div>
{/if}

{#snippet TreeItem(item: TreeEntry, activePath: string | undefined, onselect: (path: string) => Promise<void>)}
  {#if item.isDir}<details open><summary><MaterialIcon name="folder" size={15} />{item.name}</summary><div class="tree-children">{#each item.children ?? [] as child (child.path)}{@render TreeItem(child, activePath, onselect)}{/each}</div></details>
  {:else}<button type="button" class:active={activePath === item.path} onclick={() => void onselect(item.path)}><MaterialIcon name="description" size={15} />{item.name}</button>{/if}
{/snippet}

<style>
  .notes-shell { display:grid; grid-template-columns:220px minmax(0,1fr) 300px; height:100%; min-height:0; background:var(--bg); color:var(--text); }
  .notes-tree,.note-context { min-width:0; background:var(--bg-sidebar); padding:14px 10px; overflow:auto; }.notes-tree { border-right:1px solid var(--border-subtle); }.note-context { border-left:1px solid var(--border-subtle); display:flex; flex-direction:column; gap:12px; }
  .notes-heading,.notes-heading button,.notes-search,.editor-header,.editor-actions,.context-heading > div,.review-modal header,.review-modal footer { display:flex; align-items:center; }.notes-heading { justify-content:space-between; padding:0 5px 12px; font-size:14px; font-weight:650; }.notes-heading button,.review-modal button { border:0; background:transparent; color:var(--text-muted); cursor:pointer; }
  .notes-search { gap:6px; padding:7px 8px; background:var(--bg-element); color:var(--text-muted); }.notes-search input,.new-note input { width:100%; border:0; outline:0; background:transparent; color:var(--text); font-size:12px; }.new-note { display:flex; gap:4px; margin:8px 2px; padding:5px 7px; background:var(--bg-element); }.new-note button,.note-context button,.editor-actions button { border:0; background:var(--bg-hover); color:var(--text); font-size:11px; padding:5px 8px; cursor:pointer; }.editor-actions button.active { background:var(--bg-active); }
  .tree-list { margin-top:10px; font-size:12px; }.tree-list button,summary { display:flex; align-items:center; gap:6px; width:100%; border:0; padding:6px; background:transparent; color:var(--text-muted); text-align:left; cursor:pointer; }summary { list-style:none; }summary::-webkit-details-marker { display:none; }.tree-list button:hover,.tree-list button.active { background:var(--bg-hover); color:var(--text); }.tree-children { margin-left:10px; }
  .note-editor { min-width:0; display:flex; flex-direction:column; padding:24px min(8vw,84px) 16px; overflow:hidden; }.editor-header { justify-content:space-between; gap:16px; max-width:820px; width:100%; margin:0 auto; }.title h1 { margin:0; font-size:23px; letter-spacing:-.02em; }.title span,.draft-status { color:var(--text-muted); font-size:11px; }.editor-actions { gap:7px; }.editor-actions .save,.save { background:var(--accent); color:#fff; }.save:disabled { opacity:.45; cursor:default; }
  .summary { display:flex; gap:7px; max-width:820px; width:100%; margin:18px auto 14px; padding:9px 10px; background:var(--bg-element); color:var(--text-muted); font-size:12px; }.summary p { margin:0; line-height:1.45; }.note-editor textarea { flex:1; width:100%; max-width:820px; align-self:center; resize:none; border:0; outline:0; background:transparent; color:var(--text); font:15px/1.75 ui-monospace,SFMono-Regular,Menlo,monospace; }.markdown-preview { flex:1; width:100%; max-width:820px; align-self:center; overflow:auto; font:15px/1.7 system-ui,sans-serif; }.markdown-preview :global(h1),.markdown-preview :global(h2),.markdown-preview :global(h3) { margin:1.4em 0 .5em; }.markdown-preview :global(p) { margin:.7em 0; }.markdown-preview :global(pre) { overflow:auto; padding:12px; background:var(--bg-element); }.markdown-preview :global(code) { font-family:ui-monospace,SFMono-Regular,Menlo,monospace; }.markdown-preview :global(blockquote) { margin:.8em 0; padding-left:12px; border-left:2px solid var(--border-strong); color:var(--text-muted); }.markdown-preview :global(a) { color:var(--accent); }.editor-stats { display:flex; gap:12px; max-width:820px; width:100%; margin:10px auto 0; color:var(--text-muted); font-size:11px; }
  .context-heading { display:grid; gap:3px; }.context-heading > div { gap:7px; }.context-heading h2 { margin:0; font-size:13px; }.context-heading > span { color:var(--text-muted); font-size:11px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }.note-chat { flex:1; min-height:0; overflow:auto; display:flex; flex-direction:column; gap:9px; }.note-message { align-self:flex-start; max-width:94%; padding:8px 9px; background:var(--bg-element); color:var(--text); font-size:12px; line-height:1.5; overflow-wrap:anywhere; }.note-message.user { align-self:flex-end; background:var(--bg-hover); }.note-message :global(p) { margin:0 0 6px; }.note-message :global(p:last-child) { margin-bottom:0; }.note-message :global(pre) { overflow:auto; }.chat-empty,.empty,.empty-editor { color:var(--text-muted); font-size:12px; }.chat-empty { line-height:1.55; }.note-composer { display:flex; gap:7px; padding-top:10px; border-top:1px solid var(--border-subtle); }.note-composer textarea { min-height:44px; flex:1; resize:none; border:0; outline:0; background:var(--bg-element); color:var(--text); padding:8px; font:12px/1.4 system-ui,sans-serif; }.note-composer button { display:grid; place-items:center; align-self:flex-end; padding:8px; }.empty { padding:12px 6px; }.empty-editor { display:grid; place-content:center; justify-items:center; flex:1; text-align:center; }.empty-editor h1 { margin:10px 0 4px; }.empty-editor p { margin:0; }.notes-error { margin:8px 0 0; color:var(--danger); font-size:12px; }
  .note-outline { display:grid; gap:1px; max-height:150px; overflow:auto; padding:8px 0; border-top:1px solid var(--border-subtle); border-bottom:1px solid var(--border-subtle); }.note-outline > span { padding:0 6px 4px; color:var(--text-muted); font-size:10px; font-weight:650; text-transform:uppercase; }.note-outline button { display:block; overflow:hidden; padding:4px 6px; border:0; background:transparent; color:var(--text-muted); font-size:11px; line-height:1.35; text-align:left; text-overflow:ellipsis; white-space:nowrap; cursor:pointer; }.note-outline button:hover { background:var(--bg-hover); color:var(--text); }
  .modal-backdrop { position:fixed; inset:0; z-index:100; display:grid; place-items:center; padding:24px; background:rgba(0,0,0,.45); }.review-modal { width:min(920px,100%); max-height:min(700px,calc(100vh - 48px)); display:flex; flex-direction:column; border:1px solid var(--border-strong); background:var(--bg); box-shadow:0 16px 48px rgba(0,0,0,.3); }.review-modal header,.review-modal footer { justify-content:space-between; padding:15px 18px; border-bottom:1px solid var(--border-subtle); }.review-modal h2,.review-modal p { margin:0; }.review-modal h2 { font-size:16px; }.review-modal header p { margin-top:3px; color:var(--text-muted); font-size:11px; }.review-modal footer { border-bottom:0; border-top:1px solid var(--border-subtle); }.diff { display:grid; grid-template-columns:1fr 1fr; min-height:0; overflow:auto; }.diff > div { min-width:0; padding:14px; }.diff > div + div { border-left:1px solid var(--border-subtle); }.diff h3 { margin:0 0 8px; color:var(--text-muted); font-size:12px; }.diff pre { margin:0; white-space:pre-wrap; overflow-wrap:anywhere; font:12px/1.5 ui-monospace,SFMono-Regular,Menlo,monospace; }
  @media (max-width:1000px) { .notes-shell { grid-template-columns:200px minmax(0,1fr); }.note-context { display:none; } }
  @media (max-width:560px) { .notes-shell { grid-template-columns:1fr; }.notes-tree { display:none; }.note-editor { padding:16px; }.editor-header { align-items:flex-start; flex-direction:column; }.diff { grid-template-columns:1fr; }.diff > div + div { border-left:0; border-top:1px solid var(--border-subtle); } }
</style>
