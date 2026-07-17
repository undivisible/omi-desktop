import type { ModelsDevCatalog, ModelsDevModel } from "./provider-model-tiers";

const aliases: Record<string, string[]> = { grok: ["xai"], gemini: ["google"], mimo: ["xiaomi"] };
type ModelsDevApi = Record<string, { models?: Record<string, ModelsDevModel> }>;
let catalogRequest: Promise<ModelsDevApi> | undefined;

export function modelsDevCatalogFor(provider: string, payload: Record<string, { models?: Record<string, ModelsDevModel> }>): ModelsDevCatalog {
  const catalogs = [provider, ...(aliases[provider] || [])]
    .flatMap((id) => Object.entries(payload[id]?.models || {}));
  return Object.fromEntries(catalogs);
}

export async function fetchModelsDevCatalog(provider: string): Promise<ModelsDevCatalog> {
  if (!catalogRequest) {
    catalogRequest = fetch("https://models.dev/api.json")
      .then((response) => response.ok ? response.json() : {})
      .then((payload: ModelsDevApi) => payload)
      .catch(() => ({}));
  }
  return modelsDevCatalogFor(provider, await catalogRequest);
}
