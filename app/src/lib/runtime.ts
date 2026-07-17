export function isMobileUserAgent(userAgent = typeof navigator === "undefined" ? "" : navigator.userAgent): boolean {
  return /Android|iPhone|iPad|iPod/i.test(userAgent);
}

export async function microphonePermissionGranted(
  query = typeof navigator === "undefined" ? undefined : navigator.permissions?.query.bind(navigator.permissions),
): Promise<boolean | undefined> {
  if (!query) return undefined;
  try {
    return (await query({ name: "microphone" } as unknown as PermissionDescriptor)).state === "granted";
  } catch {
    return undefined;
  }
}

export async function requestMicrophonePermission(
  getUserMedia = typeof navigator === "undefined" ? undefined : navigator.mediaDevices?.getUserMedia.bind(navigator.mediaDevices),
  query = typeof navigator === "undefined" ? undefined : navigator.permissions?.query.bind(navigator.permissions),
): Promise<boolean> {
  if (!getUserMedia) return false;
  try {
    const stream = await getUserMedia({ audio: true });
    stream.getTracks().forEach((track) => track.stop());
    return true;
  } catch {
    return (await microphonePermissionGranted(query)) ?? false;
  }
}
