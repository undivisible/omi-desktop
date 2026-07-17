export function canAdvanceOnboarding(step: number, name: string, languages: string[]): boolean {
  if (step === 1) return Boolean(name.trim());
  if (step === 2) return languages.length > 0;
  return true;
}

export function canGoBackOnboarding(step: number): boolean {
  return step > 0;
}

export function onboardingGoalName(value: string): string | undefined {
  const name = value.trim();
  return name || undefined;
}

export function onboardingDisplayName(value: string): string {
  return value.trim();
}

export const onboardingAcquisitionSources = [
  "TikTok",
  "YouTube",
  "Instagram",
  "X",
  "Reddit",
  "LinkedIn",
  "Friend",
  "Coworker",
  "Event",
  "App Store",
  "Google Search",
  "Other",
] as const;

export const mobileOnboardingSteps = [
  { label: "Account", icon: "account_circle" },
  { label: "Permissions", icon: "back_hand" },
  { label: "Consent", icon: "shield" },
  { label: "Name", icon: "person" },
  { label: "Languages", icon: "language" },
  { label: "Source", icon: "explore" },
  { label: "AI", icon: "auto_awesome" },
  { label: "Notes", icon: "note" },
  { label: "Graph", icon: "account_tree" },
  { label: "Goal", icon: "flag" },
  { label: "Notifications", icon: "notifications" },
  { label: "Review", icon: "checklist" },
] as const;

export const desktopOnboardingSteps = [
  { label: "Account", icon: "account_circle" },
  { label: "Permissions", icon: "back_hand" },
  { label: "Name", icon: "person" },
  { label: "Languages", icon: "language" },
  { label: "AI", icon: "auto_awesome" },
  { label: "Scan", icon: "search" },
  { label: "Floating Bar", icon: "chat" },
  { label: "Voice", icon: "keyboard_voice" },
  { label: "Voice response", icon: "record_voice_over" },
  { label: "Voice Profile", icon: "record_voice_over" },
  { label: "Device", icon: "bluetooth" },
] as const;

export const desktopOnlyStepLabels = ["Scan", "Floating Bar", "Voice", "Voice response", "Voice Profile", "Device"] as const;

export function isDesktopOnlyStep(label: string): boolean {
  return (desktopOnlyStepLabels as readonly string[]).includes(label);
}

export function mobileOnboardingFlow(): readonly string[] {
  return mobileOnboardingSteps.map((step) => step.label);
}

export const mobilePermissionsExplanation =
  "Omi needs microphone access to capture speech, transcribe conversations, and power voice features. Grant microphone permission to continue.";

export function onboardingAcquisitionSource(selected: string, other: string): string | undefined {
  if (!onboardingAcquisitionSources.includes(selected as (typeof onboardingAcquisitionSources)[number])) return undefined;
  const source = selected === "Other" ? other.trim() : selected;
  return source || undefined;
}

export function canPersistAiConsent(agreed: boolean): boolean {
  return agreed;
}

export function onboardingSaveError(cause: unknown, fallback: string): string {
  return cause instanceof Error ? cause.message : fallback;
}
