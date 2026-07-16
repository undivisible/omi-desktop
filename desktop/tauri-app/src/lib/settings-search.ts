export function fuzzyIncludes(value: string, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  let index = 0;
  for (const character of value.toLowerCase()) {
    if (character === needle[index]) index += 1;
    if (index === needle.length) return true;
  }
  return false;
}
