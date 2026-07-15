<script lang="ts">
  import { fade } from "svelte/transition";
  import { app, type SettingsSection } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import SettingsProfile from "./settings/SettingsProfile.svelte";
  import SettingsProviders from "./settings/SettingsProviders.svelte";
  import SettingsMemory from "./settings/SettingsMemory.svelte";
  import SettingsConnect from "./settings/SettingsConnect.svelte";
  import SettingsRewind from "./settings/SettingsRewind.svelte";
  import SettingsTranscription from "./settings/SettingsTranscription.svelte";
  import SettingsNotifications from "./settings/SettingsNotifications.svelte";
  import SettingsPrivacy from "./settings/SettingsPrivacy.svelte";
  import SettingsFloatingBar from "./settings/SettingsFloatingBar.svelte";
  import SettingsAIChat from "./settings/SettingsAIChat.svelte";
  import SettingsAdvanced from "./settings/SettingsAdvanced.svelte";
  import SettingsShortcuts from "./settings/SettingsShortcuts.svelte";
  import SettingsAbout from "./settings/SettingsAbout.svelte";
  import SettingsDiagnostics from "./settings/SettingsDiagnostics.svelte";
  import SettingsAccount from "./settings/SettingsAccount.svelte";
  import SettingsGeneral from "./settings/SettingsGeneral.svelte";
  import SettingsApps from "./settings/SettingsApps.svelte";
  import Help from "./Help.svelte";

  const sections: [SettingsSection, string, string][] = [
    ["profile", "Profile", "person"],
    ["help", "Help", "support_agent"],
    ["providers", "Providers", "key"],
    ["memory", "Memory", "psychology"],
    ["connect", "Connect data", "hub"],
    ["apps", "Apps", "extension"],
    ["rewind", "Rewind", "history"],
    ["transcription", "Transcription", "mic"],
    ["notifications", "Notifications", "notifications"],
    ["privacy", "Privacy", "shield"],
    ["floatingBar", "Floating Bar", "picture_in_picture_alt"],
    ["aiChat", "AI Chat", "smart_toy"],
    ["advanced", "Advanced", "tune"],
    ["account", "Account", "person"],
    ["shortcuts", "Shortcuts", "keyboard"],
    ["diagnostics", "Diagnostics", "monitor_heart"],
    ["general", "General", "tune"],
    ["about", "About", "info"],
  ];
</script>

<div class="settings" class:mobile={app.mobile}>
  <nav class="settings-nav" class:mobile={app.mobile}>
    {#each sections as [id, label, icon] (id)}
      <button type="button" class:on={app.settingsSection === id} onclick={() => (app.settingsSection = id)}>
        <MaterialIcon name={icon} size={16} />
        {label}
      </button>
    {/each}
  </nav>
  <section class="settings-body" class:mobile={app.mobile}>
    {#key app.settingsSection}
      <div class="settings-pane" in:fade={{ duration: 140 }}>
        {#if app.settingsSection === "profile"}<SettingsProfile />
        {:else if app.settingsSection === "help"}<Help />
        {:else if app.settingsSection === "providers"}<SettingsProviders />
        {:else if app.settingsSection === "memory"}<SettingsMemory />
        {:else if app.settingsSection === "connect"}<SettingsConnect />
        {:else if app.settingsSection === "apps"}<SettingsApps />
        {:else if app.settingsSection === "rewind"}<SettingsRewind />
        {:else if app.settingsSection === "transcription"}<SettingsTranscription />
        {:else if app.settingsSection === "notifications"}<SettingsNotifications />
        {:else if app.settingsSection === "privacy"}<SettingsPrivacy />
        {:else if app.settingsSection === "floatingBar"}<SettingsFloatingBar />
        {:else if app.settingsSection === "aiChat"}<SettingsAIChat />
        {:else if app.settingsSection === "advanced"}<SettingsAdvanced />
        {:else if app.settingsSection === "shortcuts"}<SettingsShortcuts />
        {:else if app.settingsSection === "account"}<SettingsAccount />
        {:else if app.settingsSection === "diagnostics"}<SettingsDiagnostics />
        {:else if app.settingsSection === "about"}<SettingsAbout />
        {:else}<SettingsGeneral />
        {/if}
      </div>
    {/key}
  </section>
</div>

<style>
  .settings { flex: 1; min-height: 0; box-sizing: border-box; display: flex; overflow: hidden; background: var(--bg); }
  .settings-nav { flex: 0 0 180px; min-height: 0; overflow-y: auto; border-right: 1px solid var(--border-subtle); padding: 10px; display: flex; flex-direction: column; gap: 2px; }
  .settings-nav button { display: flex; align-items: center; gap: 8px; border: 0; background: transparent; color: var(--text-soft); border-radius: 4px; padding: 10px; font: inherit; cursor: pointer; text-align: left; }
  .settings-nav button.on, .settings-nav button:hover { background: var(--bg-active); color: var(--text); }
  .settings-body { flex: 1; position: relative; min-height: 0; overflow: hidden; }
  .settings-pane { position: absolute; inset: 0; overflow: auto; padding: 24px; }
  .settings.mobile { flex-direction: column; }
  .settings-nav.mobile { flex: 0 0 auto; flex-direction: row; overflow-x: auto; overflow-y: hidden; border-right: 0; border-bottom: 1px solid var(--border-subtle); padding: 6px; gap: 4px; }
  .settings-nav.mobile button { white-space: nowrap; padding: 8px 12px; min-height: 44px; }
  .settings-body.mobile { flex: 1; }
  .settings-body.mobile .settings-pane { padding: 12px; }
</style>
