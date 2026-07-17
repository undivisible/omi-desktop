<script lang="ts">
  import { fade } from "svelte/transition";
  import { app, type SettingsSection } from "$lib/app.svelte";
  import { fuzzyIncludes } from "$lib/settings-search";
  import { searchSettings } from "$lib/settings-index";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import SettingsProfile from "./settings/SettingsProfile.svelte";
  import SettingsProviders from "./settings/SettingsProviders.svelte";
  import SettingsMemory from "./settings/SettingsMemory.svelte";
  import SettingsConnect from "./settings/SettingsConnect.svelte";
  import SettingsRewind from "./settings/SettingsRewind.svelte";
  import SettingsTranscription from "./settings/SettingsTranscription.svelte";
  import SettingsLocation from "./settings/SettingsLocation.svelte";
  import SettingsOverlay from "./settings/SettingsOverlay.svelte";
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
  import OnboardingStepDevice from "./onboarding/OnboardingStepDevice.svelte";
  import Help from "./Help.svelte";

  const sections: [SettingsSection, string, string][] = [
    ["general", "General", "tune"],
    ["profile", "Profile", "person"],
    ["providers", "Providers", "key"],
    ["aiChat", "AI Chat", "smart_toy"],
    ["transcription", "Transcription", "mic"],
    ["location", "Location", "location_on"],
    ["memory", "Memory", "psychology"],
    ["connect", "Connect data", "hub"],
    ["apps", "Apps", "extension"],
    ["devices", "Devices", "bluetooth"],
    ["overlay", "Overlay", "picture_in_picture"],
    ["floatingBar", "Floating Bar", "picture_in_picture_alt"],
    ["rewind", "Rewind", "history"],
    ["notifications", "Notifications", "notifications"],
    ["privacy", "Privacy", "shield"],
    ["shortcuts", "Shortcuts", "keyboard"],
    ["advanced", "Advanced", "tune"],
    ["account", "Account", "person"],
    ["diagnostics", "Diagnostics", "monitor_heart"],
    ["help", "Help", "support_agent"],
    ["about", "About", "info"],
  ];

  let query = $state("");
  const visibleSections = $derived.by(() => {
    const needle = query.trim();
    if (!needle) return sections;
    const indexMatches = new Set(searchSettings(needle).map((item) => item.sectionId));
    return sections.filter(
      ([id, label]) => indexMatches.has(id as SettingsSection) || fuzzyIncludes(label, query),
    );
  });
  const searching = $derived(query.trim().length > 0);
</script>

<div class="settings">
  <div class="settings-search">
    <MaterialIcon name="search" size={15} />
    <input bind:value={query} placeholder="Search settings…" aria-label="Search settings" />
  </div>
  <div class="settings-content">
    {#if searching}
      <section class="settings-results" aria-label="Settings search results">
        {#if !visibleSections.length}
          <p class="settings-empty">No settings found.</p>
        {:else}
          {#each visibleSections as [id, label] (id)}
            <div class="settings-result" in:fade={{ duration: 140 }}>
              <h2>{label}</h2>
              {#if id === "profile"}<SettingsProfile />
              {:else if id === "help"}<Help />
              {:else if id === "providers"}<SettingsProviders />
              {:else if id === "memory"}<SettingsMemory />
              {:else if id === "connect"}<SettingsConnect />
              {:else if id === "apps"}<SettingsApps />
              {:else if id === "devices"}<OnboardingStepDevice />
              {:else if id === "rewind"}<SettingsRewind />
              {:else if id === "transcription"}<SettingsTranscription />
              {:else if id === "location"}<SettingsLocation />
              {:else if id === "overlay"}<SettingsOverlay />
              {:else if id === "notifications"}<SettingsNotifications />
              {:else if id === "privacy"}<SettingsPrivacy />
              {:else if id === "floatingBar"}<SettingsFloatingBar />
              {:else if id === "aiChat"}<SettingsAIChat />
              {:else if id === "advanced"}<SettingsAdvanced />
              {:else if id === "shortcuts"}<SettingsShortcuts />
              {:else if id === "account"}<SettingsAccount />
              {:else if id === "diagnostics"}<SettingsDiagnostics />
              {:else if id === "about"}<SettingsAbout />
              {:else}<SettingsGeneral />
              {/if}
            </div>
          {/each}
        {/if}
      </section>
    {:else}
      <nav class="settings-nav">
      {#each sections as [id, label, icon] (id)}
        <button type="button" class:on={app.settingsSection === id} onclick={() => (app.settingsSection = id)}>
          <MaterialIcon name={icon} size={16} />
          {label}
        </button>
      {/each}
      </nav>
      <section class="settings-body">
      {#key app.settingsSection}
        <div class="settings-pane" in:fade={{ duration: 140 }}>
          {#if app.settingsSection === "profile"}<SettingsProfile />
          {:else if app.settingsSection === "help"}<Help />
          {:else if app.settingsSection === "providers"}<SettingsProviders />
          {:else if app.settingsSection === "memory"}<SettingsMemory />
          {:else if app.settingsSection === "connect"}<SettingsConnect />
          {:else if app.settingsSection === "apps"}<SettingsApps />
          {:else if app.settingsSection === "devices"}<OnboardingStepDevice />
          {:else if app.settingsSection === "rewind"}<SettingsRewind />
          {:else if app.settingsSection === "transcription"}<SettingsTranscription />
          {:else if app.settingsSection === "location"}<SettingsLocation />
          {:else if app.settingsSection === "overlay"}<SettingsOverlay />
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
    {/if}
  </div>
</div>

<style>
  .settings { flex: 1; width: 100%; min-height: 0; margin: 0; box-sizing: border-box; display: flex; flex-direction: column; overflow: hidden; background: var(--bg); }
  .settings-content { display: grid; grid-template-columns: 180px minmax(0, 1fr); flex: 1; min-height: 0; }
  .settings-nav { flex: 0 0 180px; min-height: 0; overflow-y: auto; border-right: 1px solid var(--border-subtle); padding: 10px; display: flex; flex-direction: column; gap: 2px; }
  .settings-search { display: flex; align-items: center; width: 100%; gap: 8px; min-height: 40px; margin: 0; padding: 0 12px; color: var(--text-muted); background: var(--bg-element); border-bottom: 1px solid var(--border-subtle); border-radius: 0; }
  .settings-search input { min-width: 0; width: 100%; border: 0; outline: 0; background: transparent; color: var(--text); font: inherit; font-size: 12px; }
  .settings-empty { margin: 8px 10px; color: var(--text-muted); font-size: 12px; }
  .settings-nav button { display: flex; align-items: center; gap: 8px; border: 0; background: transparent; color: var(--text-soft); border-radius: 4px; padding: 10px; font: inherit; cursor: pointer; text-align: left; }
  .settings-nav button.on, .settings-nav button:hover { background: var(--bg-active); color: var(--text); }
  .settings-body { flex: 1; position: relative; min-height: 0; overflow: hidden; }
  .settings-pane { position: absolute; inset: 0; overflow: auto; padding: 24px; }
  .settings-results { grid-column: 1 / -1; min-width: 0; overflow: auto; padding: 24px; }
  .settings-result + .settings-result { margin-top: 36px; padding-top: 28px; border-top: 1px solid var(--border-subtle); }
  .settings-result h2 { margin: 0 0 18px; font-size: 15px; font-weight: 600; }
</style>
