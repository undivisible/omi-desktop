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
    createNoteFromCalendarEvent,
    createTask,
    dictationStart,
    dictationStop,
    extractNoteTasks,
    getNote,
    listCalendarEvents,
    listNotesTree,
    moveNote,
    proposeNoteOverwrite,
    renameNote,
    searchNotes,
    summarizeNote,
    type CalendarEvent,
    type NoteOverwriteProposal,
    type NoteTreeItem,
    type VaultNote,
  } from "$lib/tauri";
  import MaterialIcon from "./MaterialIcon.svelte";

  type TreeEntry = { name: string; path: string; isDir: boolean; children?: TreeEntry[] };
  type NoteChatMessage = { role: "user" | "assistant"; text: string };
  type NoteHeading = { text: string; level: number; offset: number };
  type NoteMenu = { path: string; x: number; y: number };

  let notes = $state<NoteTreeItem[]>([]);
  let tree = $derived(buildTree(notes));
  let selected = $state<VaultNote | null>(null);
  let content = $state("");
  let search = $state("");
  let results = $state<VaultNote[]>([]);
  let proposal = $state<NoteOverwriteProposal | null>(null);
  let newPath = $state("");
  let renamePath = $state("");
  let renameTitle = $state("");
  let noteMenu = $state<NoteMenu | null>(null);
  let noteMenuFolder = $state<string | null>(null);
  let pendingPath = $state("");
  let creating = $state(false);
  let newFolder = $state("");
  let moveTarget = $state("");
  let moveSource = $state("");
  let pendingTasks = $state<string[]>([]);
  let selectedTasks = $state<boolean[]>([]);
  let loading = $state(true);
  let saving = $state(false);
  let error = $state("");
  let draftStatus = $state("");
  let sidebarCollapsed = $state(false);
  let contextCollapsed = $state(false);
  let draftTimer: number | undefined;
  let notePrompt = $state("");
  let noteChat = $state<NoteChatMessage[]>([]);
  let asking = $state(false);
  let summarizing = $state(false);
  let extractingTasks = $state(false);
  let calendarEvents = $state<CalendarEvent[]>([]);
  let calendarLoading = $state(false);
  let showCalendar = $state(false);
  let chatScroller = $state<HTMLDivElement>();
  let noteEditor = $state<HTMLTextAreaElement>();
  let renameInput = $state<HTMLInputElement>();
  let editRecording = $state(false);
  let editProcessing = $state(false);
  let editSelectionStart = $state(0);
  let editSelectionEnd = $state(0);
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
      draftStatus = content === selected.body ? "Saved locally" : "Local draft restored";
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not open note.";
    }
  }

  function requestSelect(path: string) {
    noteMenu = null;
    if (path === selected?.path) return;
    if (changed) {
      pendingPath = path;
      void review();
      return;
    }
    void select(path);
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
      selected = await createNote(path, title, `# ${title}\n`);
      content = selected.body;
      newPath = "";
      draftStatus = "Saved locally";
      await refresh();
      queueMicrotask(() => noteEditor?.focus());
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not create note.";
    } finally {
      creating = false;
    }
  }

  async function createFolder() {
    const folder = newFolder.trim().replace(/^\/+/, "").replace(/\/+$/, "");
    if (!folder || creating) return;
    creating = true;
    error = "";
    try {
      const path = `${folder}/Welcome.md`;
      selected = await createNote(path, "Welcome", `# ${folder}\n`);
      content = selected.body;
      newFolder = "";
      draftStatus = "Saved locally";
      await refresh();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not create folder.";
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
      pendingPath = "";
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
      draftStatus = "Saved locally";
      proposal = null;
      await refresh();
      const nextPath = pendingPath;
      pendingPath = "";
      if (nextPath) await select(nextPath);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not save note.";
    } finally {
      saving = false;
    }
  }

  function cancelReview() {
    proposal = null;
    pendingPath = "";
  }

  async function beginRename(path: string) {
    const note = notes.find((item) => item.path === path);
    noteMenu = null;
    if (!note) return;
    if (selected?.path !== path) await select(path);
    renamePath = path;
    renameTitle = note.title || titleFor(path);
    queueMicrotask(() => renameInput?.focus());
  }

  async function commitRename() {
    const title = renameTitle.trim();
    if (!renamePath || !title) {
      renamePath = "";
      return;
    }
    try {
      const renamed = await renameNote(renamePath, title);
      if (selected?.path === renamed.path) selected = renamed;
      renamePath = "";
      await refresh();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not rename note.";
    }
  }

  function cancelRename() {
    renamePath = "";
    renameTitle = "";
  }

  function beginMove(path: string) {
    moveSource = path;
    moveTarget = path.split("/").slice(0, -1).join("/");
    noteMenu = null;
  }

  async function commitMove() {
    const target = moveTarget.trim().replace(/^\/+/, "").replace(/\/+$/, "");
    if (!moveSource || !target) {
      moveSource = "";
      return;
    }
    const name = moveSource.split("/").at(-1) || "";
    const newPath = target ? `${target}/${name}` : name;
    if (newPath === moveSource) {
      moveSource = "";
      return;
    }
    try {
      const moved = await moveNote(moveSource, newPath);
      if (selected?.path === moveSource) selected = moved;
      await refresh();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not move note.";
    } finally {
      moveSource = "";
    }
  }

  function cancelMove() {
    moveSource = "";
    moveTarget = "";
  }

  function openNoteMenu(event: MouseEvent, path: string) {
    event.preventDefault();
    noteMenu = { path, x: event.clientX, y: event.clientY };
  }

  function formatSelection(before: string, after = before, placeholder = "text") {
    const editor = noteEditor;
    if (!editor) return;
    const start = editor.selectionStart;
    const end = editor.selectionEnd;
    const selectedText = content.slice(start, end) || placeholder;
    content = `${content.slice(0, start)}${before}${selectedText}${after}${content.slice(end)}`;
    queueMicrotask(() => {
      editor.focus();
      editor.setSelectionRange(start + before.length, start + before.length + selectedText.length);
    });
  }

  function insertLine(prefix: string) {
    const editor = noteEditor;
    if (!editor) return;
    const start = editor.selectionStart;
    const lineStart = content.lastIndexOf("\n", Math.max(0, start - 1)) + 1;
    content = `${content.slice(0, lineStart)}${prefix}${content.slice(lineStart)}`;
    queueMicrotask(() => {
      editor.focus();
      editor.setSelectionRange(start + prefix.length, start + prefix.length);
    });
  }

  function handleEditorKeydown(event: KeyboardEvent) {
    if (!(event.metaKey || event.ctrlKey)) return;
    if (event.key.toLowerCase() === "s") {
      event.preventDefault();
      void review();
    }
    if (event.key.toLowerCase() === "b") {
      event.preventDefault();
      formatSelection("**");
    }
    if (event.key.toLowerCase() === "i") {
      event.preventDefault();
      formatSelection("_");
    }
  }

  function updateSelection() {
    if (!noteEditor) return;
    editSelectionStart = noteEditor.selectionStart;
    editSelectionEnd = noteEditor.selectionEnd;
  }

  async function startVoiceEdit() {
    if (!noteEditor) return;
    updateSelection();
    if (editSelectionStart === editSelectionEnd) {
      showToast("Select some text first");
      return;
    }
    const key = app.providerKeys.deepgram?.key?.trim() || app.settings.providerKeys?.deepgram?.key?.trim() || "";
    if (!key) {
      showToast("Add a Deepgram key in Settings → Providers");
      return;
    }
    editRecording = true;
    try {
      await dictationStart(key, app.settings.vadGate, app.settings.audioDucking, false);
    } catch (cause) {
      editRecording = false;
      showToast(cause instanceof Error ? cause.message : "Could not start voice edit");
    }
  }

  async function stopVoiceEdit() {
    if (!editRecording) return;
    editRecording = false;
    editProcessing = true;
    try {
      const instruction = await dictationStop();
      const selectedText = content.slice(editSelectionStart, editSelectionEnd);
      if (!instruction.trim() || !selectedText) {
        showToast("No instruction heard");
        return;
      }
      const { provider, key, endpoint, model } = chatProviderConfig(app.settings, app.providerKeys, app.providerModels, "chat");
      if (!provider || (!key && provider !== "grok") || !model) throw new Error("Connect a chat provider in Settings → Providers.");
      const result = await chatCompletion({
        threadId: `note-edit-${selected?.path ?? "new"}-${Date.now()}`,
        messages: [
          { role: "system", content: "You are an editor. Rewrite the selected text according to the user's spoken instruction. Output only the rewritten text, with no explanation, commentary, or markdown code fences." },
          { role: "user", content: `Selected text:\n"""${selectedText}"""\n\nInstruction: ${instruction.trim()}` },
        ],
        model,
        apiKey: key,
        endpoint,
        engine: app.settings.engine ?? "direct",
        systemPrompt: chatSystemPrompt(app.settings.systemPrompt),
      });
      const replacement = result.content.trim();
      content = `${content.slice(0, editSelectionStart)}${replacement}${content.slice(editSelectionEnd)}`;
      queueMicrotask(() => {
        noteEditor?.focus();
        noteEditor?.setSelectionRange(editSelectionStart, editSelectionStart + replacement.length);
      });
    } catch (cause) {
      showToast(cause instanceof Error ? cause.message : "Voice edit failed");
    } finally {
      editProcessing = false;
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

  async function summarize() {
    if (!selected || summarizing) return;
    summarizing = true;
    try {
      const summary = await summarizeNote(selected.path);
      const marker = "\n\n## Summary\n\n";
      content = content.trimEnd() + marker + summary;
      noteChat = [...noteChat, { role: "assistant", text: "Summary inserted at the end of the note." }];
      queueMicrotask(() => chatScroller?.scrollTo({ top: chatScroller.scrollHeight, behavior: "smooth" }));
    } catch (cause) {
      showToast(cause instanceof Error ? cause.message : "Could not summarize note");
    } finally {
      summarizing = false;
    }
  }

  async function extractTasks() {
    if (!selected || extractingTasks) return;
    extractingTasks = true;
    try {
      const tasks = await extractNoteTasks(selected.path);
      pendingTasks = tasks.slice(0, 20);
      selectedTasks = pendingTasks.map(() => true);
    } catch (cause) {
      showToast(cause instanceof Error ? cause.message : "Could not extract tasks");
    } finally {
      extractingTasks = false;
    }
  }

  function toggleTask(index: number) {
    selectedTasks[index] = !selectedTasks[index];
  }

  function selectAllTasks(value: boolean) {
    selectedTasks = pendingTasks.map(() => value);
  }

  async function addSelectedTasks() {
    if (!selected) return;
    const tasks = pendingTasks.filter((_, i) => selectedTasks[i]);
    for (const title of tasks) {
      await createTask(title, "note");
    }
    showToast(`${tasks.length} task${tasks.length === 1 ? "" : "s"} added`);
    noteChat = [...noteChat, { role: "assistant", text: `**Added ${tasks.length} task${tasks.length === 1 ? "" : "s"}**\n\n${tasks.map((t) => `- ${t}`).join("\n")}` }];
    queueMicrotask(() => chatScroller?.scrollTo({ top: chatScroller.scrollHeight, behavior: "smooth" }));
    pendingTasks = [];
    selectedTasks = [];
  }

  function clearPendingTasks() {
    pendingTasks = [];
    selectedTasks = [];
  }

  async function loadCalendar() {
    if (calendarLoading) return;
    calendarLoading = true;
    try {
      calendarEvents = await listCalendarEvents(0, 14);
    } catch (cause) {
      showToast(cause instanceof Error ? cause.message : "Could not load calendar");
    } finally {
      calendarLoading = false;
    }
  }

  async function noteFromEvent(slug: string) {
    try {
      const note = await createNoteFromCalendarEvent(slug);
      await refresh();
      await select(note.path);
      showCalendar = false;
    } catch (cause) {
      showToast(cause instanceof Error ? cause.message : "Could not create note from event");
    }
  }

  function titleFor(path: string) { return path.split("/").at(-1)?.replace(/\.md$/i, "") || "Untitled"; }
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
    }, 500);
  });

  onMount(() => { void refresh(); return () => { if (draftTimer) clearTimeout(draftTimer); }; });
