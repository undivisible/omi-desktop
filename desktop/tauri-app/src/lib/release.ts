export type UpdateChannel = "stable" | "beta";

export function latestDesktopDownloadUrl(channel: UpdateChannel = "stable"): string {
  return `https://api.omi.me/v2/desktop/download/latest?channel=${channel}`;
}
