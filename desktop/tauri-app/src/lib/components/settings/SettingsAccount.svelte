<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import { planLabel, usageRows } from "$lib/account";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { createCustomerPortalSession, currentAuthToken, getTrialMetadata, getUserSubscription, restoreAuthSession, type AuthSessionStatus, type TrialMetadata, type UserSubscription } from "$lib/tauri";

  let session = $state<AuthSessionStatus | null>(null);
  let subscription = $state<UserSubscription | null>(null);
  let trial = $state<TrialMetadata | null>(null);
  let loading = $state(true);
  let openingPortal = $state(false);
  let error = $state("");

  async function openCustomerPortal() {
    if (openingPortal) return;
    const token = app.settings.authToken;
    if (!token) return;
    openingPortal = true;
    try {
      await openUrl(await createCustomerPortalSession(token));
      showToast("Billing portal opened in your browser.");
    } catch (cause) {
      showToast(cause instanceof Error ? cause.message : "Could not open billing portal.");
    } finally {
      openingPortal = false;
    }
  }

  $effect(() => {
    let cancelled = false;
    void (async () => {
      loading = true;
      subscription = null;
      trial = null;
      error = "";
      if (!app.settings.authToken) {
        loading = false;
        return;
      }
      try {
        const currentSession = await restoreAuthSession();
        if (cancelled) return;
        session = currentSession;
        if (currentSession.phase !== "authenticated") {
          error = "Your cloud session needs to be reconnected.";
          return;
        }
        const token = await currentAuthToken();
        if (!token) {
          error = "Your cloud session needs to be reconnected.";
          return;
        }
        subscription = await getUserSubscription(token);
        trial = await getTrialMetadata(token);
      } catch {
        error = "Could not load your subscription details.";
      } finally {
        if (!cancelled) loading = false;
      }
    })();
    return () => { cancelled = true; };
  });
</script>

<div class="settings-section">

  {#if !app.settings.authToken}
    <div class="empty-inline">
      <MaterialIcon name="account_circle" size={24} />
      <p>Connect your account in Settings → AI Chat → Backend Auth Token to see account info.</p>
    </div>
  {:else if loading}
    <div class="account-skeleton" aria-label="Loading account details" aria-busy="true"><span></span><span></span><span></span></div>
  {:else if session?.phase === "authenticated" && subscription}
    <div class="acct-card">
      <div class="acct-avatar"><MaterialIcon name="person" size={32} /></div>
      <div class="acct-details">
        <div class="acct-name">{session.display_name || session.email || "User"}</div>
        <div class="acct-email">{session.email || ""}</div>
        <div class="acct-plan">
          <span class="plan-badge" class:pro={subscription.subscription.plan !== "basic"}>{planLabel(subscription.subscription.plan)}</span>
        </div>
      </div>
    </div>

    {#if trial?.trial_expired}
      <p class="sub">Your trial has ended. Continue with {trial.plan_after_trial} or manage your subscription.</p>
    {:else if trial && trial.trial_remaining_seconds > 0}
      <p class="sub">Trial: {Math.ceil(trial.trial_remaining_seconds / 86400)} day{Math.ceil(trial.trial_remaining_seconds / 86400) === 1 ? "" : "s"} remaining.</p>
    {/if}

    <h3>Plan usage</h3>
    <div class="plan-grid">
      {#each usageRows(subscription) as row (row.label)}
        <div class="plan-row"><span>{row.label}</span><span class="mono">{row.value}</span></div>
      {/each}
    </div>

    {#if subscription.show_subscription_ui}
      <div style="display:flex;gap:8px;margin-top:12px">
        <button class="ghost sm" style="display:flex;align-items:center;gap:6px" onclick={() => void openCustomerPortal()} disabled={openingPortal}>
          <MaterialIcon name="open_in_new" size={14} /> {openingPortal ? "Opening…" : "Manage Subscription"}
        </button>
      </div>
    {/if}
  {:else}
    <p class="sub">{error || "Could not load account info."}</p>
  {/if}
</div>

<style>
  .acct-card { display:flex; align-items:center; gap:14px; padding:14px; background:var(--surface); border-radius:8px; margin-bottom:16px; }
  .acct-avatar { width:48px; height:48px; border-radius:50%; background:var(--border); display:flex; align-items:center; justify-content:center; color:var(--text-muted); }
  .acct-details { flex:1; }
  .acct-name { font-size:15px; font-weight:600; }
  .acct-email { font-size:12px; color:var(--text-muted); }
  .acct-plan { margin-top:4px; }
  .plan-badge { font-size:11px; padding:2px 8px; border-radius:4px; background:var(--border); text-transform:capitalize; }
  .plan-badge.pro { background:#2d7; color:#000; }
  .plan-grid { display:flex; flex-direction:column; gap:6px; }
  .plan-row { display:flex; justify-content:space-between; font-size:13px; padding:4px 0; border-bottom:1px solid var(--border); }
  .mono { font-family:monospace; font-size:12px; color:var(--text-muted); }
  .empty-inline { display:flex; flex-direction:column; align-items:center; gap:8px; padding:24px; color:var(--text-muted); text-align:center; }
  .account-skeleton { display:grid; gap:8px; }
  .account-skeleton span { height:14px; border-radius:4px; background:var(--surface); animation:pulse 1.2s ease-in-out infinite alternate; }
  .account-skeleton span:first-child { height:76px; }
  .account-skeleton span:last-child { width:55%; }
  @keyframes pulse { from { opacity:.55; } to { opacity:1; } }
</style>
