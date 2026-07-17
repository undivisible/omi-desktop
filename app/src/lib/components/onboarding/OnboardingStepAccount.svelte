<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import { currentAuthToken, firebaseSignInWithEmailPassword, firebaseSignUpWithEmailPassword, saveSettings } from "$lib/tauri";

  let { next }: { next: () => void } = $props();
  let email = $state("");
  let password = $state("");
  let loading = $state(false);
  let error = $state("");

  async function authenticate(createAccount: boolean) {
    if (loading) return;
    loading = true;
    error = "";
    try {
      await (createAccount ? firebaseSignUpWithEmailPassword(email, password) : firebaseSignInWithEmailPassword(email, password));
      const token = await currentAuthToken();
      if (!token) throw new Error("Firebase sign-in did not return a session");
      app.settings.authToken = token;
      await saveSettings(app.settings);
      password = "";
      showToast("Account connected");
      next();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not connect account";
    } finally {
      loading = false;
    }
  }
</script>

<div class="account-step">
  <h1>Sign in to Omi</h1>
  <p>Use your plan across Omi. You can skip this and keep using BYOK or provider login.</p>
  <input bind:value={email} placeholder="Email" type="email" autocomplete="email" aria-label="Email" />
  <input bind:value={password} placeholder="Password" type="password" autocomplete="current-password" aria-label="Password" />
  <div class="actions">
    <button type="button" class="secondary" disabled={loading} onclick={() => void authenticate(false)}>{loading ? "Connecting…" : "Sign in"}</button>
    <button type="button" disabled={loading} onclick={() => void authenticate(true)}>Create account</button>
  </div>
  {#if error}<p class="error">{error}</p>{/if}
  <button type="button" class="skip" onclick={next}>Skip for now</button>
</div>

<style>
  .account-step { display:flex; flex:1; flex-direction:column; align-items:center; justify-content:center; gap:12px; margin:auto; width:min(100%,400px); text-align:center; }
  h1,p { margin:0; } p { color:var(--text-muted); } input { box-sizing:border-box; width:100%; padding:11px; border:1px solid var(--border); border-radius:8px; background:var(--bg-element); color:var(--text); font:inherit; } .actions { display:flex; gap:8px; } button { border:0; border-radius:8px; padding:10px 14px; background:var(--text); color:var(--bg); font:inherit; cursor:pointer; } button:disabled { opacity:.6; cursor:wait; } .secondary,.skip { border:1px solid var(--border); background:transparent; color:var(--text); } .skip { margin-top:6px; color:var(--text-muted); } .error { color:var(--warn); font-size:13px; }
</style>
