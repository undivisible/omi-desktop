<script lang="ts">
  import { app } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { getTrialMetadata, getUserSubscription, type TrialMetadata, type UserSubscription } from "$lib/tauri";

  const DISMISS_KEY = "omi-trial-banner-dismissed";

  let trial: TrialMetadata | null = $state(null);
  let subscription: UserSubscription | null = $state(null);
  let dismissed: boolean = $state(!!localStorage.getItem(DISMISS_KEY));
  let loading: boolean = $state(false);

  function navigateToAccount() {
    app.screen = "settings";
    app.settingsSection = "account";
  }

  function dismiss() {
    dismissed = true;
    localStorage.setItem(DISMISS_KEY, "1");
  }

  $effect(() => {
    if (dismissed) return;
    const token = app.settings.authToken;
    if (!token) return;

    let cancelled = false;
    loading = true;
    void (async () => {
      try {
        const [t, s] = await Promise.all([
          getTrialMetadata(token),
          getUserSubscription(token),
        ]);
        if (cancelled) return;
        trial = t;
        subscription = s;
      } catch {
        if (cancelled) return;
        trial = null;
        subscription = null;
      } finally {
        if (!cancelled) loading = false;
      }
    })();
    return () => { cancelled = true; };
  });

  let show: boolean = $derived.by(() => {
    if (dismissed || loading || trial == null || subscription == null) return false;
    if (trial.trial_expired || trial.trial_remaining_seconds <= 0) return false;
    return subscription.subscription.plan === "basic";
  });

  let days: number = $derived.by(() => (trial ? Math.ceil(trial.trial_remaining_seconds / 86400) : 0));
</script>

{#if show}
  <div class="trial-banner">
    <div class="trial-content">
      <MaterialIcon name="schedule" size={18} />
      <span class="trial-text">
        {days} day{days === 1 ? "" : "s"} left in your trial.
        <button class="trial-link" onclick={navigateToAccount}> Upgrade</button>
      </span>
    </div>
    <button class="trial-dismiss" onclick={dismiss} aria-label="Dismiss">
      <MaterialIcon name="close" size={16} />
    </button>
  </div>
{/if}

<style>
  .trial-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 16px;
    background: var(--bg-element);
    border-bottom: 1px solid var(--border-subtle);
    color: var(--text);
    font-size: 13px;
  }

  .trial-content {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .trial-content :global(.material-symbols-outlined) {
    color: var(--accent);
  }

  .trial-text {
    color: var(--text);
  }

  .trial-link {
    background: none;
    border: none;
    color: var(--accent);
    cursor: pointer;
    font: inherit;
    font-size: 13px;
    text-decoration: underline;
    padding: 0;
  }

  .trial-link:hover {
    color: var(--text);
  }

  .trial-dismiss {
    display: flex;
    align-items: center;
    justify-content: center;
    background: none;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    padding: 2px;
    border-radius: 4px;
  }

  .trial-dismiss:hover {
    color: var(--text);
    background: var(--border-subtle);
  }
</style>
