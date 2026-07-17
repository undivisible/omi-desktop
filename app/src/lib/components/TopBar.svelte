<script lang="ts">
  import { app, toggleSidebarVisible, type AppScreen, type SettingsSection } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";

  const tabs: { id: AppScreen; label: string; icon: string }[] = [
    { id: "home", label: "Home", icon: "home" },
    { id: "chat", label: "Chat", icon: "chat" },
    { id: "timeline", label: "Timeline", icon: "timeline" },
    { id: "workspace", label: "Workspace", icon: "work" },
  ];

  function go(screen: AppScreen) {
    app.screen = screen;
  }

  function openSettings(section: SettingsSection = "profile") {
    app.settingsSection = section;
    app.screen = "settings";
  }
</script>

<header class="topbar">
  <button
    type="button"
    class="topbar-toggle"
    onclick={toggleSidebarVisible}
    aria-label={app.sidebarVisible ? "Hide sidebar" : "Show sidebar"}
  >
    <MaterialIcon name={app.sidebarVisible ? "menu_open" : "menu"} size={20} />
  </button>

  <div class="topbar-tabs" role="tablist">
    {#each tabs as tab (tab.id)}
      <button
        type="button"
        role="tab"
        aria-selected={app.screen === tab.id}
        class="topbar-tab"
        class:active={app.screen === tab.id}
        onclick={() => go(tab.id)}
      >
        <MaterialIcon name={tab.icon} size={16} />
        <span>{tab.label}</span>
      </button>
    {/each}
  </div>

  <button
    type="button"
    class="topbar-account"
    onclick={() => openSettings("profile")}
    aria-label="Settings and account"
  >
    <MaterialIcon name="person" size={18} />
  </button>
</header>

<style>
  .topbar {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 44px;
    padding: 0 10px;
    border-bottom: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    flex-shrink: 0;
  }
  .topbar-toggle {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 34px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition: background 100ms ease, color 100ms ease;
  }
  .topbar-toggle:hover {
    background: var(--bg-element);
    color: var(--text);
  }
  .topbar-tabs {
    display: flex;
    align-items: center;
    gap: 4px;
    flex: 1;
    justify-content: center;
  }
  .topbar-tab {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 14px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-muted);
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    transition: background 100ms ease, color 100ms ease;
  }
  .topbar-tab:hover {
    background: var(--bg-element);
    color: var(--text);
  }
  .topbar-tab.active {
    background: var(--bg-active);
    color: var(--text);
  }
  .topbar-account {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 34px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition: background 100ms ease, color 100ms ease;
  }
  .topbar-account:hover {
    background: var(--bg-element);
    color: var(--text);
  }
</style>
