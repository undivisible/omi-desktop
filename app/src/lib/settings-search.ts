export function fuzzyIncludes(value: string, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  const haystack = value.toLowerCase();
  const words = haystack.split(/[\s,/_-]+/).filter(Boolean);
  if (words.some((word) => word === needle)) return true;
  if (haystack.includes(needle)) return true;
  let index = 0;
  for (const character of haystack) {
    if (character === needle[index]) index += 1;
    if (index === needle.length) return true;
  }
  return false;
}
