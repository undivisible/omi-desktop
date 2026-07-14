import type { ProactiveEvent } from "./tauri";

type ProactiveHomeCard = {
  id: string;
  kind: "task" | "memory" | "appointment";
  title: string;
  body: string;
  when: string;
};

export function proactiveHomeCards(events: ProactiveEvent[]): ProactiveHomeCard[] {
  return events.map((event) => ({
    id: `proactive-${event.id}`,
    kind: event.kind === "appointment" ? "appointment" : event.kind,
    title: event.title,
    body: event.detail,
    when: "Now",
  }));
}
