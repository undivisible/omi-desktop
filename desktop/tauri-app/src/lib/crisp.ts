const embed = "https://go.crisp.chat/chat/embed/";
const websiteId = "0dcf3d1f-863d-4576-a534-31f2bb102ae5";

export type CrispMessage = { text: string; timestamp: number };

export function crispEmbedUrl(email?: string | null, name?: string | null) {
  const url = new URL(embed);
  url.searchParams.set("website_id", websiteId);
  if (email) url.searchParams.set("user_email", email);
  if (name) url.searchParams.set("user_nickname", name);
  return url.toString();
}

export function newCrispMessages(messages: CrispMessage[], afterTimestamp: number) {
  return messages.filter((message) => message.timestamp > afterTimestamp).sort((a, b) => a.timestamp - b.timestamp);
}

export function crispNotificationBody(text: string) {
  return text.length > 100 ? `${text.slice(0, 100)}...` : text;
}
