<script lang="ts">
  import { onMount } from "svelte";
  import { crispEmbedUrl } from "$lib/crisp";
  import { restoreAuthSession } from "$lib/tauri";

  let url = $state(crispEmbedUrl());

  onMount(() => {
    void restoreAuthSession().then((session) => {
      url = crispEmbedUrl(session.email, session.display_name);
    }).catch(() => {});
  });
</script>

<iframe title="Help from Founder" src={url} class="help" allow="clipboard-read; clipboard-write"></iframe>

<style>
  .help { width:100%; height:100%; min-height:620px; border:0; border-radius:10px; background:var(--bg-element); }
</style>
