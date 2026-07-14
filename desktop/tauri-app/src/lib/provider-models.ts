import type { Settings } from "./tauri";

export type ProviderCredential = { key: string; endpoint?: string; model?: string };

const NON_CHAT_PROVIDERS = new Set(["anthropic", "deepgram"]);

export function connectedProviders(settings: Settings, keys: Record<string, ProviderCredential>): string[] {
  return Object.entries(keys)
    .filter(([provider, credential]) => !NON_CHAT_PROVIDERS.has(provider) && Boolean(credential?.key?.trim()))
    .map(([provider]) => provider)
    .concat(settings.oauth?.grok === "connected" && !keys.grok?.key?.trim() ? ["grok"] : []);
}

export function configuredModels(provider: string, credential?: ProviderCredential): string[] {
  return credential?.model?.trim() ? [credential.model.trim()] : [];
}
