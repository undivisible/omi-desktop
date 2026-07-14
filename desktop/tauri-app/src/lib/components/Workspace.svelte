<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import {
    app,
    filterThreads,
    seedHomeCardsFromMemory,
    showToast,
    type AppScreen,
    type SettingsSection,
    setThreadMessages,
  } from "$lib/app.svelte";
  import { isPlaceholderThread } from "$lib/thread-placeholders";
  import { fade } from "svelte/transition";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import Rewind from "$lib/components/Rewind.svelte";
  import Focus from "$lib/components/Focus.svelte";
  import Tasks from "$lib/components/Tasks.svelte";
  import Insight from "$lib/components/Insight.svelte";
  import ProactiveBriefing from "$lib/components/ProactiveBriefing.svelte";
  import Chat from "./Chat.svelte";
  import ContextPanel from "./ContextPanel.svelte";
  import Conversations from "./Conversations.svelte";
  import Settings from "./Settings.svelte";
  import {
    defaultSettings,
    disableNotchMode,
    enableNotchMode,
    getChatThreads,
    createChatThread,
    renameChatThread,
    archiveChatThread,
    deleteChatThread,
    getMemoryGraph,
    listProactiveEvents,
    getMemoryPath,
    getSettings,
    saveSettings,
    scanFiles,
    getInstalledApps,
    checkScreenPermission,
    requestPermissionPrompt,
    requestScreenPermission,
    startOAuth,
    setLaunchAtLogin,
    importCalendarEvents,
    importMemoryLog,
    importAppleNotes,
    importGmailAtom,
    omiApiGet,
    firestoreGet,
    connectAgentConnector,
    getCrispUnread,
    getTrialMetadata,
    getAgentConnectorStatus,
    type AgentConnectorStatus,
  } from "$lib/tauri";
  import { getProactiveBriefing, type ProactiveBriefing as ProactiveBriefingData } from "$lib/proactive-briefing";
  import { crispNotificationBody, newCrispMessages } from "$lib/crisp";
  import { trialNudge, trialNudgeMessage } from "$lib/trial";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { isPermissionGranted, sendNotification } from "@tauri-apps/plugin-notification";

  let loaded = $state(false);
  let memoryPath = $state("");
  let customLangDraft = $state("");
  let installedApps = $state<string[]>([]);
  let agentStatus = $state<AgentConnectorStatus | null>(null);
  let briefing = $state<ProactiveBriefingData | null>(null);
  let unlistenBriefing: (() => void) | undefined;
  let capturingShortcut = $state(false);
  let threadMenu = $state<string | null>(null);

  function markHelpRead() {
    app.helpUnread = 0;
    if (app.helpLatestTimestamp) localStorage.setItem("omi-crisp-last-seen", String(app.helpLatestTimestamp));
  }

  async function refreshHelpUnread() {
    if (!app.settings.authToken) return;
    const since = Number(localStorage.getItem("omi-crisp-last-seen")) || 0;
    try {
      const unread = await getCrispUnread(app.settings.authToken, since || undefined);
      app.helpLatestTimestamp = Math.max(since, ...unread.messages.map((message) => message.timestamp));
      app.helpUnread = unread.unread_count;
      const lastNotified = Number(localStorage.getItem("omi-crisp-last-notified")) || 0;
      const newMessages = newCrispMessages(unread.messages, lastNotified);
      if (newMessages.length && app.settings.notificationsEnabled !== false && (await isPermissionGranted())) {
        for (const message of newMessages) {
          sendNotification({ title: "Help from Founder", body: crispNotificationBody(message.text) });
        }
        localStorage.setItem("omi-crisp-last-notified", String(newMessages.at(-1)?.timestamp));
      }
    } catch {}
  }

  async function refreshTrialNudge() {
    const token = app.settings.authToken;
    if (!token) return;
    try {
      const nudge = trialNudge(await getTrialMetadata(token));
      if (!nudge) return;
      const key = `omi-trial-nudge-${nudge}`;
      if (localStorage.getItem(key) || app.settings.notificationsEnabled === false || !(await isPermissionGranted())) return;
      const message = trialNudgeMessage(nudge);
      sendNotification({ title: message.title, body: message.body });
      localStorage.setItem(key, "1");
    } catch {}
  }

  function startCaptureShortcut() {
    capturingShortcut = true;
    showToast("Press the shortcut keys now…");
    document.addEventListener("keydown", onShortcutCapture);
  }

  function onShortcutCapture(e: KeyboardEvent) {
    e.preventDefault();
    e.stopPropagation();
    if (["Meta", "Control", "Alt", "Shift"].includes(e.key)) return;
    document.removeEventListener("keydown", onShortcutCapture);
    capturingShortcut = false;
    const mods: string[] = [];
    if (e.metaKey) mods.push("⌘");
    if (e.ctrlKey) mods.push("⌃");
    if (e.altKey) mods.push("⌥");
    if (e.shiftKey) mods.push("⇧");
    const keyName = e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key;
    app.settings.recordShortcut = [...mods, keyName].join("");
    debouncedSave();
    showToast(`Shortcut set to ${app.settings.recordShortcut}`);
  }

  const LANG_NAMES = [
    "English","Spanish","French","German","Portuguese","Japanese","Italian","Dutch","Chinese (Simplified)","Korean",
    "Hindi","Arabic","Russian","Turkish","Polish","Swedish","Vietnamese","Thai","Danish","Finnish",
    "Norwegian","Greek","Hebrew","Indonesian","Ukrainian","Malay","Bengali","Cantonese",
  ];

  const SOUL_SECTIONS = ["Identity","Goals","Work","Preferences","Routines","Beliefs","Constraints","People","Health","Context"];

  /** Native ConnectorBrand parity (ConnectorBrandIcon.swift) */
  const NATIVE_CONNECTORS = [
    { id: "calendar", title: "Calendar", blurb: "Events → memory", icon: "event", group: "core", action: "Import" },
    { id: "gmail", title: "Gmail", blurb: "Recent mail insights", icon: "mail", group: "core", action: "Import" },
    { id: "localFiles", title: "Local files", blurb: "Workspace index", icon: "folder", group: "core", action: "Scan" },
    { id: "appleNotes", title: "Apple Notes", blurb: "Import notes", icon: "note", group: "core", action: "Import" },
    { id: "notion", title: "Notion", blurb: "Pages → memory", icon: "description", group: "core", action: "Connect" },
    { id: "obsidian", title: "Obsidian", blurb: "Vault markdown", icon: "menu_book", group: "core", action: "Connect" },
    { id: "chatgpt", title: "ChatGPT", blurb: "Import memory log", icon: "smart_toy", group: "memory", action: "Import" },
    { id: "claude", title: "Claude", blurb: "Import memory log", icon: "auto_awesome", group: "memory", action: "Import" },
    { id: "gemini", title: "Gemini", blurb: "Import memory log", icon: "spark", group: "memory", action: "Import" },
    { id: "x", title: "X", blurb: "Posts + bookmarks", icon: "alternate_email", group: "memory", action: "Connect" },
    { id: "agents", title: "Agents", blurb: "Agent connect picker", icon: "hub", group: "agents", action: "Open" },
    { id: "claudeCode", title: "Claude Code", blurb: "CLI credentials", icon: "terminal", group: "agents", action: "Import" },
    { id: "codex", title: "Codex", blurb: "OpenAI CLI", icon: "code", group: "agents", action: "Connect" },
    { id: "openclaw", title: "OpenClaw", blurb: "Agent host", icon: "pets", group: "agents", action: "Connect" },
    { id: "hermes", title: "Hermes", blurb: "Agent host", icon: "bolt", group: "agents", action: "Connect" },
  ];

  const reminders = $derived.by(() => {
    const out: { id: string; kind: string; title: string; body: string; when?: string; icon: string }[] = [];
    for (const n of app.nodes) {
      if (n.node_type === "project") {
        out.push({ id: n.id, kind: "project", title: n.label, body: "Project from workspace scan", icon: "folder" });
      } else if (n.node_type === "task" || n.node_type === "memory") {
        out.push({ id: n.id, kind: n.node_type, title: n.label, body: n.node_type, icon: n.node_type === "task" ? "task_alt" : "psychology" });
      }
    }
    if (app.settings.name) {
      out.unshift({ id: "task-profile", kind: "task", title: "Review onboarding profile", body: `Name set to ${app.settings.name}`, when: "Today", icon: "task_alt" });
    }
    if (!(app.settings.languages || []).length) {
      out.unshift({ id: "task-lang", kind: "task", title: "Set spoken languages", body: "Profile languages empty", when: "Today", icon: "translate" });
    }
    return out.slice(0, 50);
  });

  const taskItems = $derived(reminders.filter((r) => r.kind === "task" || r.title.toLowerCase().includes("todo") || r.title.toLowerCase().includes("review")));
  const appItems = $derived.by(() => {
    const apps = app.nodes.filter((n) => n.node_type === "application").map((n) => n.label);
    return (apps.length ? apps : installedApps).slice(0, 80);
  });
  const insightItems = $derived.by(() => [
    { label: "Memory nodes", value: app.nodes.length.toLocaleString() },
    { label: "Memory edges", value: app.edges.length.toLocaleString() },
    { label: "Files indexed", value: (app.scan?.file_count || app.settings.scan?.file_count || 0).toLocaleString() },
    { label: "Projects", value: (app.scan?.project_names?.length || app.settings.scan?.project_names?.length || 0).toLocaleString() },
    { label: "Languages", value: (app.settings.languages || []).join(", ") || "unset" },
  ]);

  let screenPermission = $state(false);

  let graphPoll: number | undefined;

  async function refreshGraph() {
    try {
      const [nodes, edges] = await getMemoryGraph(app.settings.authToken);
      app.nodes = nodes;
      app.edges = edges;
      app.proactiveEvents = await listProactiveEvents();
      seedHomeCardsFromMemory();
    } catch {
      /* ignore */
    }
  }

  async function ensureScan() {
    if (app.mobile) return;
    if (app.scan?.file_count) return;
    try {
      app.scanning = true;
      const snap = await scanFiles();
      app.scan = snap;
      app.settings.scan = snap;
      await saveSettings(app.settings);
      await refreshGraph();
      showToast(`${snap.file_count.toLocaleString()} files indexed`);
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Scan failed");
    } finally {
      app.scanning = false;
    }
  }

  let scanDone = false;
  onMount(() => {
    void listen("proactive-briefing", () => {
      void getProactiveBriefing().then((next) => { briefing = next; }).catch(() => {});
    }).then((unlisten) => { unlistenBriefing = unlisten; });
    if (!app.mobile && !scanDone) { scanDone = true; void ensureScan(); }
    graphPoll = window.setInterval(() => {
      if (app.screen === "context") void refreshGraph();
    }, 8000);
    const onKey = (e: KeyboardEvent) => {
      const meta = e.metaKey || e.ctrlKey;
      if (!meta) return;
      // Cmd+N new chat, Cmd+, settings, Cmd+1..4 nav, Cmd+Shift+N notch
      if (e.key === "n" || e.key === "N") {
        if (e.shiftKey) {
          e.preventDefault();
          void toggleNotch();
        } else {
          e.preventDefault();
          newChat();
        }
      } else if (e.key === ",") {
        e.preventDefault();
        openSettings("profile");
      } else if (e.key === "1") {
        e.preventDefault();
        go("dashboard");
      } else if (e.key === "2") {
        e.preventDefault();
        go("memories");
      } else if (e.key === "3") {
        e.preventDefault();
        go("settings");
      } else if (e.key === "4") {
        e.preventDefault();
        go("chat");
      } else if (e.key === "k" || e.key === "K") {
        e.preventDefault();
        // focus search
        const el = document.querySelector<HTMLInputElement>(".search input");
        el?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    const refreshOnFocus = () => {
      void refreshHelpUnread();
      void refreshTrialNudge();
    };
    window.addEventListener("focus", refreshOnFocus);
    void refreshHelpUnread();
    void refreshTrialNudge();
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("focus", refreshOnFocus);
    };
  });

  onDestroy(() => {
    if (graphPoll) clearInterval(graphPoll);
    unlistenBriefing?.();
  });

  const nav: { id: AppScreen; label: string; icon: string }[] = [
    { id: "dashboard", label: "Home", icon: "home" },
    { id: "conversations", label: "Conversations", icon: "forum" },
    { id: "tasks", label: "Tasks", icon: "task_alt" },
    { id: "rewind", label: "Rewind", icon: "history" },
    { id: "focus", label: "Focus", icon: "center_focus_strong" },
    { id: "insights", label: "Insights", icon: "lightbulb" },
    { id: "context", label: "Context", icon: "insights" },
  ];

  $effect(() => {
    if (loaded) return;
    const loadTimeout = window.setTimeout(() => {
      loaded = true;
    }, 5_000);
    void (async () => {
      try {
        app.settings = await getSettings();
        app.settings.languages = [...new Set((app.settings.languages || []).map((l) => l === "Chinese" ? "Chinese (Simplified)" : l))];
        const storedThreads = await getChatThreads();
        const [nodes, edges] = await getMemoryGraph(app.settings.authToken);
        app.nodes = nodes;
        app.edges = edges;
        app.proactiveEvents = await listProactiveEvents();
        try {
          memoryPath = await getMemoryPath();
        } catch {
          memoryPath = "~/.omi/memory.db";
        }
        // restore provider keys if stashed on settings blob
        const raw = app.settings as SettingsWithKeys;
        if (raw.providerKeys && typeof raw.providerKeys === "object") {
          app.providerKeys = raw.providerKeys;
        }
        app.threads = storedThreads
          .filter((thread) => !isPlaceholderThread(thread))
          .map((thread) => ({
            id: thread.id,
            title: thread.title,
            preview: thread.messages.at(-1)?.text.slice(0, 80) || "Empty",
            updatedAt: Date.parse(thread.updated_at) || Date.now(),
            messages: thread.messages,
            embeds: [],
          }));
        app.activeThreadId = app.threads[0]?.id || "";
        app.chat = app.threads[0]?.messages || [];
        seedHomeCardsFromMemory();
        if (!app.mobile) {
          try { installedApps = await getInstalledApps(); } catch { installedApps = []; }
          try { agentStatus = await getAgentConnectorStatus(); } catch { agentStatus = null; }
        }
        try { briefing = await getProactiveBriefing(); } catch { briefing = null; }
        if (!app.mobile) {
          try { screenPermission = await checkScreenPermission(); } catch { screenPermission = false; }
        }
      } catch (err) {
        showToast(err instanceof Error ? err.message : "Failed to load");
      } finally {
        window.clearTimeout(loadTimeout);
        loaded = true;
      }
    })();
  });

  type SettingsWithKeys = typeof app.settings & {
    providerKeys?: Record<string, { key: string; endpoint?: string; model?: string }>;
  };

  const threads = $derived(filterThreads(app.threadQuery));
  const cards = $derived(app.homeCards);

  async function toggleNotch() {
    try {
      if (app.settings.notchMode) {
        await disableNotchMode();
        app.settings.notchMode = false;
      } else {
        await enableNotchMode();
        app.settings.notchMode = true;
      }
      await saveSettings(app.settings);
      showToast(app.settings.notchMode ? "Notch on" : "Notch off");
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Notch failed");
    }
  }

  async function resetSetup() {
    try {
      app.settings = defaultSettings();
      await saveSettings(app.settings);
      app.onboarded = false;
      app.step = 0;
      app.chat = [];
      app.threads = [];
      app.providerKeys = {};
      showToast("Setup reset");
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Reset failed");
    }
  }

  async function newChat() {
    const id = `t-${Date.now()}`;
    const thread = { id, title: "New chat", preview: "Empty", updatedAt: Date.now(), messages: [], embeds: [] };
    try { await createChatThread(id, thread.title); } catch (err) { showToast(err instanceof Error ? err.message : "Could not create chat"); return; }
    app.threads = [thread, ...app.threads];
    app.activeThreadId = id;
    app.chat = [];
    app.screen = "dashboard";
  }

  function openThread(id: string) {
    threadMenu = null;
    app.activeThreadId = id;
    const t = app.threads.find((x) => x.id === id);
    app.chat = t?.messages ?? [];
    app.screen = "dashboard";
  }

  function closeThreadMenu() {
    threadMenu = null;
  }

  function handleThreadMenuKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") closeThreadMenu();
  }

  function removeThread(id: string) {
    app.threads = app.threads.filter((thread) => thread.id !== id);
    if (app.activeThreadId !== id) return;
    const next = app.threads[0];
    app.activeThreadId = next?.id ?? "";
    app.chat = next?.messages ?? [];
  }

  async function renameThread(thread: typeof app.threads[number]) {
    const title = window.prompt("Rename chat", thread.title)?.trim();
    if (!title || title === thread.title) {
      closeThreadMenu();
      return;
    }
    try {
      await renameChatThread(thread.id, title);
      app.threads = app.threads.map((item) => item.id === thread.id ? { ...item, title } : item);
      showToast("Chat renamed");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not rename chat");
    } finally {
      closeThreadMenu();
    }
  }

  async function archiveThread(id: string) {
    try {
      await archiveChatThread(id);
      removeThread(id);
      showToast("Chat archived");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not archive chat");
    } finally {
      closeThreadMenu();
    }
  }

  async function deleteThread(id: string) {
    if (!window.confirm("Delete this chat and its related local memory? This cannot be undone.")) {
      closeThreadMenu();
      return;
    }
    try {
      await deleteChatThread(id);
      removeThread(id);
      showToast("Chat deleted");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not delete chat");
    } finally {
      closeThreadMenu();
    }
  }

  function toggleExcluded(appName: string) {
    const excluded = app.settings.excludedApps ?? [];
    if (excluded.includes(appName)) {
      app.settings.excludedApps = excluded.filter((a) => a !== appName);
    } else {
      app.settings.excludedApps = [...excluded, appName];
    }
    debouncedSave();
  }

  let saveTimer: number | undefined;
  function debouncedSave() {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = window.setTimeout(() => {
      void saveSettings(app.settings).catch((err) => {
        showToast(err instanceof Error ? err.message : "Could not save settings");
      });
    }, 500);
  }

  function toggleLang(lang: string) {
    const langs = [...(app.settings.languages || [])];
    const i = langs.indexOf(lang);
    if (i >= 0) langs.splice(i, 1);
    else langs.push(lang);
    app.settings.languages = langs;
    debouncedSave();
  }

  function addCustomLang() {
    const v = customLangDraft.trim();
    if (!v) return;
    if (!(app.settings.languages || []).includes(v)) {
      app.settings.languages = [...(app.settings.languages || []), v];
      debouncedSave();
    }
    customLangDraft = "";
  }

  function toggleExcludedApp(name: string) {
    const list = [...(app.settings.excludedApps || [])];
    const i = list.indexOf(name);
    if (i >= 0) list.splice(i, 1);
    else list.push(name);
    app.settings.excludedApps = list;
    debouncedSave();
  }

  async function grantPerm(key: "microphone" | "screen" | "accessibility" | "files") {
    try {
      app.settings.permissions = await requestPermissionPrompt(key);
      debouncedSave();
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Permission failed");
    }
  }

  async function forceScan() {
    try {
      const snap = await scanFiles();
      app.scan = snap;
      app.settings.scan = snap;
      await saveSettings(app.settings);
      const [nodes, edges] = await getMemoryGraph(app.settings.authToken);
      app.nodes = nodes;
      app.edges = edges;
      seedHomeCardsFromMemory();
      showToast(`Indexed ${snap.file_count.toLocaleString()} files · ${snap.project_names.length} projects`);
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Scan failed");
    }
  }

  async function runConnector(id: string) {
    try {
      if (id === "localFiles") return void forceScan();
      if (id === "calendar") {
        const result = await importCalendarEvents();
        await refreshGraph();
        seedHomeCardsFromMemory();
        showToast(result.message);
        return;
      }
      if (id === "gmail") {
        const result = await importGmailAtom();
        await refreshGraph();
        seedHomeCardsFromMemory();
        showToast(result.message);
        return;
      }
      if (id === "chatgpt" || id === "claude" || id === "gemini") {
        const raw = window.prompt("Paste the exported memory log here");
        if (!raw) return;
        const result = await importMemoryLog(id, raw);
        await refreshGraph();
        seedHomeCardsFromMemory();
        showToast(result.message);
        return;
      }
      if (id === "appleNotes") {
        const result = await importAppleNotes();
        await refreshGraph();
        seedHomeCardsFromMemory();
        showToast(result.message);
        return;
      }
      if (id === "claudeCode") {
        await startOAuth("anthropic");
        showToast("Claude credentials imported if Claude Code is logged in");
        return;
      }
      if (id === "agents") {
        agentStatus = await connectAgentConnector("all");
        showToast(`Agents connected: ${agentStatus.message}`);
        return;
      }
      if (id === "openclaw" || id === "hermes") {
        agentStatus = await connectAgentConnector(id);
        showToast(`${id} connected: ${agentStatus.message}`);
        return;
      }
      if (id === "codex") {
        agentStatus = await connectAgentConnector("pi");
        showToast(`Pi connector installed: ${agentStatus.message}`);
        return;
      }
      if (id === "notion" || id === "obsidian") {
        const bundle = id === "notion" ? "notion.id" : "md.obsidian";
        try { await invoke("open_app", { bundleId: bundle }); } catch { /* optional */ }
        showToast(`${id}: install/opened; folder import bridge next`);
        return;
      }
      showToast(`${id}: remote connector requires Omi backend OAuth bridge`);
    } catch (e) {
      showToast(e instanceof Error ? e.message : `${id} import failed`);
    }
  }

  function go(screen: AppScreen) {
    app.screen = screen;
    if (screen === "memories" || screen === "context") void refreshGraph();
  }

  function openSettings(section: SettingsSection = "profile") {
    app.settingsSection = section;
    app.screen = "settings";
  }


  async function fetchNative(endpoint: string) {
    try {
      const data = await omiApiGet(endpoint, app.settings.authToken || undefined);
      showToast(`Fetched ${endpoint}`);
      console.log("Omi API", endpoint, data);
    } catch (e) {
      showToast(e instanceof Error ? e.message : "API fetch failed");
    }
  }

  async function testFirestore(path = "users") {
    try {
      const data = await firestoreGet(path, app.settings.firebaseProjectId, app.settings.authToken, Boolean(app.settings.firestoreEnabled));
      showToast(`Firestore connected: ${path}`);
      console.log("Firestore", path, data);
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Firestore failed");
    }
  }

  function iconFor(kind: string) {
    if (kind === "task") return "task_alt";
    if (kind === "screenshot") return "photo_camera";
    if (kind === "appointment") return "event";
    return "psychology";
  }
