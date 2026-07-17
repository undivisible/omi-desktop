import { app } from "$lib/app.svelte";
import { chatEndpoint } from "$lib/chat-provider";
import { fetchModelsDevCatalog } from "$lib/models-dev";
import { providerModelTiers } from "$lib/provider-model-tiers";
import type { ProviderCredential } from "$lib/provider-models";
import { listProviderModels, saveSettings } from "$lib/tauri";

const requests = new Map<string, Promise<string[]>>();

export function refreshProviderModels(provider: string, credential?: ProviderCredential): Promise<string[]> {
  const endpoint = chatEndpoint(provider, credential?.endpoint);
  const requestKey = [provider, endpoint, credential?.key || ""].join("\u0000");
  const pending = requests.get(requestKey);
  if (pending) return pending;
  const request = Promise.all([listProviderModels(provider, credential?.key, endpoint), fetchModelsDevCatalog(provider)])
    .then(([models, catalog]) => {
      const current = app.providerKeys[provider];
      if (current?.key === credential?.key && chatEndpoint(provider, current?.endpoint) === endpoint) {
        app.providerModels = { ...app.providerModels, [provider]: models };
        app.settings.providerTierModels = {
          ...app.settings.providerTierModels,
          [provider]: providerModelTiers(provider, current, models, catalog),
        };
        void saveSettings(app.settings);
      }
      return models;
    })
    .finally(() => requests.delete(requestKey));
  requests.set(requestKey, request);
  return request;
}
