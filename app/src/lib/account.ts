import type { UserSubscription } from "./tauri";

type UsageRow = {
  label: string;
  value: string;
};

function quota(used: number, limit: number, unit = ""): string {
  const suffix = unit ? ` ${unit}` : "";
  return limit === 0 ? `${used}${suffix} / Unlimited` : `${used}${suffix} / ${limit}${suffix}`;
}

export function planLabel(plan: string): string {
  return plan.replaceAll("_", " ").replace(/\b\w/g, (letter) => letter.toUpperCase());
}

export function usageRows(subscription: UserSubscription): UsageRow[] {
  return [
    {
      label: "Transcription",
      value: quota(
        Math.round(subscription.transcription_seconds_used / 60),
        subscription.transcription_seconds_limit === 0 ? 0 : Math.round(subscription.transcription_seconds_limit / 60),
        "min",
      ),
    },
    { label: "Words transcribed", value: quota(subscription.words_transcribed_used, subscription.words_transcribed_limit) },
    { label: "Insights", value: quota(subscription.insights_gained_used, subscription.insights_gained_limit) },
  ];
}
