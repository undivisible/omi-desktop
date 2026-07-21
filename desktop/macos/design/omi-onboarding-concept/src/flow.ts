export const steps = ["Intro", "Access", "Scan", "You", "Use"] as const;

export const permissions = [
  "microphone",
  "screen_recording",
  "accessibility",
  "full_disk_access",
] as const;

export type Permission = (typeof permissions)[number];

export function allPermissionsGranted(granted: ReadonlySet<Permission>) {
  return permissions.every((permission) => granted.has(permission));
}

export function moveStep(current: number, direction: -1 | 1) {
  return Math.min(Math.max(current + direction, 0), steps.length - 1);
}

export function toggleLanguage(current: string[], language: string) {
  if (current.includes(language)) {
    return current.length === 1
      ? current
      : current.filter((item) => item !== language);
  }
  return [...current, language];
}

export function isShakeReversal(
  previousDirection: number,
  direction: number,
  elapsedMilliseconds: number,
  movement: number,
) {
  return (
    Math.abs(movement) >= 7 &&
    previousDirection !== 0 &&
    direction !== previousDirection &&
    elapsedMilliseconds < 260
  );
}

export function advanceShakeProgress(current: number, movement: number) {
  return Math.min(100, current + Math.min(20, Math.abs(movement)));
}
