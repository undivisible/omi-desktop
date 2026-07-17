import { availableProviderModels, type ProviderCredential } from "./provider-models";

export type ChatCommand =
  | { kind: "model"; query: string }
  | { kind: "help" };

export type ModelSelection = { provider: string; model: string };

export function parseChatCommand(input: string): ChatCommand | null {
  const text = input.trim();
  if (!text.startsWith("/")) return null;
  const body = text.slice(1).trim();
  if (!body) return { kind: "help" };
  const space = body.search(/\s/);
  const name = (space === -1 ? body : body.slice(0, space)).toLowerCase();
  const rest = space === -1 ? "" : body.slice(space + 1).trim();
  if (name === "model") return { kind: "model", query: rest };
  if (name === "help" || name === "?") return { kind: "help" };
  return null;
}

export function chatCommandHelp(): string {
  return ["/model — open model picker", "/model name — select matching model"].join("\n");
}

function normalize(value: string): string {
  return value.trim().toLowerCase().replace(/[\s_]+/g, "-");
}

export function resolveModelSelection(
  query: string,
  providers: string[],
  credentials: Record<string, ProviderCredential>,
  discovered: Record<string, string[]> = {},
): ModelSelection | null {
  const term = normalize(query);
  if (!term) return null;
  const options = providers.flatMap((provider) =>
    availableProviderModels(provider, credentials[provider], discovered[provider]).map((model) => ({
      provider,
      model,
    })),
  );
  if (!options.length) return null;

  const exact = options.find((option) => normalize(option.model) === term);
  if (exact) return exact;

  const prefixed = options.filter((option) => normalize(option.model).startsWith(term));
  if (prefixed.length === 1) return prefixed[0];

  const includes = options.filter((option) => normalize(option.model).includes(term) || normalize(`${option.provider}-${option.model}`).includes(term));
  if (includes.length === 1) return includes[0];
  return null;
}
