export type MarketplaceApp = {
  id: string;
  name: string;
  description: string;
  category: string;
  group: string;
  image: string;
  enabled: boolean;
};

export function marketplaceApps(payload: unknown): MarketplaceApp[] {
  const root = payload && typeof payload === "object" ? payload as Record<string, unknown> : {};
  const groups = Array.isArray(root.groups) ? root.groups : [{ data: root.data }];
  return groups.flatMap((group) => {
    const groupRecord = group && typeof group === "object" ? group as Record<string, unknown> : {};
    const capability = groupRecord.capability && typeof groupRecord.capability === "object" ? groupRecord.capability as Record<string, unknown> : {};
    const groupTitle = typeof capability.title === "string" ? capability.title : "Apps";
    const items = Array.isArray(groupRecord.data) ? groupRecord.data : [];
    return items.flatMap((item) => {
      const record = item && typeof item === "object" ? item as Record<string, unknown> : {};
      const id = typeof record.id === "string" ? record.id : "";
      const name = typeof record.name === "string" ? record.name : "";
      if (!id || !name || record.deleted === true) return [];
      return [{
        id,
        name,
        description: typeof record.description === "string" ? record.description : "",
        category: typeof record.category === "string" ? record.category : "Apps",
        group: groupTitle,
        image: typeof record.image === "string" ? record.image : "",
        enabled: record.enabled === true,
      }];
    });
  });
}