</script>

<svelte:window onclick={closeThreadMenu} onkeydown={handleThreadMenuKeydown} />

<div class="workspace">
  <aside class="sidebar">
    <nav class="side-nav" aria-label="Main">
      {#each nav as item (item.id)}
        <button
          type="button"
          class="nav-item"
          class:on={app.screen === item.id || (item.id === "dashboard" && app.screen === "dashboard")}
          onclick={() => go(item.id)}
        >
          <MaterialIcon name={item.icon} size={18} />
          <span>{item.label}</span>
          {#if item.id === "memories"}
            <span class="count">{app.nodes.length}</span>
          {/if}
        </button>
      {/each}
    </nav>

    <div class="thread-block">
      <div class="search">
        <MaterialIcon name="search" size={15} />
        <input bind:value={app.threadQuery} placeholder="Search chats…" aria-label="Search chats" />
      </div>
      <div class="thread-list">
        {#each threads as t (t.id)}
          <div class="thread-row" class:menu-open={threadMenu === t.id}>
            <button
              type="button"
              class="thread"
              class:active={t.id === app.activeThreadId && app.screen === "dashboard"}
              onclick={() => openThread(t.id)}
              oncontextmenu={(event) => { event.preventDefault(); threadMenu = t.id; }}
              aria-haspopup="menu"
              aria-expanded={threadMenu === t.id}
            >
              <div class="tt">{t.title}</div>
              <div class="tp">{t.preview}</div>
            </button>
            <button
              type="button"
              class="thread-archive"
              onclick={(event) => { event.stopPropagation(); void archiveThread(t.id); }}
              aria-label={`Archive ${t.title}`}
              title="Archive chat"
            >
              <MaterialIcon name="archive" size={15} />
            </button>
            {#if threadMenu === t.id}
              <div class="thread-menu" role="menu" tabindex="-1" aria-label={`Actions for ${t.title}`} onclick={(event) => event.stopPropagation()} onkeydown={(event) => event.stopPropagation()}>
                <button type="button" role="menuitem" onclick={() => void renameThread(t)}>Rename</button>
                <button type="button" role="menuitem" onclick={() => void archiveThread(t.id)}>Archive</button>
                <button type="button" role="menuitem" class="danger" onclick={() => void deleteThread(t.id)}>Delete</button>
              </div>
            {/if}
          </div>
        {:else}
          <div class="empty-side">No chats yet</div>
        {/each}
      </div>
    </div>

  </aside>

  <main class="main">
    <div class="stage">
      {#if !loaded}
        <div class="loading">Loading…</div>
      {:else}
        {#key app.screen}
          <div class="pane" class:settings-stage={app.screen === "settings"} in:fade={{ duration: 160 }}>
            {#if app.screen === "settings"}
              <Settings />
            {:else if app.screen === "focus"}
              <Focus />
            {:else if app.screen === "insights"}
              <Insight />
            {:else if app.screen === "rewind"}
              <Rewind />
            {:else if app.screen === "context"}
              <div class="list-page full context-page"><ContextPanel {memoryPath} /></div>
            {:else if app.screen === "conversations"}
              <div class="list-page full" style="padding:0">
                <Conversations />
              </div>
            {:else if app.screen === "tasks"}
              <div class="list-page full">
                <Tasks />
              </div>
            {:else}
              <!-- Home = chat surface -->
              <div class="home-chat">
                {#if app.chat.length === 0}
                  <div class="home-hero">
                    <div class="greeting">Hi {app.settings.name || "there"}</div>
                    <div class="question">What should Omi work on?</div>
                  </div>
                  <ProactiveBriefing {briefing} />
                  <div class="cards">
                    {#if app.proactiveEvents.length > 0}<div class="suggestion-heading">Suggested now</div>{/if}
                    {#each cards as c (c.id)}
                      <button type="button" class="card" onclick={() => showToast(c.title)}>
                        <div class="card-top">
                          <MaterialIcon name={iconFor(c.kind)} size={18} />
                          <span class="kind">{c.kind}</span>
                          {#if c.when}<span class="when">{c.when}</span>{/if}
                        </div>
                        <div class="card-title">{c.title}</div>
                        <div class="card-body">{c.body}</div>
                      </button>
                    {/each}
                  </div>
                {/if}
                <div class="chat-wrap" class:empty={app.chat.length === 0}>
                  <Chat />
                </div>
              </div>
            {/if}
          </div>
        {/key}
      {/if}
    </div>
  </main>
</div>

<style>
  .workspace {
    flex: 1;
    min-height: 0;
    display: flex;
    background: var(--bg);
    color: var(--text);
    font-family: var(--font);
  }
  .sidebar {
    width: 260px;
    flex: 0 0 260px;
    border-right: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .side-nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 14px 8px 10px;
  }
  .nav-item {
    display: flex;
    align-items: center;
    gap: 10px;
    border: 0;
    background: transparent;
    color: var(--text-soft);
    border-radius: 4px;
    padding: 10px 10px;
    font: inherit;
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    text-align: left;
    transition:
      background var(--dur-fast) var(--ease-soft),
      color var(--dur-fast) var(--ease-soft);
  }
  .nav-item:hover {
    background: var(--bg-element);
    color: var(--text);
  }
  .nav-item.on {
    background: var(--bg-active);
    color: var(--text);
  }
  .count {
    margin-left: auto;
    font-size: 11px;
    color: var(--text-muted);
  }
  .thread-block {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    border-top: 1px solid var(--border-subtle);
    padding-top: 8px;
  }
  .search {
    margin: 0 10px 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 10px;
    border-radius: 4px;
    background: transparent;
    border: 0;
    color: var(--text-muted);
    transition: background 120ms ease;
  }
  .search:hover {
    background: rgba(255, 255, 255, 0.04);
  }
  .search:focus-within {
    background: rgba(255, 255, 255, 0.06);
  }
  .search input {
    flex: 1;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 12px;
  }
  .thread-list {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 0 8px 8px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .thread-row {
    position: relative;
  }
  .thread {
    width: 100%;
    text-align: left;
    border: 0;
    border-radius: 4px;
    padding: 9px 10px;
    background: transparent;
    color: inherit;
    cursor: pointer;
    font: inherit;
    transition: background var(--dur-fast) var(--ease-soft);
  }
  .thread:hover {
    background: var(--bg-element);
  }
  .thread.active {
    background: var(--bg-active);
  }
  .thread-archive {
    position: absolute;
    top: 50%;
    right: 5px;
    display: grid;
    width: 24px;
    height: 24px;
    place-items: center;
    transform: translateY(-50%);
    border: 0;
    border-radius: 4px;
    background: var(--bg-active);
    color: var(--text-muted);
    cursor: pointer;
    opacity: 0;
  }
  .thread-row:hover .thread-archive,
  .thread-row:focus-within .thread-archive,
  .thread-row.menu-open .thread-archive {
    opacity: 1;
  }
  .thread-archive:hover,
  .thread-archive:focus-visible {
    color: var(--text);
    background: var(--bg-element);
    outline: none;
  }
  .thread-menu {
    position: absolute;
    z-index: 2;
    top: calc(100% + 2px);
    right: 4px;
    min-width: 128px;
    padding: 4px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius);
    background: var(--bg-elevated);
    box-shadow: 0 10px 26px rgba(0, 0, 0, 0.32);
  }
  .thread-menu button {
    width: 100%;
    padding: 6px 8px;
    border: 0;
    border-radius: 4px;
    background: transparent;
    color: inherit;
    cursor: pointer;
    font: inherit;
    font-size: 12px;
    text-align: left;
  }
  .thread-menu button:hover,
  .thread-menu button:focus-visible {
    background: var(--bg-element);
    outline: none;
  }
  .thread-menu .danger {
    color: var(--danger);
  }
  .tt {
    font-size: 12px;
    font-weight: 600;
  }
  .tp {
    font-size: 11px;
    color: var(--text-muted);
    margin-top: 2px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .empty-side {
    padding: 12px;
    color: var(--text-muted);
    font-size: 12px;
  }
  .main {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .pane {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: auto;
    padding: var(--pane-inset);
    /* prevent out-transition layout jump: only fade in */
    will-change: opacity;
  }
  .pane.settings-stage {
    padding: 0;
  }
  .loading {
    margin: auto;
    color: var(--text-muted);
  }
  .home-chat {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    height: 100%;
    /* center content vertically when cards visible */
    justify-content: center;
  }
  .home-hero {
    text-align: center;
    padding-top: 16px;
    margin-bottom: 8px;
  }
  .greeting {
    font-size: 32px;
    font-weight: 700;
    margin-bottom: 4px;
    background: linear-gradient(135deg, var(--text) 0%, var(--accent) 100%);
    -webkit-background-clip: text;
    -webkit-text-fill-color: transparent;
    background-clip: text;
  }
  .question {
    font-size: 22px;
    font-weight: 400;
    color: var(--text-soft);
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: 10px;
    width: min(920px, 100%);
    margin: 0 auto;
  }
  .suggestion-heading {
    grid-column: 1 / -1;
    color: var(--text-muted);
    font-size: 12px;
    font-weight: 600;
  }
  .card {
    text-align: left;
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    border-radius: var(--radius-lg);
    padding: 12px;
    color: inherit;
    font: inherit;
    cursor: pointer;
    transition:
      border-color var(--dur-fast) var(--ease-soft),
      transform var(--dur-fast) var(--ease-soft);
  }
  .card:hover {
    border-color: var(--border-focus);
    transform: translateY(-1px);
  }
  .card-top {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text-soft);
    margin-bottom: 8px;
  }
  .kind {
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .when {
    margin-left: auto;
    font-size: 11px;
    color: var(--text-muted);
  }
  .card-title {
    font-size: 14px;
    font-weight: 600;
  }
  .card-body {
    margin-top: 4px;
    font-size: 12px;
    color: var(--text-muted);
    line-height: 1.4;
  }
  .chat-wrap {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .chat-wrap.empty {
    /* keep composer anchored bottom even with empty messages */
    flex: 1;
    min-height: 0;
  }
  .list-page {
    max-width: 720px;
  }
  .list-page.full {
    flex: 1;
    min-height: 0;
    max-width: none;
    display: flex;
    flex-direction: column;
  }
</style>
