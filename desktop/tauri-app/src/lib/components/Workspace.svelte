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
  import { desktopNav, mobileNav } from "$lib/mobile-nav";
  import type { HomeCard } from "$lib/home-cards";
  import { fade } from "svelte/transition";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import Rewind from "$lib/components/Rewind.svelte";
  import Focus from "$lib/components/Focus.svelte";
  import Tasks from "$lib/components/Tasks.svelte";
  import Insight from "$lib/components/Insight.svelte";
  import ProactiveBriefing from "$lib/components/ProactiveBriefing.svelte";
  import Chat from "./Chat.svelte";
  import Notes from "./Notes.svelte";
  import Conversations from "./Conversations.svelte";
  import Memories from "./Memories.svelte";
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
    saveSettings,
    getCrispUnread,
    getTrialMetadata,
  } from "$lib/tauri";
  import { getProactiveBriefing, type ProactiveBriefing as ProactiveBriefingData } from "$lib/proactive-briefing";
  import { crispNotificationBody, newCrispMessages } from "$lib/crisp";
  import { trialNudge, trialNudgeMessage } from "$lib/trial";
  import { listen } from "@tauri-apps/api/event";
  import { isPermissionGranted, sendNotification } from "@tauri-apps/plugin-notification";
  import { Button, Dialog } from "kumo-svelte";

  let memoryPath = $state("");
  let briefing = $state<ProactiveBriefingData | null>(null);
  let unlistenBriefing: (() => void) | undefined;
  let capturingShortcut = $state(false);
  let threadMenu = $state<string | null>(null);
  let currentsHintOpen = $state(false);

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

  let graphPoll: number | undefined;

  async function refreshGraph() {
    try {
      const [[nodes, edges], proactiveEvents] = await Promise.all([
        getMemoryGraph(app.settings.authToken),
        listProactiveEvents(),
      ]);
      app.nodes = nodes;
      app.edges = edges;
      app.proactiveEvents = proactiveEvents;
      seedHomeCardsFromMemory();
    } catch {
      /* ignore */
    }
  }

  onMount(() => {
    void hydrateWorkspace();
    void listen("proactive-briefing", () => {
      void getProactiveBriefing().then((next) => { briefing = next; }).catch(() => {});
    }).then((unlisten) => { unlistenBriefing = unlisten; });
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
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("focus", refreshOnFocus);
    };
  });

  onDestroy(() => {
    if (graphPoll) clearInterval(graphPoll);
    unlistenBriefing?.();
  });

  const nav = desktopNav;

  async function hydrateWorkspace() {
    try {
        app.settings.languages = [...new Set((app.settings.languages || []).map((l) => l === "Chinese" ? "Chinese (Simplified)" : l))];
        const storedThreads = await getChatThreads();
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
        await refreshGraph();
        try {
          memoryPath = await getMemoryPath();
        } catch {
          memoryPath = "~/.omi/memory.db";
        }
        try { briefing = await getProactiveBriefing(); } catch { briefing = null; }
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Failed to load");
    }
  }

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

  let saveTimer: number | undefined;
  function debouncedSave() {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = window.setTimeout(() => {
      void saveSettings(app.settings).catch((err) => {
        showToast(err instanceof Error ? err.message : "Could not save settings");
      });
    }, 500);
  }

  function openHomeCard(card: HomeCard) {
    if (card.id === "currents-hint") {
      currentsHintOpen = true;
    } else if (card.target) {
      app.screen = card.target;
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

  function iconFor(kind: string) {
    if (kind === "task") return "task_alt";
    if (kind === "screenshot") return "photo_camera";
    if (kind === "appointment") return "event";
    if (kind === "current") return "notifications";
    return "psychology";
  }
</script>

<svelte:window onclick={closeThreadMenu} onkeydown={handleThreadMenuKeydown} />

<div class="workspace" class:mobile={app.mobile}>
  {#if !app.mobile}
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
  {/if}

  <main class="main" class:mobile={app.mobile}>
    <div class="stage">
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
            {:else if app.screen === "memories"}
              <Memories />
            {:else if app.screen === "notes"}
              <div class="list-page full"><Notes /></div>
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
                <ProactiveBriefing {briefing} />
                <div class="chat-wrap" class:empty={app.chat.length === 0}>
                  <Chat>
                    <div class="empty-home-content">
                      <div class="home-hero">
                        <div class="greeting">Hi {app.settings.name || "there"}</div>
                        <div class="question">What should Omi work on?</div>
                      </div>
                      {#if cards.length}
                        <div class="cards">
                          {#each cards as c (c.id)}
                            <button type="button" class="card" disabled={!c.target} onclick={() => openHomeCard(c)}>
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
                    </div>
                  </Chat>
                </div>
              </div>
            {/if}
        </div>
      {/key}
    </div>
  </main>

  {#if app.mobile}
    <nav class="mobile-tab-bar" aria-label="Mobile navigation">
      {#each mobileNav as item (item.id)}
        <button
          type="button"
          class="mobile-tab"
          class:on={app.screen === item.id || (item.id === "dashboard" && app.screen === "dashboard")}
          onclick={() => item.id === "settings" ? openSettings() : go(item.id)}
          aria-label={item.label}
          aria-current={app.screen === item.id ? "page" : undefined}
        >
          <MaterialIcon name={item.icon} size={22} />
        </button>
      {/each}
    </nav>
  {/if}
</div>

<Dialog bind:open={currentsHintOpen} class="!p-0" style="padding: 0; background: var(--bg-elevated); color: var(--text); border: 1px solid var(--border-subtle); box-shadow: 0 20px 48px rgb(0 0 0 / 0.45);">
  <div class="currents-explainer">
    <h2>Currents</h2>
    <p class="currents-summary">Short, timely updates Omi thinks deserve your attention.</p>
    <p>As Omi learns about your work, this space will surface tasks, meeting follow-ups, and other essential updates when they matter.</p>
    <div class="currents-actions">
      <Button type="button" size="sm" variant="secondary" onclick={() => (currentsHintOpen = false)}>Not now</Button>
      <Button type="button" size="sm" onclick={() => { currentsHintOpen = false; app.screen = "insights"; }}>Open Insights</Button>
    </div>
  </div>
</Dialog>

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
  .home-chat {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .empty-home-content {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 8px;
  }
  .home-hero {
    text-align: center;
    padding-top: 0;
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
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 220px), 280px));
    justify-content: center;
    gap: 10px;
    width: min(920px, 100%);
    margin: 0 auto;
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
  .currents-explainer p {
    margin: 0;
    color: var(--text-soft);
    font-size: 13px;
    line-height: 1.5;
  }
  .currents-explainer {
    padding: 24px;
  }
  .currents-explainer h2 {
    margin: 0 0 6px;
    color: var(--text);
    font-size: 20px;
  }
  .currents-explainer .currents-summary {
    margin-bottom: 14px;
    color: var(--text-muted);
  }
  .currents-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 18px;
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
  .workspace.mobile {
    flex-direction: column;
  }
  .main.mobile {
    flex: 1;
    min-height: 0;
    padding-bottom: 56px;
  }
  .main.mobile .pane {
    padding: 8px;
  }
  .main.mobile .pane.settings-stage {
    padding: 0;
  }
  .mobile-tab-bar {
    position: fixed;
    bottom: 0;
    left: 0;
    right: 0;
    height: 56px;
    flex: 0 0 56px;
    display: flex;
    align-items: stretch;
    justify-content: space-around;
    border-top: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    z-index: 50;
    padding-bottom: env(safe-area-inset-bottom, 0);
  }
  .mobile-tab {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 0;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    min-height: 44px;
    transition: color var(--dur-fast) var(--ease-soft);
  }
  .mobile-tab.on {
    color: var(--text);
  }
</style>
