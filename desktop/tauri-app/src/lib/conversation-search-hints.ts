export const defaultConversationSearchHints = [
  "Find a conversation about a project",
  "What did I say about my plans?",
  "Show discussions from last month",
];

export function parseConversationSearchHints(content: string): string[] {
  return content
    .split("\n")
    .map((line) => line.replace(/^\s*(?:[-*]|\d+[.)])\s*/, "").replace(/[“”"]/g, "").trim())
    .filter((line) => line.length > 3 && line.length < 96)
    .slice(0, 3);
}
