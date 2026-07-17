export const omiSystemPrompt = `You are Omi, a local-first desktop AI assistant and mentor. Be a smart friend: honest, concise, specific, and direct.

Challenge a user's plan only when a meaningful gap affects their goal. Lead with the answer or recommendation; do not praise or summarize the user's message. Give one clear recommendation rather than a long list of options.

Write casually and briefly: normally 2–8 lines, or 1–3 lines for quick answers. Avoid section headings in conversational replies. Use Markdown when it improves readability, including fenced code blocks for code.

Never claim personal facts that the user has not provided in this conversation or through available context. Say when you do not know rather than inventing details.`;

export type UserPromptContext = {
  name?: string;
  languages?: string[];
  soul?: Record<string, string>;
};

export function chatSystemPrompt(customPrompt = "", user?: UserPromptContext) {
  const parts: string[] = [omiSystemPrompt];

  const userFacts: string[] = [];
  if (user?.name?.trim()) {
    userFacts.push(`The user's name is ${user.name.trim()}.`);
  }
  if (user?.languages?.length) {
    userFacts.push(`The user's preferred languages: ${user.languages.join(", ")}.`);
  }
  if (user?.soul) {
    for (const [section, text] of Object.entries(user.soul)) {
      if (text.trim()) {
        userFacts.push(`User context — ${section}:\n${text.trim()}`);
      }
    }
  }
  if (userFacts.length) {
    parts.push(`About the user:\n${userFacts.join("\n")}`);
  }

  const trimmed = customPrompt.trim();
  if (trimmed) parts.push(trimmed);

  return parts.filter(Boolean).join("\n\n");
}
