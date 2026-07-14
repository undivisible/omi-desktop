import type { TrialMetadata } from "./tauri";

export type TrialNudge = "day" | "hour" | "expired";

export function trialNudge(trial: TrialMetadata): TrialNudge | null {
  if (trial.trial_expired) return "expired";
  if (trial.trial_remaining_seconds > 0 && trial.trial_remaining_seconds <= 3600) return "hour";
  if (trial.trial_remaining_seconds > 0 && trial.trial_remaining_seconds <= 86400) return "day";
  return null;
}

export function trialNudgeMessage(nudge: TrialNudge): { title: string; body: string } {
  if (nudge === "expired") return { title: "Trial Ended", body: "Your premium trial has ended. Upgrade or continue with your own API keys." };
  if (nudge === "hour") return { title: "Less than 1 hour left", body: "Your premium trial expires soon. Manage your plan in Settings." };
  return { title: "Trial ending tomorrow", body: "Your premium trial ends in less than 24 hours. Check out plans in Settings." };
}
