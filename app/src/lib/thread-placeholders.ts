export function isPlaceholderThread(thread: { title: string; messages: unknown[] }) {
  return thread.messages.length === 0 && (thread.title === "Welcome" || thread.title === "Floating Bar");
}
