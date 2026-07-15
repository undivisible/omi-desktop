<script lang="ts">
  import { onMount } from "svelte";
  import { app, showToast } from "$lib/app.svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { getReleaseReadiness, type ReleaseReadiness } from "$lib/tauri";

  let release = $state<ReleaseReadiness | null>(null);

  async function downloadLatest() {
    try {
      await openUrl(release?.manualDownloadUrl ?? "https://api.omi.me/v2/desktop/download/latest?channel=stable");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not open the release download");
    }
  }

  onMount(() => {
    void getReleaseReadiness().then((value) => (release = value)).catch(() => undefined);
  });
</script>

<div class="settings-section">

                        <p class="sub">Omi Desktop (Tauri 2.0) v{release?.version ?? "unknown"}</p>
                        <p class="sub">Built with Tauri + Svelte 5 + Rust</p>
                        <p class="sub">{release?.message ?? "Release status is unavailable. Download the latest Omi Desktop release manually."}</p>
                        <button type="button" class="ghost" onclick={() => void downloadLatest()}>Download latest</button>
</div>
