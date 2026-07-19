<script lang="ts">
  import { onMount } from "svelte";
  import { app, showToast } from "$lib/app.svelte";
  import { chatProviderConfig } from "$lib/chat-provider";
  import { chatSystemPrompt } from "$lib/chat-system-prompt";
  import { renderMarkdown } from "$lib/markdown";
  import { editableHtmlToMarkdown, markdownToEditableHtml } from "$lib/notes-markdown";
  import {
    chatCompletion,
    createNote,
    createTask,
    dictationStart,
    dictationStop,
    extractNoteTasks,
    getNote,
    listNotesTree,
    moveNote,
    renameNote,
    searchNotes,
    summarizeNote,
    type NoteTreeItem,
    type VaultNote,
  } from "$lib/tauri";
  import MaterialIcon from "./MaterialIcon.svelte";

  type TreeEntry = { name: string; path: string; isDir: boolean; children?: TreeEntry[] };
  type NoteChatMessage = { role: "user" | "assistant"; text: string };
  type NoteMenu = { path: string; x: number; y: number };

  let notes = $state<NoteTreeItem[]>([]);
  let tree = $derived(buildTree(notes));
  let selected = $state<VaultNote | null>(null);
  let content = $state("");
  let results = $state<VaultNote[]>([]);
  let newPath = $state("");
  let renamePath = $state("");
  let renameTitle = $state("");
  let noteMenu = $state<NoteMenu | null>(null);
  let noteMenuFolder = $state<string | null>(null);
  let creating = $state(false);
  let newFolder = $state("");
  let moveTarget = $state("");
  let moveSource = $state("");
  let pendingTasks = $state<string[]>([]);
  let selectedTasks = $state<boolean[]>([]);
  let loading = $state(true);
  let error = $state("");
  let draftStatus = $state("");
  let sidebarCollapsed = $state(false);
  let draftTimer: number | undefined;
  let noteChat = $state<NoteChatMessage[]>([]);
  let asking = $state(false);
  let summarizing = $state(false);
  let extractingTasks = $state(false);
  let noteEditor = $state<HTMLDivElement>();
  let renameInput = $state<HTMLInputElement>();
  let editRecording = $state(false);
  let voiceSelection = $state<Range | null>(null);
  let wordCount = $derived(content.trim() ? content.trim().split(/\s+/).length : 0);
  let lineCount = $derived(content ? content.split("\n").length : 0);
  let latestNoteResponse = $derived(noteChat.filter((message) => message.role === "assistant").at(-1));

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
      app.globalSearchQuery = "";
      results = [];
      noteChat = [];
      draftStatus = content === selected.body ? "Saved locally" : "Local draft restored";
      queueMicrotask(loadEditor);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not open note.";
    }
  }

  function requestSelect(path: string) {
    noteMenu = null;
    if (path === selected?.path) return;
    void select(path);
  }

  async function runSearch() {
    const query = app.globalSearchQuery.trim();
    if (!query) { results = []; return; }
    try {
      results = (await searchNotes(query, 100)).map((hit) => ({ ...hit.note, body: "" }));
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not search notes.";
    }
  }

  $effect(() => {
    if (app.screen === "workspace" && app.workspaceView === "notes") {
      app.globalSearchQuery;
      void runSearch();
    }
  });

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
      queueMicrotask(loadEditor);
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
      queueMicrotask(loadEditor);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not create folder.";
    } finally {
      creating = false;
    }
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

  function loadEditor() {
    if (!noteEditor) return;
    noteEditor.innerHTML = markdownToEditableHtml(content);
    noteEditor.focus();
  }

  function syncEditor() {
    transformInlineMarkdown();
    if (noteEditor) content = editableHtmlToMarkdown(noteEditor.innerHTML);
  }

  function transformInlineMarkdown() {
    const selection = window.getSelection();
    if (!selection?.rangeCount || !selection.isCollapsed) return;
    const range = selection.getRangeAt(0);
    if (range.startContainer.nodeType !== Node.TEXT_NODE || range.startContainer.parentElement?.closest("code,pre")) return;
    const node = range.startContainer as Text;
    const before = node.data.slice(0, range.startOffset);
    const match = before.match(/(\*\*([^*\n]+)\*\*|(?<!\*)\*([^*\n]+)\*|`([^`\n]+)`|~~([^~\n]+)~~)$/);
    if (!match) return;
    const tag = match[2] ? "strong" : match[3] ? "em" : match[4] ? "code" : "del";
    const formatted = document.createElement(tag);
    formatted.textContent = match[2] ?? match[3] ?? match[4] ?? match[5];
    const parent = node.parentNode;
    if (!parent) return;
    const start = before.length - match[0].length;
    const tail = document.createTextNode(node.data.slice(range.startOffset));
    if (start) parent.insertBefore(document.createTextNode(node.data.slice(0, start)), node);
    parent.insertBefore(formatted, node);
    parent.insertBefore(tail, node);
    node.remove();
    const next = document.createRange();
    next.setStart(tail, 0);
    next.collapse(true);
    selection.removeAllRanges();
    selection.addRange(next);
  }

  function formatSelection(command: string, value?: string) {
    if (!noteEditor) return;
    noteEditor.focus();
    document.execCommand(command, false, value);
    syncEditor();
  }

  function blockFormat(tag: "h1" | "h2" | "blockquote" | "pre") {
    formatSelection("formatBlock", `<${tag}>`);
  }

  function transformBlock(event: KeyboardEvent) {
    if (event.key !== " ") return;
    const selection = window.getSelection();
    const node = selection?.anchorNode;
    const block = node?.parentElement?.closest("p,div");
    const marker = block?.textContent?.trim();
    const tag = marker === "#" ? "h1" : marker === "##" ? "h2" : marker === ">" ? "blockquote" : marker === "-" || marker === "*" ? "ul" : /^1\.$/.test(marker ?? "") ? "ol" : null;
    if (!block || !tag) return;
    event.preventDefault();
    const replacement = tag === "ul" || tag === "ol" ? document.createElement("li") : document.createElement(tag);
    replacement.innerHTML = "<br>";
    if (tag === "ul" || tag === "ol") {
      const list = document.createElement(tag);
      list.append(replacement);
      block.replaceWith(list);
    } else {
      block.replaceWith(replacement);
    }
    const range = document.createRange();
    range.setStart(replacement, 0);
    range.collapse(true);
    selection?.removeAllRanges();
    selection?.addRange(range);
    syncEditor();
  }

  function handleEditorKeydown(event: KeyboardEvent) {
    transformBlock(event);
    if (!(event.metaKey || event.ctrlKey)) return;
    const key = event.key.toLowerCase();
    const withShift = event.shiftKey;
    if (key === "s") {
      event.preventDefault();
      draftStatus = "Local draft saved";
    } else if (key === "b" && !withShift) {
      event.preventDefault();
      formatSelection("bold");
    } else if (key === "i" && !withShift) {
      event.preventDefault();
      formatSelection("italic");
    } else if (key === "`" && withShift) {
      event.preventDefault();
      blockFormat("pre");
    } else if (key === "l" && withShift) {
      event.preventDefault();
      formatSelection("insertUnorderedList");
    } else if (key === ">" && withShift) {
      event.preventDefault();
      blockFormat("blockquote");
    } else if (key === "h" && withShift) {
      event.preventDefault();
      blockFormat("h1");
    } else if (key === "p" && withShift) {
      event.preventDefault();
    } else if (key === "1" && event.altKey) {
      event.preventDefault();
      blockFormat("h1");
    } else if (key === "2" && event.altKey) {
      event.preventDefault();
      blockFormat("h2");
    } else if (key === "3" && event.altKey) {
      event.preventDefault();
      formatSelection("formatBlock", "<h3>");
    }
  }

  function updateSelection() {
    const selection = window.getSelection();
    if (selection?.rangeCount && noteEditor?.contains(selection.anchorNode)) voiceSelection = selection.getRangeAt(0).cloneRange();
  }

  async function startVoiceEdit() {
    if (!noteEditor) return;
    updateSelection();
    if (!voiceSelection || voiceSelection.collapsed) {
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
    try {
      const range = voiceSelection;
      if (!range) return;
      const instruction = await dictationStop();
      const selectedText = range.toString();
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
      const selection = window.getSelection();
      selection?.removeAllRanges();
      selection?.addRange(range);
      range.deleteContents();
      const text = document.createTextNode(replacement);
      range.insertNode(text);
      range.setStartAfter(text);
      range.collapse(true);
      selection?.removeAllRanges();
      selection?.addRange(range);
      syncEditor();
    } catch (cause) {
      showToast(cause instanceof Error ? cause.message : "Voice edit failed");
    }
  }

  async function askNote(question: string) {
    if (!selected || !question || asking) return;
    const user = { role: "user" as const, text: question };
    noteChat = [...noteChat, user];
    asking = true;
    try {
      const { provider, key, endpoint, model } = chatProviderConfig(app.settings, app.providerKeys, app.providerModels, "notes");
      if (!provider || (!key && provider !== "grok") || !model) throw new Error("Connect a chat provider in Settings → Providers.");
      const noteBody = content.length > 24000 ? `${content.slice(0, 24000)}\n\n[Note truncated]` : content;
      const result = await chatCompletion({
        threadId: `note-${selected.path}`,
        messages: [
          { role: "system", content: `${chatSystemPrompt(app.settings.systemPrompt)}\n\nYou are discussing the current local note. Answer from it when possible. Suggest edits, but never claim the note changed.` },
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
    } catch (cause) {
      showToast(cause instanceof Error ? cause.message : "Note chat failed");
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
      queueMicrotask(loadEditor);
      noteChat = [...noteChat, { role: "assistant", text: "Summary inserted at the end of the note." }];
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
    pendingTasks = [];
    selectedTasks = [];
  }

  function clearPendingTasks() {
    pendingTasks = [];
    selectedTasks = [];
  }

  function titleFor(path: string) { return path.split("/").at(-1)?.replace(/\.md$/i, "") || "Untitled"; }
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

  $effect(() => {
    const path = app.openNotePath;
    if (!path || selected?.path === path) return;
    app.openNotePath = "";
    void refresh().then(() => select(path)).catch((cause) => { showToast(cause instanceof Error ? cause.message : "Could not open note"); });
  });

  $effect(() => {
    const question = app.noteAssistantPrompt.trim();
    if (!question) return;
    app.noteAssistantPrompt = "";
    if (!selected) {
      showToast("Open a note before asking Omi");
      return;
    }
    void askNote(question);
  });

  onMount(() => { void refresh(); return () => { if (draftTimer) clearTimeout(draftTimer); }; });
</script>

<svelte:window onclick={() => { noteMenu = null; noteMenuFolder = null; }} onkeydown={(event) => { if (event.key === "Escape") { noteMenu = null; noteMenuFolder = null; cancelRename(); cancelMove(); clearPendingTasks(); } }} />

<div class:tree-collapsed={sidebarCollapsed} class="notes-shell">
  <aside class="notes-tree" aria-label="Note files">
    <div class="notes-heading">
      {#if !sidebarCollapsed}<span>Notes</span>{/if}
      <div><button type="button" aria-label={sidebarCollapsed ? "Expand notes" : "Collapse notes"} onclick={() => { sidebarCollapsed = !sidebarCollapsed; }}><MaterialIcon name={sidebarCollapsed ? "right_panel_open" : "left_panel_close"} size={17} /></button>{#if !sidebarCollapsed}<button type="button" aria-label="New folder" onclick={() => { newFolder = "New folder"; }}><MaterialIcon name="create_new_folder" size={17} /></button><button type="button" aria-label="New note" onclick={() => { newPath = "Untitled.md"; }}><MaterialIcon name="note_add" size={17} /></button>{/if}</div>
    </div>
    {#if !sidebarCollapsed}

      {#if newFolder}<form class="new-note" onsubmit={(event) => { event.preventDefault(); void createFolder(); }}><input bind:value={newFolder} aria-label="New folder name" /><button type="submit" disabled={creating}>Create</button></form>{/if}
      {#if newPath}<form class="new-note" onsubmit={(event) => { event.preventDefault(); void create(); }}><input bind:value={newPath} aria-label="New note path" /><button type="submit" disabled={creating}>Create</button></form>{/if}
      <div class="tree-list">
        {#if app.globalSearchQuery.trim()}{#each results as note (note.path)}<button type="button" class:active={selected?.path === note.path} onclick={() => requestSelect(note.path)} oncontextmenu={(event) => openNoteMenu(event, note.path)}><MaterialIcon name="description" size={15} />{note.title || titleFor(note.path)}</button>{/each}
        {:else if loading}<div class="empty">Loading notes…</div>
        {:else}{#each tree as item (item.path)}{@render TreeItem(item, selected?.path)}{/each}{#if !tree.length}<div class="empty">Create your first note.</div>{/if}{/if}
      </div>
    {:else}
      <button class="collapsed-new" type="button" aria-label="New note" onclick={() => { sidebarCollapsed = false; newPath = "Untitled.md"; }}><MaterialIcon name="note_add" size={18} /></button>
    {/if}
  </aside>

  <main class="note-editor">
    {#if selected}
      <header class="editor-header">
        <div class="breadcrumb"><MaterialIcon name="description" size={15} /><span>{selected.path}</span></div>
        <div class="editor-controls"><span class="draft-status">{draftStatus}</span></div>
      </header>
      <div class="document-canvas">
        {#if renamePath === selected.path}<input class="document-title" bind:this={renameInput} bind:value={renameTitle} aria-label="Note title" onkeydown={(event) => { if (event.key === "Enter") void commitRename(); if (event.key === "Escape") cancelRename(); }} onblur={() => void commitRename()} />
        {:else}<h1 class="document-title" ondblclick={() => void beginRename(selected!.path)}>{selected.title || titleFor(selected.path)}</h1>{/if}
        <div class="markdown-tools" aria-label="Formatting tools"><button type="button" onclick={() => blockFormat("h1")}>H1</button><button type="button" onclick={() => blockFormat("h2")}>H2</button><button type="button" onclick={() => formatSelection("bold")}>Bold</button><button type="button" onclick={() => formatSelection("italic")}>Italic</button><button type="button" onclick={() => formatSelection("insertUnorderedList")}>List</button><button type="button" onclick={() => blockFormat("blockquote")}>Quote</button><button type="button" onclick={() => blockFormat("pre")}>Code</button><button type="button" disabled={!selected} onclick={() => void (editRecording ? stopVoiceEdit() : startVoiceEdit())} aria-label={editRecording ? "Stop voice edit" : "Edit selection with voice"}>{editRecording ? "Stop" : "Voice edit"}</button><button type="button" onclick={() => void summarize()} disabled={summarizing} aria-label="Summarize note">Summary</button><button type="button" onclick={() => void extractTasks()} disabled={extractingTasks} aria-label="Extract tasks">Tasks</button></div>
        <div bind:this={noteEditor} contenteditable="true" role="textbox" aria-multiline="true" tabindex="0" aria-label={`Edit ${selected.title || titleFor(selected.path)}`} data-placeholder="Start typing…" spellcheck="true" class="editor-pane" oninput={syncEditor} onkeydown={handleEditorKeydown} onselect={updateSelection} onmouseup={updateSelection} onkeyup={updateSelection}></div>
      </div>
      <div class="note-assistant" aria-label="Chat with note">
        {#if pendingTasks.length}
          <section class="task-suggestions" aria-label="Suggested tasks">
            <div class="suggestions-header"><span>Suggested tasks</span><button type="button" onclick={() => selectAllTasks(true)} aria-label="Select all">All</button><button type="button" onclick={() => selectAllTasks(false)} aria-label="Select none">None</button></div>
            {#each pendingTasks as task, index (`task-${index}`)}<label class="task-row"><input type="checkbox" bind:checked={selectedTasks[index]} aria-label="Select task" /><span>{task}</span></label>{/each}
            <div class="suggestions-footer"><button type="button" class="apply" onclick={() => void addSelectedTasks()} disabled={!selectedTasks.some(Boolean)}>Add selected</button><button type="button" onclick={clearPendingTasks}>Ignore</button></div>
          </section>
        {/if}
        {#if latestNoteResponse || asking}
          <article class="note-response" aria-live="polite"><header><span><MaterialIcon name="auto_awesome" size={14} />Omi</span>{#if asking}<MaterialIcon name="progress_activity" size={15} />{/if}</header>{#if latestNoteResponse}<div>{@html renderMarkdown(latestNoteResponse.text)}</div>{:else}<p>Thinking about this note…</p>{/if}</article>
        {/if}
      </div>
      <footer class="editor-stats"><span>{wordCount} words</span><span>{lineCount} lines</span><span>Markdown</span><span>{draftStatus}</span></footer>
    {:else}<div class="empty-editor"><MaterialIcon name="sticky_note_2" size={30} /><h1>Your local vault</h1><p>Open a note or create one to start writing.</p></div>{/if}
    {#if error}<p class="notes-error" role="alert">{error}</p>{/if}
  </main>

</div>

{#if noteMenu}
  <div class="note-menu" role="presentation" style={`left:${noteMenu.x}px;top:${noteMenu.y}px`} onpointerdown={(event) => event.stopPropagation()}><button type="button" onclick={() => void beginRename(noteMenu!.path)}><MaterialIcon name="edit" size={15} />Rename note</button><button type="button" onclick={() => { moveSource = noteMenu!.path; moveTarget = noteMenu!.path.split("/").slice(0, -1).join("/"); noteMenu = null; }}><MaterialIcon name="drive_file_move" size={15} />Move to folder</button><button type="button" onclick={() => { newPath = "Untitled.md"; noteMenu = null; }}><MaterialIcon name="note_add" size={15} />New note</button></div>
{/if}

{#if moveSource}
  <div class="modal-backdrop" role="presentation"><div class="review-modal" role="dialog" aria-modal="true" aria-labelledby="move-title"><header><div><h2 id="move-title">Move note</h2><p>{moveSource}</p></div><button type="button" aria-label="Close" onclick={cancelMove}><MaterialIcon name="close" size={18} /></button></header><div class="move-body"><label>Destination folder<input bind:value={moveTarget} aria-label="Destination folder" placeholder="e.g. work/projects" /></label></div><footer><button type="button" onclick={cancelMove}>Cancel</button><button type="button" class="apply" onclick={() => void commitMove()}>Move</button></footer></div></div>
{/if}

{#snippet TreeItem(item: TreeEntry, activePath: string | undefined)}
  {#if item.isDir}<details open><summary><MaterialIcon name="folder" size={15} />{item.name}</summary><div class="tree-children">{#each item.children ?? [] as child (child.path)}{@render TreeItem(child, activePath)}{/each}</div></details>
  {:else}<button type="button" class:active={activePath === item.path} onclick={() => requestSelect(item.path)} oncontextmenu={(event) => openNoteMenu(event, item.path)}><MaterialIcon name="description" size={15} />{item.name}</button>{/if}
{/snippet}

<style>
  .notes-shell { display:grid; grid-template-columns:250px minmax(0,1fr); height:100%; min-height:0; background:var(--bg); color:var(--text); transition:grid-template-columns .18s ease; }.notes-shell.tree-collapsed { grid-template-columns:46px minmax(0,1fr); }
  .notes-tree { min-width:0; padding:12px 10px; overflow:auto; border-right:1px solid var(--border-subtle); background:var(--bg-sidebar); }
  .notes-heading,.notes-heading div,.notes-heading button,.editor-header,.editor-controls,.review-modal header,.review-modal footer { display:flex; align-items:center; }.notes-heading { justify-content:space-between; min-height:28px; padding:0 3px 10px; font-size:13px; font-weight:700; }.notes-heading div,.editor-controls { gap:4px; }.notes-heading button,.review-modal button { display:grid; place-items:center; border:0; background:transparent; color:var(--text-muted); cursor:pointer; }.notes-heading button { width:27px; height:27px; }.notes-heading button:hover { background:var(--bg-hover); color:var(--text); }
  .new-note input { width:100%; border:0; outline:0; background:transparent; color:var(--text); font-size:12px; }.new-note { display:flex; gap:4px; margin:8px 0; padding:5px 7px; background:var(--bg-element); }.new-note button,.note-menu button { border:0; background:transparent; color:var(--text); font-size:12px; cursor:pointer; }.new-note button { padding:3px 5px; }.tree-list { margin-top:10px; font-size:12px; }.tree-list button,summary { display:flex; align-items:center; gap:7px; width:100%; border:0; padding:6px; background:transparent; color:var(--text-muted); text-align:left; cursor:pointer; }summary { list-style:none; }summary::-webkit-details-marker { display:none; }.tree-list button:hover,.tree-list button.active { background:var(--bg-hover); color:var(--text); }.tree-children { margin-left:10px; }.collapsed-new { display:grid; place-items:center; width:26px; height:26px; margin:4px 0 0; border:0; background:transparent; color:var(--text-muted); cursor:pointer; }.collapsed-new:hover { color:var(--text); }
  .note-editor { position:relative; min-width:0; display:flex; flex-direction:column; padding:19px clamp(26px,7vw,112px) 14px; overflow:hidden; }.editor-header { justify-content:space-between; max-width:768px; width:100%; margin:0 auto; color:var(--text-muted); font-size:11px; }.breadcrumb { display:flex; align-items:center; gap:6px; min-width:0; }.breadcrumb span { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }.draft-status { font-size:11px; }
  .document-canvas { display:flex; flex:1; flex-direction:column; width:100%; max-width:768px; min-height:0; margin:28px auto 0; padding-bottom:70px; box-sizing:border-box; }.document-title { width:100%; margin:0 0 18px; border:0; outline:0; background:transparent; color:var(--text); font:700 clamp(30px,4vw,42px)/1.15 system-ui,sans-serif; letter-spacing:-.04em; }.markdown-tools { display:flex; align-items:center; gap:2px; width:max-content; max-width:100%; margin:0 0 14px; padding:3px; overflow:auto; background:var(--bg-element); border-radius:8px; }.markdown-tools button { flex:0 0 auto; border:0; border-radius:5px; background:transparent; color:var(--text-muted); padding:5px 8px; font-size:11px; cursor:pointer; }.markdown-tools button:hover { background:var(--bg-hover); color:var(--text); }.editor-pane { flex:1; min-height:0; width:100%; overflow:auto; outline:0; color:var(--text); font:16px/1.82 system-ui,sans-serif; tab-size:2; }.editor-pane:empty::before { color:var(--text-muted); content:attr(data-placeholder); pointer-events:none; }.editor-pane :global(h1),.editor-pane :global(h2),.editor-pane :global(h3),.editor-pane :global(p),.editor-pane :global(pre),.editor-pane :global(ul),.editor-pane :global(ol) { margin:0 0 .75em; }.editor-pane :global(pre) { padding:10px; background:var(--bg-element); overflow:auto; }.editor-stats { display:flex; gap:12px; max-width:768px; width:100%; margin:10px auto 0; color:var(--text-muted); font-size:11px; }
  .note-assistant { position:fixed; z-index:40; bottom:78px; left:50%; display:grid; gap:8px; width:min(560px,calc(100% - 32px)); transform:translateX(-50%); }.note-response,.task-suggestions { border:1px solid var(--border-subtle); border-radius:16px; background:var(--bg-element); box-shadow:0 8px 24px rgba(0,0,0,.12); }.note-response { max-height:220px; overflow:auto; padding:12px 14px; color:var(--text); font-size:13px; line-height:1.6; }.note-response header { display:flex; align-items:center; justify-content:space-between; margin-bottom:7px; color:var(--text-muted); font-size:10px; font-weight:700; letter-spacing:.06em; text-transform:uppercase; }.note-response header span { display:flex; align-items:center; gap:5px; }.note-response p,.note-response :global(p) { margin:0 0 8px; }.note-response :global(p:last-child) { margin-bottom:0; }.note-response :global(pre) { overflow:auto; padding:9px; border-radius:7px; background:var(--bg); }.note-response :global(code) { font-family:ui-monospace,SFMono-Regular,Menlo,monospace; }
  .empty { padding:12px 6px; color:var(--text-muted); font-size:12px; }.empty-editor { display:grid; place-content:center; justify-items:center; flex:1; text-align:center; }.empty-editor h1 { margin:10px 0 4px; }.empty-editor p,.notes-error { color:var(--text-muted); font-size:12px; }.empty-editor p { margin:0; }.notes-error { margin:8px 0 0; color:var(--danger); }
  .note-menu { position:fixed; z-index:90; min-width:152px; padding:4px; border:1px solid var(--border-strong); background:var(--bg-sidebar); box-shadow:0 12px 32px rgba(0,0,0,.28); }.note-menu button { display:flex; align-items:center; gap:7px; width:100%; padding:7px 8px; text-align:left; }.note-menu button:hover { background:var(--bg-hover); }
  .modal-backdrop { position:fixed; inset:0; z-index:100; display:grid; place-items:center; padding:24px; background:rgba(0,0,0,.48); }.review-modal { width:min(920px,100%); max-height:min(700px,calc(100vh - 48px)); display:flex; flex-direction:column; border:1px solid var(--border-strong); background:var(--bg); box-shadow:0 16px 48px rgba(0,0,0,.3); }.review-modal header,.review-modal footer { justify-content:space-between; padding:15px 18px; border-bottom:1px solid var(--border-subtle); }.review-modal h2,.review-modal p { margin:0; }.review-modal h2 { font-size:16px; }.review-modal header p { margin-top:3px; color:var(--text-muted); font-size:11px; }.review-modal footer { border-bottom:0; border-top:1px solid var(--border-subtle); }.review-modal footer button { padding:7px 10px; }.review-modal .apply { background:var(--accent); color:#fff; }
  .task-suggestions { display:flex; flex-direction:column; gap:6px; padding:12px; }.suggestions-header { display:flex; align-items:center; justify-content:space-between; font-size:11px; color:var(--text-muted); }.suggestions-header span { font-weight:600; text-transform:uppercase; letter-spacing:.05em; }.suggestions-header button { border:0; background:transparent; color:var(--text-muted); font-size:11px; cursor:pointer; }.suggestions-header button:hover { color:var(--text); }.task-row { display:flex; align-items:flex-start; gap:8px; font-size:12px; color:var(--text); cursor:pointer; }.task-row input { margin-top:3px; }.task-row span { flex:1; }.suggestions-footer { display:flex; justify-content:flex-end; gap:8px; margin-top:4px; }.suggestions-footer button { border:0; padding:6px 10px; border-radius:7px; background:var(--bg-hover); color:var(--text); font-size:11px; cursor:pointer; }.suggestions-footer button.apply { background:var(--accent); color:#fff; }.suggestions-footer button:disabled { opacity:.45; cursor:default; }
  .move-body { padding:18px; }.move-body label { display:block; font-size:12px; color:var(--text-muted); }.move-body input { width:100%; margin-top:6px; padding:8px; border:1px solid var(--border-subtle); border-radius:6px; background:var(--bg-element); color:var(--text); font-size:13px; }
  .tree-list details { margin:0; }.tree-list summary { list-style:none; cursor:pointer; font-weight:600; color:var(--text); }.tree-list summary::-webkit-details-marker { display:none; }.tree-list .tree-children { margin-left:12px; border-left:1px solid var(--border-subtle); padding-left:6px; }


  @media (max-width:1080px) { .notes-shell,.notes-shell.tree-collapsed { grid-template-columns:230px minmax(0,1fr); } }
  @media (max-width:620px) { .notes-shell,.notes-shell.tree-collapsed { grid-template-columns:1fr; }.notes-tree { display:none; }.note-editor { padding:16px; }.document-canvas { margin-top:20px; }.editor-stats span:nth-last-child(-n+2) { display:none; } }
</style>
