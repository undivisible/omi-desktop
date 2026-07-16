<script lang="ts">
  import { onMount } from "svelte";
  import { getMeetingProfile, setMeetingProfile } from "$lib/tauri";

  type ProfileOption = {
    id: string;
    label: string;
    description: string;
  };

  const profiles: ProfileOption[] = [
    {
      id: "interview",
      label: "Interview",
      description:
        "Discreet teleprompter for job interviews with ready-to-speak answers.",
    },
    {
      id: "sales",
      label: "Sales call",
      description: "Persuasive, objection-handling responses for sales calls.",
    },
    {
      id: "meeting",
      label: "Meeting",
      description: "Clear, action-oriented talking points for professional meetings.",
    },
    {
      id: "presentation",
      label: "Presentation",
      description:
        "Confident, engaging lines for presentations, pitches, and public speaking.",
    },
    {
      id: "negotiation",
      label: "Negotiation",
      description: "Strategic, win-win responses for negotiations and deal-making.",
    },
    {
      id: "exam",
      label: "Exam",
      description: "Direct, accurate answers with minimal explanation for exams.",
    },
  ];

  let selected = $state<string>("interview");
  let loading = $state(true);
  let error = $state<string | null>(null);

  const current = $derived(profiles.find((p) => p.id === selected) ?? profiles[0]);

  onMount(async () => {
    try {
      selected = await getMeetingProfile();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  });

  async function onChange(event: Event) {
    const target = event.target as HTMLSelectElement;
    const next = target.value;
    error = null;
    try {
      const confirmed = await setMeetingProfile(next);
      selected = confirmed;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

<div class="profile-selector">
  <label class="field-label" for="meeting-profile-select">Profile</label>
  <select
    id="meeting-profile-select"
    class="select"
    value={selected}
    onchange={onChange}
    disabled={loading}
  >
    {#each profiles as profile (profile.id)}
      <option value={profile.id}>{profile.label}</option>
    {/each}
  </select>
  <p class="description">{current.description}</p>
  {#if error}
    <p class="error">{error}</p>
  {/if}
</div>

<style>
  .profile-selector {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .field-label {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: rgba(255, 255, 255, 0.5);
  }
  .select {
    appearance: none;
    background: rgba(255, 255, 255, 0.06);
    color: #e8e0e0;
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 8px;
    padding: 6px 10px;
    font-size: 13px;
    font-family: inherit;
    cursor: pointer;
  }
  .select:disabled {
    opacity: 0.5;
    cursor: progress;
  }
  .select:focus {
    outline: none;
    border-color: rgba(255, 255, 255, 0.3);
  }
  .description {
    margin: 0;
    font-size: 11px;
    line-height: 1.4;
    color: rgba(255, 255, 255, 0.55);
  }
  .error {
    margin: 0;
    font-size: 11px;
    color: #ff8888;
  }
</style>
