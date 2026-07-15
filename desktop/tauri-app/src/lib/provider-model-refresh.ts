import { app } from "$lib/app.svelte";
import { chatEndpoint } from "$lib/chat-provider";
import type { ProviderCredential } from "$lib/provider-models";
import { listProviderModels } from "$lib/tauri";

const requests = new Map<string, Promise<string[]>>();

export function refreshProviderModels(provider: string, credential?: ProviderCredential): Promise<string[]> {
  const pending = requests.get(provider);
  if (pending) return pending;
  const request = listProviderModels(provider, credential?.key, chatEndpoint(provider, credential?.endpoint))
    .then((models) => {
      app.providerModels = { ...app.providerModels, [provider]: models };
      return models;
    })
    .finally(() => requests.delete(provider));
  requests.set(provider, request);
  return request;
}
