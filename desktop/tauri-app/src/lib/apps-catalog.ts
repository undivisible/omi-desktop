export type MarketplaceApp = {
  id: string;
  name: string;
  description: string;
  category: string;
  enabled: boolean;
};

export function marketplaceApps(payload: unknown): MarketplaceApp[] {
  const root = payload && typeof payload === "object" ? payload as Record<string, unknown> : {};
  const groups = Array.isArray(root.groups) ? root.groups : [{ data: root.data }];
  return groups.flatMap((group) => {
    const record = group && typeof group === "object" ? group as Record<string, unknown> : {};
    return Array.isArray(record.data) ? record.data : [];
  }).flatMap((item) => {
    const record = item && typeof item === "object" ? item as Record<string, unknown> : {};
    const id = typeof record.id === "string" ? record.id : "";
    const name = typeof record.name === "string" ? record.name : "";
    if (!id || !name || record.deleted === true) return [];
    return [{
      id,
      name,
      description: typeof record.description === "string" ? record.description : "",
      category: typeof record.category === "string" ? record.category : "Apps",
      enabled: record.enabled === true,
    }];
  });
}
