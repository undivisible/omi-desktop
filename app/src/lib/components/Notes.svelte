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
  type SlashCommand = { id: string; label: string; hint: string; icon: string; block: "h1" | "h2" | "h3" | "blockquote" | "ul" | "ol" | "pre" | "hr" };

  let notes = $state<NoteTreeItem[]>([]);
  let notebook = $state("");
  let notebooks = $derived([...new Set(notes.map((note) => note.path.split("/").slice(0, -1).join("/")).filter(Boolean))].sort());
  let visibleTree = $derived(buildTree(notebook ? notes.filter((note) => note.path.startsWith(`${notebook}/`)) : notes));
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
  let showSlash = $state(false);
  let slashQuery = $state("");
  let slashIndex = $state(0);
  let slashPosition = $state({ top: 0, left: 0 });
  let slashBlock = $state<HTMLElement | null>(null);
  let wordCount = $derived(content.trim() ? content.trim().split(/\s+/).length : 0);
  let lineCount = $derived(content ? content.split("\n").length : 0);
  let latestNoteResponse = $derived(noteChat.filter((message) => message.role === "assistant").at(-1));
  const slashCommands: SlashCommand[] = [
    { id: "h1", label: "Heading 1", hint: "Large section heading", icon: "H1", block: "h1" },
    { id: "h2", label: "Heading 2", hint: "Medium section heading", icon: "H2", block: "h2" },
    { id: "h3", label: "Heading 3", hint: "Small section heading", icon: "H3", block: "h3" },
    { id: "ul", label: "Bullet list", hint: "Unordered list", icon: "•", block: "ul" },
    { id: "ol", label: "Numbered list", hint: "Ordered list", icon: "1.", block: "ol" },
    { id: "quote", label: "Quote", hint: "Block quotation", icon: "\"", block: "blockquote" },
    { id: "code", label: "Code block", hint: "Preformatted code", icon: "</>", block: "pre" },
    { id: "divider", label: "Divider", hint: "Horizontal rule", icon: "—", block: "hr" },
  ];
  let filteredSlashCommands = $derived(slashQuery ? slashCommands.filter((command) => `${command.id} ${command.label}`.toLowerCase().includes(slashQuery.toLowerCase())) : slashCommands);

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
      results = (await searchNotes(query, 100)).map((hit) => ({ ...hit.note, body: "" })).filter((note) => !notebook || note.path.startsWith(`${notebook}/`));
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
    if (showSlash) {
      const query = currentSlashQuery();
      if (query === null) showSlash = false;
      else { slashQuery = query; slashIndex = 0; }
    }
    transformInlineMarkdown();
    if (noteEditor) content = editableHtmlToMarkdown(noteEditor.innerHTML);
  }

  function editorBlock(node: Node | null): HTMLElement | null {
    let element = node?.nodeType === Node.TEXT_NODE ? node.parentElement : node as HTMLElement | null;
    while (element && element.parentElement !== noteEditor && element !== noteEditor) element = element.parentElement;
    return element && element !== noteEditor ? element : null;
  }

  function ensureEditorBlock(range: Range): HTMLElement | null {
    const block = editorBlock(range.startContainer);
    if (block || !noteEditor) return block;
    if (range.startContainer.nodeType === Node.TEXT_NODE && range.startContainer.parentElement === noteEditor) {
      const text = range.startContainer as Text;
      const paragraph = document.createElement("p");
      text.replaceWith(paragraph);
      paragraph.append(text);
      return paragraph;
    }
    if (range.startContainer === noteEditor) {
      const paragraph = document.createElement("p");
      paragraph.innerHTML = "<br>";
      noteEditor.append(paragraph);
      return paragraph;
    }
    return null;
  }

  function setCaret(element: HTMLElement) {
    const range = document.createRange();
    range.setStart(element.firstChild ?? element, 0);
    range.collapse(true);
    const selection = window.getSelection();
    selection?.removeAllRanges();
    selection?.addRange(range);
  }

  function currentSlashQuery(): string | null {
    if (!slashBlock) return null;
    const slash = slashBlock.textContent?.lastIndexOf("/") ?? -1;
    return slash === -1 ? null : (slashBlock.textContent ?? "").slice(slash + 1);
  }

  function openSlashMenu() {
    window.setTimeout(() => {
      const selection = window.getSelection();
      if (!selection?.rangeCount) return;
      const range = selection.getRangeAt(0);
      const block = ensureEditorBlock(range);
      if (!block) return;
      const rect = range.getBoundingClientRect();
      slashBlock = block;
      slashPosition = { top: rect.bottom + 6, left: rect.left };
      slashQuery = "";
      slashIndex = 0;
      showSlash = true;
    }, 0);
  }

  function applySlashCommand(command: SlashCommand) {
    const block = slashBlock;
    showSlash = false;
    slashBlock = null;
    slashQuery = "";
    if (!block) return;
    if (command.block === "ul" || command.block === "ol") {
      const list = document.createElement(command.block);
      const item = document.createElement("li");
      item.innerHTML = "<br>";
      list.append(item);
      block.replaceWith(list);
      setCaret(item);
    } else if (command.block === "pre") {
      const pre = document.createElement("pre");
      const code = document.createElement("code");
      code.textContent = "";
      pre.append(code);
      block.replaceWith(pre);
      setCaret(code);
    } else if (command.block === "hr") {
      const rule = document.createElement("hr");
      const paragraph = document.createElement("p");
      paragraph.innerHTML = "<br>";
      block.replaceWith(rule);
      rule.after(paragraph);
      setCaret(paragraph);
    } else {
      const next = document.createElement(command.block);
      next.innerHTML = "<br>";
      block.replaceWith(next);
      setCaret(next);
    }
    noteEditor?.focus();
    syncEditor();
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
    const selectionRange = selection?.rangeCount ? selection.getRangeAt(0) : null;
    const block = selectionRange ? ensureEditorBlock(selectionRange) : null;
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
    const nextRange = document.createRange();
    nextRange.setStart(replacement, 0);
    nextRange.collapse(true);
    selection?.removeAllRanges();
    selection?.addRange(nextRange);
    syncEditor();
  }

  function handleEditorKeydown(event: KeyboardEvent) {
    if (showSlash && filteredSlashCommands.length) {
      if (event.key === "ArrowDown") { event.preventDefault(); slashIndex = (slashIndex + 1) % filteredSlashCommands.length; return; }
      if (event.key === "ArrowUp") { event.preventDefault(); slashIndex = (slashIndex - 1 + filteredSlashCommands.length) % filteredSlashCommands.length; return; }
      if (event.key === "Enter") { event.preventDefault(); applySlashCommand(filteredSlashCommands[slashIndex]); return; }
    }
    if (showSlash && event.key === "Escape") { showSlash = false; return; }
    if (event.key === "/" && !showSlash) openSlashMenu();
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

<svelte:window onclick={() => { noteMenu = null; noteMenuFolder = null; }} onkeydown={(event) => { if (event.key === "Escape") { noteMenu = null; noteMenuFolder = null; showSlash = false; cancelRename(); cancelMove(); } }} />

<div class:tree-collapsed={sidebarCollapsed} class="notes-shell">
  <aside class="notes-tree" aria-label="Note files">
    <div class="notes-heading">
      {#if !sidebarCollapsed}<select bind:value={notebook} class="notebook-picker" aria-label="Notebook"><option value="">All notes</option>{#each notebooks as path (path)}<option value={path}>{path}</option>{/each}</select>{/if}
      <div><button type="button" aria-label={sidebarCollapsed ? "Expand notes" : "Collapse notes"} onclick={() => { sidebarCollapsed = !sidebarCollapsed; }}><MaterialIcon name={sidebarCollapsed ? "right_panel_open" : "left_panel_close"} size={17} /></button>{#if !sidebarCollapsed}<button type="button" aria-label="New folder" onclick={() => { newFolder = "New folder"; }}><MaterialIcon name="create_new_folder" size={17} /></button><button type="button" aria-label="New note" onclick={() => { newPath = "Untitled.md"; }}><MaterialIcon name="note_add" size={17} /></button>{/if}</div>
    </div>
    {#if !sidebarCollapsed}

      {#if newFolder}<form class="new-note" onsubmit={(event) => { event.preventDefault(); void createFolder(); }}><input bind:value={newFolder} aria-label="New folder name" /><button type="submit" disabled={creating}>Create</button></form>{/if}
      {#if newPath}<form class="new-note" onsubmit={(event) => { event.preventDefault(); void create(); }}><input bind:value={newPath} aria-label="New note path" /><button type="submit" disabled={creating}>Create</button></form>{/if}
      <div class="tree-list">
        {#if app.globalSearchQuery.trim()}{#each results as note (note.path)}<button type="button" class:active={selected?.path === note.path} onclick={() => requestSelect(note.path)} oncontextmenu={(event) => openNoteMenu(event, note.path)}><MaterialIcon name="description" size={15} />{note.title || titleFor(note.path)}</button>{/each}
        {:else if loading}<div class="empty">Loading notes…</div>
        {:else}{#each visibleTree as item (item.path)}{@render TreeItem(item, selected?.path)}{/each}{#if !visibleTree.length}<div class="empty">{notebook ? "No notes in this notebook." : "Create your first note."}</div>{/if}{/if}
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
        <div bind:this={noteEditor} contenteditable="true" role="textbox" aria-multiline="true" tabindex="0" aria-label={`Edit ${selected.title || titleFor(selected.path)}`} data-placeholder="Start typing… or type / for commands" spellcheck="true" class="editor-pane" oninput={syncEditor} onkeydown={handleEditorKeydown}></div>
      </div>
      <div class="note-assistant" aria-label="Chat with note">
        {#if latestNoteResponse || asking}
          <article class="note-response" aria-live="polite"><header><span><MaterialIcon name="auto_awesome" size={14} />Omi</span>{#if asking}<MaterialIcon name="progress_activity" size={15} />{/if}</header>{#if latestNoteResponse}<div>{@html renderMarkdown(latestNoteResponse.text)}</div>{:else}<p>Thinking about this note…</p>{/if}</article>
        {/if}
      </div>
      <footer class="editor-stats"><span>{wordCount} words</span><span>{lineCount} lines</span><span>Markdown</span><span>{draftStatus}</span></footer>
    {:else}<div class="empty-editor"><MaterialIcon name="sticky_note_2" size={30} /><h1>Your local vault</h1><p>Open a note or create one to start writing.</p></div>{/if}
    {#if error}<p class="notes-error" role="alert">{error}</p>{/if}
  </main>

</div>

{#if showSlash && filteredSlashCommands.length}
  <div class="slash-menu" style={`top:${slashPosition.top}px;left:${slashPosition.left}px`} role="menu" aria-label="Insert block">
    {#each filteredSlashCommands as command, index (command.id)}
      <button type="button" class:active={slashIndex === index} onmousedown={(event) => { event.preventDefault(); applySlashCommand(command); }} onmouseenter={() => { slashIndex = index; }}><span>{command.icon}</span><span><strong>{command.label}</strong><small>{command.hint}</small></span></button>
    {/each}
  </div>
{/if}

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
  .notes-shell { display:grid; grid-template-columns:250px minmax(0,1fr); height:100%; min-height:0; background:var(--bg); color:var(--text); transition:grid-template-columns .18s var(--ease-out); }.notes-shell.tree-collapsed { grid-template-columns:46px minmax(0,1fr); }
  .notes-tree { min-width:0; margin:10px 0 10px 10px; padding:12px 10px; overflow:auto; border:1px solid var(--border-subtle); border-radius:var(--radius-lg); background:var(--bg-elevated); }
  .notes-heading,.notes-heading div,.notes-heading button,.editor-header,.editor-controls,.review-modal header,.review-modal footer { display:flex; align-items:center; }.notes-heading { justify-content:space-between; min-height:28px; padding:0 3px 10px; font-size:13px; font-weight:700; }.notes-heading div,.editor-controls { gap:4px; }.notes-heading button,.review-modal button { display:grid; place-items:center; border:0; background:transparent; color:var(--text-muted); cursor:pointer; }.notes-heading button { width:27px; height:27px; }.notes-heading button:hover { background:var(--bg-hover); color:var(--text); }.notebook-picker { min-width:0; max-width:144px; border:0; border-radius:7px; padding:5px 22px 5px 7px; appearance:auto; background:transparent; color:var(--text); font:700 13px var(--font); cursor:pointer; }.notebook-picker:hover,.notebook-picker:focus { outline:0; background:var(--bg-element); }
  .new-note input { width:100%; border:0; outline:0; background:transparent; color:var(--text); font-size:12px; }.new-note { display:flex; gap:4px; margin:8px 0; padding:6px 8px; border:1px solid var(--border-subtle); border-radius:var(--radius-sm); background:var(--bg-element); }.new-note button,.note-menu button { border:0; background:transparent; color:var(--text); font-size:12px; cursor:pointer; }.new-note button { padding:3px 5px; }.tree-list { margin-top:10px; font-size:12px; }.tree-list button,summary { display:flex; align-items:center; gap:7px; width:100%; border:0; border-radius:7px; padding:6px 7px; background:transparent; color:var(--text-muted); text-align:left; cursor:pointer; transition:background-color var(--dur-fast) var(--ease-soft),color var(--dur-fast) var(--ease-soft); }summary { list-style:none; }summary::-webkit-details-marker { display:none; }.tree-list button:hover,.tree-list button.active,summary:hover { background:var(--bg-element); color:var(--text); }.tree-children { margin-left:10px; }.collapsed-new { display:grid; place-items:center; width:26px; height:26px; margin:4px 0 0; border:0; border-radius:7px; background:transparent; color:var(--text-muted); cursor:pointer; }.collapsed-new:hover { background:var(--bg-element); color:var(--text); }
  .note-editor { position:relative; min-width:0; display:flex; flex-direction:column; padding:36px clamp(24px,5vw,72px) 14px; overflow:hidden; }.editor-header { justify-content:space-between; max-width:820px; width:100%; margin:0 auto; color:var(--text-muted); font-size:11px; }.breadcrumb { display:flex; align-items:center; gap:6px; min-width:0; padding:4px 0; }.breadcrumb span { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }.draft-status { font-size:11px; }
  .document-canvas { display:flex; flex:1; flex-direction:column; width:100%; max-width:820px; min-height:0; margin:16px auto 0; padding:12px 0 92px; box-sizing:border-box; }.document-title { width:100%; margin:0 0 20px; border:0; outline:0; background:transparent; color:var(--text); font:700 clamp(28px,4vw,40px)/1.15 var(--font); letter-spacing:-.04em; }.editor-pane { flex:1; min-height:0; width:100%; overflow:auto; outline:0; color:var(--text); font:16px/1.82 var(--font); tab-size:2; }.editor-pane:empty::before { color:var(--text-muted); content:attr(data-placeholder); pointer-events:none; }.editor-pane :global(h1) { margin:1.5em 0 .5em; padding-bottom:.35em; border-bottom:1px solid var(--border-subtle); font-size:2em; line-height:1.25; }.editor-pane :global(h2) { margin:1.25em 0 .45em; font-size:1.5em; line-height:1.3; }.editor-pane :global(h3) { margin:1em 0 .4em; font-size:1.2em; line-height:1.3; }.editor-pane :global(h4),.editor-pane :global(h5),.editor-pane :global(h6) { margin:.85em 0 .35em; }.editor-pane :global(p) { min-height:1.5em; margin:0 0 .15em; }.editor-pane :global(ul),.editor-pane :global(ol) { margin:.35em 0 .35em 1.5em; padding-left:1.2em; }.editor-pane :global(li) { margin:.1em 0; }.editor-pane :global(blockquote) { margin:.6em 0; border-left:3px solid var(--text-muted); padding:.2em 0 .2em 1em; color:var(--text-soft); font-style:italic; }.editor-pane :global(hr) { height:1px; margin:1.25em 0; border:0; background:var(--border-subtle); }.editor-pane :global(a) { color:var(--text); text-decoration:underline; }.editor-pane :global(pre) { padding:12px; border:1px solid var(--border-subtle); border-radius:var(--radius-sm); background:var(--bg-element); overflow:auto; }.editor-pane :global(:not(pre) > code) { border-radius:4px; padding:.1em .35em; background:var(--bg-element); font-family:var(--mono); }.editor-stats { display:flex; gap:12px; max-width:820px; width:100%; margin:10px auto 0; color:var(--text-muted); font-size:11px; }
  .slash-menu { position:fixed; z-index:80; width:240px; padding:5px; border:1px solid var(--border-subtle); border-radius:var(--radius); background:var(--bg-elevated); box-shadow:var(--shadow); }.slash-menu button { display:grid; grid-template-columns:28px minmax(0,1fr); align-items:center; gap:7px; width:100%; border:0; border-radius:7px; padding:7px; background:transparent; color:var(--text); text-align:left; cursor:pointer; }.slash-menu button:hover,.slash-menu button.active { background:var(--bg-element); }.slash-menu button > span:first-child { color:var(--text-muted); font:600 11px var(--mono); text-align:center; }.slash-menu strong,.slash-menu small { display:block; }.slash-menu strong { font-size:12px; font-weight:500; }.slash-menu small { margin-top:1px; color:var(--text-muted); font-size:10px; }
  .note-assistant { position:fixed; z-index:40; bottom:78px; left:50%; display:grid; gap:8px; width:min(560px,calc(100% - 32px)); transform:translateX(-50%); }.note-response { border:1px solid var(--border-subtle); border-radius:var(--radius-lg); background:var(--bg-elevated); box-shadow:var(--shadow); max-height:220px; overflow:auto; padding:14px 16px; color:var(--text); font-size:13px; line-height:1.6; }.note-response header { display:flex; align-items:center; justify-content:space-between; margin-bottom:7px; color:var(--text-muted); font-size:10px; font-weight:700; letter-spacing:.06em; text-transform:uppercase; }.note-response header span { display:flex; align-items:center; gap:5px; }.note-response p,.note-response :global(p) { margin:0 0 8px; }.note-response :global(p:last-child) { margin-bottom:0; }.note-response :global(pre) { overflow:auto; padding:9px; border-radius:var(--radius-sm); background:var(--bg); }.note-response :global(code) { font-family:var(--mono); }
  .empty { padding:12px 6px; color:var(--text-muted); font-size:12px; }.empty-editor { display:grid; place-content:center; justify-items:center; flex:1; text-align:center; }.empty-editor h1 { margin:10px 0 4px; }.empty-editor p,.notes-error { color:var(--text-muted); font-size:12px; }.empty-editor p { margin:0; }.notes-error { margin:8px 0 0; color:var(--danger); }
  .note-menu { position:fixed; z-index:90; min-width:152px; padding:4px; border:1px solid var(--border-subtle); border-radius:var(--radius); background:var(--bg-elevated); box-shadow:var(--shadow); }.note-menu button { display:flex; align-items:center; gap:7px; width:100%; border-radius:6px; padding:7px 8px; text-align:left; }.note-menu button:hover { background:var(--bg-hover); }
  .modal-backdrop { position:fixed; inset:0; z-index:100; display:grid; place-items:center; padding:24px; background:rgba(0,0,0,.48); }.review-modal { width:min(920px,100%); max-height:min(700px,calc(100vh - 48px)); display:flex; flex-direction:column; overflow:hidden; border:1px solid var(--border-subtle); border-radius:var(--radius-lg); background:var(--bg-elevated); box-shadow:var(--shadow); }.review-modal header,.review-modal footer { justify-content:space-between; padding:15px 18px; border-bottom:1px solid var(--border-subtle); }.review-modal h2,.review-modal p { margin:0; }.review-modal h2 { font-size:16px; }.review-modal header p { margin-top:3px; color:var(--text-muted); font-size:11px; }.review-modal footer { border-bottom:0; border-top:1px solid var(--border-subtle); }.review-modal footer button { padding:7px 10px; }.review-modal .apply { background:var(--accent); color:#111; }
  .move-body { padding:18px; }.move-body label { display:block; font-size:12px; color:var(--text-muted); }.move-body input { width:100%; margin-top:6px; padding:8px; border:1px solid var(--border-subtle); border-radius:6px; background:var(--bg-element); color:var(--text); font-size:13px; }
  .tree-list details { margin:0; }.tree-list summary { list-style:none; cursor:pointer; font-weight:600; color:var(--text); }.tree-list summary::-webkit-details-marker { display:none; }.tree-list .tree-children { margin-left:12px; padding-left:6px; }


  @media (max-width:1080px) { .notes-shell,.notes-shell.tree-collapsed { grid-template-columns:230px minmax(0,1fr); } }
  @media (max-width:620px) { .notes-shell,.notes-shell.tree-collapsed { grid-template-columns:1fr; }.notes-tree { display:none; }.note-editor { padding:16px; }.document-canvas { margin-top:20px; }.editor-stats span:nth-last-child(-n+2) { display:none; } }
</style>