</script>

<svelte:window onclick={() => { noteMenu = null; noteMenuFolder = null; }} onkeydown={(event) => { if (event.key === "Escape") { noteMenu = null; noteMenuFolder = null; cancelRename(); cancelMove(); clearPendingTasks(); } }} />

<div class:tree-collapsed={sidebarCollapsed} class:context-collapsed={contextCollapsed} class="notes-shell">
  <aside class="notes-tree" aria-label="Note files">
    <div class="notes-heading">
      {#if !sidebarCollapsed}<span>Notes</span>{/if}
      <div><button type="button" aria-label={sidebarCollapsed ? "Expand notes" : "Collapse notes"} onclick={() => { sidebarCollapsed = !sidebarCollapsed; }}><MaterialIcon name={sidebarCollapsed ? "right_panel_open" : "left_panel_close"} size={17} /></button>{#if !sidebarCollapsed}<button type="button" aria-label="New folder" onclick={() => { newFolder = "New folder"; }}><MaterialIcon name="create_new_folder" size={17} /></button><button type="button" aria-label="New note" onclick={() => { newPath = "Untitled.md"; }}><MaterialIcon name="note_add" size={17} /></button>{/if}</div>
    </div>
    {#if !sidebarCollapsed}
      <div class="notes-search"><MaterialIcon name="search" size={15} /><input bind:value={search} oninput={() => void runSearch()} placeholder="Search notes" aria-label="Search notes" /></div>
      {#if newFolder}<form class="new-note" onsubmit={(event) => { event.preventDefault(); void createFolder(); }}><input bind:value={newFolder} aria-label="New folder name" /><button type="submit" disabled={creating}>Create</button></form>{/if}
      {#if newPath}<form class="new-note" onsubmit={(event) => { event.preventDefault(); void create(); }}><input bind:value={newPath} aria-label="New note path" /><button type="submit" disabled={creating}>Create</button></form>{/if}
      <div class="tree-list">
        {#if search.trim()}{#each results as note (note.path)}<button type="button" class:active={selected?.path === note.path} onclick={() => requestSelect(note.path)} oncontextmenu={(event) => openNoteMenu(event, note.path)}><MaterialIcon name="description" size={15} />{note.title || titleFor(note.path)}</button>{/each}
        {:else if loading}<div class="empty">Loading notes…</div>
        {:else}{#each tree as item (item.path)}{@render TreeItem(item, selected?.path)}{/each}{#if !tree.length}<div class="empty">Create your first note.</div>{/if}{/if}
      </div>
      <button type="button" class="calendar-toggle" onclick={() => { showCalendar = !showCalendar; if (showCalendar) void loadCalendar(); }} aria-label={showCalendar ? "Hide calendar" : "Show calendar"}><MaterialIcon name="event" size={15} />{showCalendar ? "Hide calendar" : "Calendar"}</button>
      {#if showCalendar}
        <div class="calendar-list" aria-label="Upcoming calendar events">
          {#if calendarLoading}<div class="empty">Loading calendar…</div>
          {:else if !calendarEvents.length}<div class="empty">No upcoming events.</div>
          {:else}{#each calendarEvents as event (event.slug)}<div class="calendar-event"><div><span class="calendar-title">{event.title}</span><span class="calendar-time">{new Date(event.start).toLocaleString(undefined, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" })}</span></div><button type="button" onclick={() => void noteFromEvent(event.slug)} aria-label="Create note from event"><MaterialIcon name="note_add" size={14} /></button></div>{/each}{/if}
        </div>
      {/if}
    {:else}
      <button class="collapsed-new" type="button" aria-label="New note" onclick={() => { sidebarCollapsed = false; newPath = "Untitled.md"; }}><MaterialIcon name="note_add" size={18} /></button>
    {/if}
  </aside>

  <main class="note-editor">
    {#if selected}
      <header class="editor-header">
        <div class="breadcrumb"><MaterialIcon name="description" size={15} /><span>{selected.path}</span></div>
        <div class="editor-controls"><span class="draft-status">{draftStatus}</span><button type="button" aria-label={contextCollapsed ? "Show note chat" : "Hide note chat"} onclick={() => { contextCollapsed = !contextCollapsed; }}><MaterialIcon name={contextCollapsed ? "left_panel_open" : "right_panel_close"} size={17} /></button></div>
      </header>
      <div class="document-canvas">
        {#if renamePath === selected.path}<input class="document-title" bind:this={renameInput} bind:value={renameTitle} aria-label="Note title" onkeydown={(event) => { if (event.key === "Enter") void commitRename(); if (event.key === "Escape") cancelRename(); }} onblur={() => void commitRename()} />
        {:else}<h1 class="document-title" ondblclick={() => void beginRename(selected!.path)}>{selected.title || titleFor(selected.path)}</h1>{/if}
        <div class="markdown-tools" aria-label="Formatting tools"><button type="button" onclick={() => insertLine("# ")}>H1</button><button type="button" onclick={() => insertLine("## ")}>H2</button><button type="button" onclick={() => formatSelection("**")}>Bold</button><button type="button" onclick={() => formatSelection("_")}>Italic</button><button type="button" onclick={() => insertLine("- ")}>List</button><button type="button" onclick={() => insertLine("> ")}>Quote</button><button type="button" onclick={() => formatSelection("`")}>Code</button><button type="button" disabled={!selected} onclick={() => void (editRecording ? stopVoiceEdit() : startVoiceEdit())} aria-label={editRecording ? "Stop voice edit" : "Edit selection with voice"}>{editRecording ? "Stop" : "Voice edit"}</button></div>
        <textarea bind:this={noteEditor} bind:value={content} onkeydown={handleEditorKeydown} onselect={updateSelection} onmouseup={updateSelection} onkeyup={updateSelection} aria-label={`Edit ${selected.title || titleFor(selected.path)}`} placeholder="Start writing… or type /" spellcheck="true"></textarea>
      </div>
      <footer class="editor-stats"><span>{wordCount} words</span><span>{lineCount} lines</span><span>Markdown</span><span>⌘S reviews changes</span></footer>
    {:else}<div class="empty-editor"><MaterialIcon name="sticky_note_2" size={30} /><h1>Your local vault</h1><p>Open a note or create one to start writing.</p></div>{/if}
    {#if error}<p class="notes-error" role="alert">{error}</p>{/if}
  </main>

  <aside class="note-context" aria-label="Chat with note">
    <div class="context-heading"><div><MaterialIcon name="forum" size={18} />{#if !contextCollapsed}<h2>Chat with note</h2>{/if}</div><button type="button" aria-label={contextCollapsed ? "Show note chat" : "Hide note chat"} onclick={() => { contextCollapsed = !contextCollapsed; }}><MaterialIcon name={contextCollapsed ? "left_panel_open" : "right_panel_close"} size={17} /></button></div>
    {#if !contextCollapsed}
      {#if selected}
        <div class="note-actions" aria-label="Note AI actions"><button type="button" onclick={() => void summarize()} disabled={summarizing} aria-label="Summarize note"><MaterialIcon name="summarize" size={15} />Summarize</button><button type="button" onclick={() => void extractTasks()} disabled={extractingTasks} aria-label="Extract tasks"><MaterialIcon name="task_alt" size={15} />Extract tasks</button></div>
        {#if pendingTasks.length}
          <section class="task-suggestions" aria-label="Suggested tasks">
            <div class="suggestions-header"><span>Suggested tasks</span><button type="button" onclick={() => selectAllTasks(true)} aria-label="Select all">All</button><button type="button" onclick={() => selectAllTasks(false)} aria-label="Select none">None</button></div>
            {#each pendingTasks as task, index (`task-${index}`)}<label class="task-row"><input type="checkbox" bind:checked={selectedTasks[index]} aria-label="Select task" /><span>{task}</span></label>{/each}
            <div class="suggestions-footer"><button type="button" class="apply" onclick={() => void addSelectedTasks()} disabled={!selectedTasks.some(Boolean)}>Add selected</button><button type="button" onclick={clearPendingTasks}>Ignore</button></div>
          </section>
        {/if}
        {#if headings.length}<section class="note-outline" aria-label="Note outline"><span>Outline</span>{#each headings as heading (`${heading.offset}-${heading.text}`)}<button type="button" style={`padding-left:${8 + (heading.level - 1) * 11}px`} onclick={() => focusHeading(heading)}>{heading.text}</button>{/each}</section>{/if}
        <div class="note-chat" bind:this={chatScroller}>{#if !noteChat.length}<div class="chat-empty"><span class="chat-orb"><MaterialIcon name="auto_awesome" size={15} /></span><p>Ask Omi to understand this note, develop an idea, or draft a change.</p></div>{/if}{#each noteChat as message, index (`${message.role}-${index}`)}<article class="note-message" class:user={message.role === "user"}><span>{message.role === "user" ? "You" : "Omi"}</span>{#if message.role === "assistant"}<div>{@html renderMarkdown(message.text)}</div>{:else}<p>{message.text}</p>{/if}</article>{/each}</div>
        <form class="note-composer" onsubmit={(event) => { event.preventDefault(); void askNote(); }}><textarea bind:value={notePrompt} onkeydown={(event) => { if (event.key === "Enter" && !event.shiftKey) { event.preventDefault(); void askNote(); } }} placeholder="Message Omi about this note" aria-label="Ask Omi about this note" disabled={asking}></textarea><button type="submit" disabled={asking || !notePrompt.trim()} aria-label="Send note chat"><MaterialIcon name={asking ? "progress_activity" : "arrow_upward"} size={16} /></button></form>
      {:else}<p class="chat-empty">Open a note to use it as private local chat context.</p>{/if}
    {/if}
  </aside>
</div>

{#if noteMenu}
  <div class="note-menu" role="presentation" style={`left:${noteMenu.x}px;top:${noteMenu.y}px`} onpointerdown={(event) => event.stopPropagation()}><button type="button" onclick={() => void beginRename(noteMenu!.path)}><MaterialIcon name="edit" size={15} />Rename note</button><button type="button" onclick={() => { moveSource = noteMenu!.path; moveTarget = noteMenu!.path.split("/").slice(0, -1).join("/"); noteMenu = null; }}><MaterialIcon name="drive_file_move" size={15} />Move to folder</button><button type="button" onclick={() => { newPath = "Untitled.md"; noteMenu = null; }}><MaterialIcon name="note_add" size={15} />New note</button></div>
{/if}

{#if moveSource}
  <div class="modal-backdrop" role="presentation"><div class="review-modal" role="dialog" aria-modal="true" aria-labelledby="move-title"><header><div><h2 id="move-title">Move note</h2><p>{moveSource}</p></div><button type="button" aria-label="Close" onclick={cancelMove}><MaterialIcon name="close" size={18} /></button></header><div class="move-body"><label>Destination folder<input bind:value={moveTarget} aria-label="Destination folder" placeholder="e.g. work/projects" /></label></div><footer><button type="button" onclick={cancelMove}>Cancel</button><button type="button" class="apply" onclick={() => void commitMove()}>Move</button></footer></div></div>
{/if}

{#if proposal}
  <div class="modal-backdrop" role="presentation"><div class="review-modal" role="dialog" aria-modal="true" aria-labelledby="review-title"><header><div><h2 id="review-title">Review note changes</h2><p>{proposal.path}</p></div><button type="button" aria-label="Close review" onclick={cancelReview}><MaterialIcon name="close" size={18} /></button></header><div class="diff"><div><h3>Current</h3><pre>{proposal.expected_old_body}</pre></div><div><h3>Proposed</h3><pre>{proposal.proposed_body}</pre></div></div><footer><button type="button" onclick={cancelReview}>Cancel</button><button type="button" class="apply" onclick={() => void apply()} disabled={saving}>Apply changes</button></footer></div></div>
{/if}

{#snippet TreeItem(item: TreeEntry, activePath: string | undefined)}
  {#if item.isDir}<details open><summary><MaterialIcon name="folder" size={15} />{item.name}</summary><div class="tree-children">{#each item.children ?? [] as child (child.path)}{@render TreeItem(child, activePath)}{/each}</div></details>
  {:else}<button type="button" class:active={activePath === item.path} onclick={() => requestSelect(item.path)} oncontextmenu={(event) => openNoteMenu(event, item.path)}><MaterialIcon name="description" size={15} />{item.name}</button>{/if}
{/snippet}

<style>
  .notes-shell { display:grid; grid-template-columns:250px minmax(0,1fr) 330px; height:100%; min-height:0; background:var(--bg); color:var(--text); transition:grid-template-columns .18s ease; }.notes-shell.tree-collapsed { grid-template-columns:46px minmax(0,1fr) 330px; }.notes-shell.context-collapsed { grid-template-columns:250px minmax(0,1fr) 46px; }.notes-shell.tree-collapsed.context-collapsed { grid-template-columns:46px minmax(0,1fr) 46px; }
  .notes-tree,.note-context { min-width:0; background:var(--bg-sidebar); padding:12px 10px; overflow:auto; }.notes-tree { border-right:1px solid var(--border-subtle); }.note-context { border-left:1px solid var(--border-subtle); display:flex; flex-direction:column; gap:13px; }
  .notes-heading,.notes-heading div,.notes-heading button,.notes-search,.editor-header,.editor-controls,.context-heading,.context-heading > div,.review-modal header,.review-modal footer { display:flex; align-items:center; }.notes-heading { justify-content:space-between; min-height:28px; padding:0 3px 10px; font-size:13px; font-weight:700; }.notes-heading div,.editor-controls { gap:4px; }.notes-heading button,.context-heading button,.review-modal button { display:grid; place-items:center; border:0; background:transparent; color:var(--text-muted); cursor:pointer; }.notes-heading button,.context-heading button { width:27px; height:27px; }.notes-heading button:hover,.context-heading button:hover { background:var(--bg-hover); color:var(--text); }
  .notes-search { gap:6px; padding:8px 9px; background:var(--bg-element); color:var(--text-muted); }.notes-search input,.new-note input { width:100%; border:0; outline:0; background:transparent; color:var(--text); font-size:12px; }.new-note { display:flex; gap:4px; margin:8px 0; padding:5px 7px; background:var(--bg-element); }.new-note button,.note-menu button { border:0; background:transparent; color:var(--text); font-size:12px; cursor:pointer; }.new-note button { padding:3px 5px; }.tree-list { margin-top:10px; font-size:12px; }.tree-list button,summary { display:flex; align-items:center; gap:7px; width:100%; border:0; padding:6px; background:transparent; color:var(--text-muted); text-align:left; cursor:pointer; }summary { list-style:none; }summary::-webkit-details-marker { display:none; }.tree-list button:hover,.tree-list button.active { background:var(--bg-hover); color:var(--text); }.tree-children { margin-left:10px; }.collapsed-new { display:grid; place-items:center; width:26px; height:26px; margin:4px 0 0; border:0; background:transparent; color:var(--text-muted); cursor:pointer; }.collapsed-new:hover { color:var(--text); }
  .note-editor { min-width:0; display:flex; flex-direction:column; padding:19px clamp(26px,7vw,112px) 14px; overflow:hidden; }.editor-header { justify-content:space-between; max-width:768px; width:100%; margin:0 auto; color:var(--text-muted); font-size:11px; }.breadcrumb { display:flex; align-items:center; gap:6px; min-width:0; }.breadcrumb span { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }.editor-controls button { display:grid; place-items:center; width:27px; height:27px; border:0; background:transparent; color:var(--text-muted); cursor:pointer; }.editor-controls button:hover { background:var(--bg-hover); color:var(--text); }.draft-status { font-size:11px; }
  .document-canvas { display:flex; flex:1; flex-direction:column; width:100%; max-width:768px; min-height:0; margin:28px auto 0; }.document-title { width:100%; margin:0 0 18px; border:0; outline:0; background:transparent; color:var(--text); font:700 clamp(30px,4vw,42px)/1.15 system-ui,sans-serif; letter-spacing:-.04em; }.markdown-tools { display:flex; align-items:center; gap:2px; width:max-content; max-width:100%; margin:0 0 14px; padding:3px; overflow:auto; background:var(--bg-element); }.markdown-tools button { flex:0 0 auto; border:0; background:transparent; color:var(--text-muted); padding:5px 8px; font-size:11px; cursor:pointer; }.markdown-tools button:hover { background:var(--bg-hover); color:var(--text); }.document-canvas textarea { flex:1; min-height:0; width:100%; resize:none; border:0; outline:0; background:transparent; color:var(--text); font:16px/1.82 system-ui,sans-serif; tab-size:2; }.document-canvas textarea::placeholder { color:var(--text-muted); }.editor-stats { display:flex; gap:12px; max-width:768px; width:100%; margin:10px auto 0; color:var(--text-muted); font-size:11px; }
  .context-heading { justify-content:space-between; gap:8px; min-height:28px; }.context-heading > div { gap:7px; }.context-heading h2 { margin:0; font-size:13px; }.note-outline { display:grid; gap:1px; max-height:158px; overflow:auto; padding:8px 0; border-top:1px solid var(--border-subtle); border-bottom:1px solid var(--border-subtle); }.note-outline > span { padding:0 7px 4px; color:var(--text-muted); font-size:10px; font-weight:700; letter-spacing:.06em; text-transform:uppercase; }.note-outline button { display:block; overflow:hidden; padding:5px 7px; border:0; background:transparent; color:var(--text-muted); font-size:11px; line-height:1.35; text-align:left; text-overflow:ellipsis; white-space:nowrap; cursor:pointer; }.note-outline button:hover { background:var(--bg-hover); color:var(--text); }
  .note-chat { flex:1; min-height:0; overflow:auto; display:flex; flex-direction:column; gap:14px; padding:3px 1px; }.chat-empty { display:grid; place-items:center; gap:10px; min-height:100%; margin:0; color:var(--text-muted); text-align:center; font-size:12px; line-height:1.6; }.chat-empty p { margin:0; }.chat-orb { display:grid; place-items:center; width:30px; height:30px; background:var(--bg-element); color:var(--text); }.note-message { align-self:flex-start; max-width:94%; color:var(--text); font-size:13px; line-height:1.6; overflow-wrap:anywhere; }.note-message.user { align-self:flex-end; padding:9px 11px; background:var(--bg-element); }.note-message > span { display:block; margin-bottom:5px; color:var(--text-muted); font-size:10px; font-weight:700; letter-spacing:.05em; text-transform:uppercase; }.note-message p,.note-message :global(p) { margin:0 0 8px; }.note-message :global(p:last-child) { margin-bottom:0; }.note-message :global(pre) { overflow:auto; padding:9px; background:var(--bg-element); }.note-message :global(code) { font-family:ui-monospace,SFMono-Regular,Menlo,monospace; }.note-composer { display:flex; gap:7px; padding:9px; background:var(--bg-element); }.note-composer textarea { min-height:42px; flex:1; resize:none; border:0; outline:0; background:transparent; color:var(--text); font:12px/1.45 system-ui,sans-serif; }.note-composer button { display:grid; place-items:center; align-self:flex-end; width:28px; height:28px; border:0; background:var(--text); color:var(--bg); cursor:pointer; }.note-composer button:disabled { opacity:.35; cursor:default; }
  .empty { padding:12px 6px; color:var(--text-muted); font-size:12px; }.empty-editor { display:grid; place-content:center; justify-items:center; flex:1; text-align:center; }.empty-editor h1 { margin:10px 0 4px; }.empty-editor p,.notes-error { color:var(--text-muted); font-size:12px; }.empty-editor p { margin:0; }.notes-error { margin:8px 0 0; color:var(--danger); }
  .note-menu { position:fixed; z-index:90; min-width:152px; padding:4px; border:1px solid var(--border-strong); background:var(--bg-sidebar); box-shadow:0 12px 32px rgba(0,0,0,.28); }.note-menu button { display:flex; align-items:center; gap:7px; width:100%; padding:7px 8px; text-align:left; }.note-menu button:hover { background:var(--bg-hover); }
  .modal-backdrop { position:fixed; inset:0; z-index:100; display:grid; place-items:center; padding:24px; background:rgba(0,0,0,.48); }.review-modal { width:min(920px,100%); max-height:min(700px,calc(100vh - 48px)); display:flex; flex-direction:column; border:1px solid var(--border-strong); background:var(--bg); box-shadow:0 16px 48px rgba(0,0,0,.3); }.review-modal header,.review-modal footer { justify-content:space-between; padding:15px 18px; border-bottom:1px solid var(--border-subtle); }.review-modal h2,.review-modal p { margin:0; }.review-modal h2 { font-size:16px; }.review-modal header p { margin-top:3px; color:var(--text-muted); font-size:11px; }.review-modal footer { border-bottom:0; border-top:1px solid var(--border-subtle); }.review-modal footer button { padding:7px 10px; }.review-modal .apply { background:var(--accent); color:#fff; }.diff { display:grid; grid-template-columns:1fr 1fr; min-height:0; overflow:auto; }.diff > div { min-width:0; padding:14px; }.diff > div + div { border-left:1px solid var(--border-subtle); }.diff h3 { margin:0 0 8px; color:var(--text-muted); font-size:12px; }.diff pre { margin:0; white-space:pre-wrap; overflow-wrap:anywhere; font:12px/1.5 ui-monospace,SFMono-Regular,Menlo,monospace; }
  .note-actions { display:flex; gap:6px; padding:8px 0; border-bottom:1px solid var(--border-subtle); }.note-actions button { display:flex; align-items:center; gap:5px; flex:1; padding:6px 8px; border:0; background:var(--bg-element); color:var(--text); font-size:11px; cursor:pointer; }.note-actions button:disabled { opacity:.45; cursor:default; }.note-actions button:hover:not(:disabled) { background:var(--bg-hover); }
  .task-suggestions { display:flex; flex-direction:column; gap:6px; padding:10px; background:var(--bg-element); border-radius:8px; margin:8px 0; }.suggestions-header { display:flex; align-items:center; justify-content:space-between; font-size:11px; color:var(--text-muted); }.suggestions-header span { font-weight:600; text-transform:uppercase; letter-spacing:.05em; }.suggestions-header button { border:0; background:transparent; color:var(--text-muted); font-size:11px; cursor:pointer; }.suggestions-header button:hover { color:var(--text); }.task-row { display:flex; align-items:flex-start; gap:8px; font-size:12px; color:var(--text); cursor:pointer; }.task-row input { margin-top:3px; }.task-row span { flex:1; }.suggestions-footer { display:flex; justify-content:flex-end; gap:8px; margin-top:4px; }.suggestions-footer button { border:0; padding:6px 10px; border-radius:6px; background:var(--bg-hover); color:var(--text); font-size:11px; cursor:pointer; }.suggestions-footer button.apply { background:var(--accent); color:#fff; }.suggestions-footer button:disabled { opacity:.45; cursor:default; }
  .move-body { padding:18px; }.move-body label { display:block; font-size:12px; color:var(--text-muted); }.move-body input { width:100%; margin-top:6px; padding:8px; border:1px solid var(--border-subtle); border-radius:6px; background:var(--bg-element); color:var(--text); font-size:13px; }
  .tree-list details { margin:0; }.tree-list summary { list-style:none; cursor:pointer; font-weight:600; color:var(--text); }.tree-list summary::-webkit-details-marker { display:none; }.tree-list .tree-children { margin-left:12px; border-left:1px solid var(--border-subtle); padding-left:6px; }
  .calendar-toggle { display:flex; align-items:center; gap:7px; width:100%; margin-top:10px; padding:6px; border:0; border-top:1px solid var(--border-subtle); background:transparent; color:var(--text-muted); font-size:12px; text-align:left; cursor:pointer; }.calendar-toggle:hover { color:var(--text); }
  .calendar-list { display:flex; flex-direction:column; gap:4px; max-height:180px; overflow:auto; padding:4px 0; font-size:11px; }.calendar-event { display:flex; align-items:center; justify-content:space-between; gap:6px; padding:5px 6px; color:var(--text); }.calendar-event div { display:flex; flex-direction:column; min-width:0; }.calendar-title { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }.calendar-time { color:var(--text-muted); font-size:10px; }.calendar-event button { display:grid; place-items:center; width:24px; height:24px; flex-shrink:0; border:0; background:transparent; color:var(--text-muted); cursor:pointer; }.calendar-event button:hover { background:var(--bg-hover); color:var(--text); }
  @media (max-width:1080px) { .notes-shell,.notes-shell.tree-collapsed { grid-template-columns:230px minmax(0,1fr); }.notes-shell.context-collapsed,.notes-shell.tree-collapsed.context-collapsed { grid-template-columns:230px minmax(0,1fr); }.note-context { display:none; } }
  @media (max-width:620px) { .notes-shell,.notes-shell.tree-collapsed { grid-template-columns:1fr; }.notes-tree { display:none; }.note-editor { padding:16px; }.document-canvas { margin-top:20px; }.editor-stats span:nth-last-child(-n+2) { display:none; }.diff { grid-template-columns:1fr; }.diff > div + div { border-left:0; border-top:1px solid var(--border-subtle); } }
</style>
