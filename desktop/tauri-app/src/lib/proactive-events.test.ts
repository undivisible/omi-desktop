import { expect, test } from "bun:test";
import { proactiveHomeCards } from "./proactive-events";

test("puts ranked proactive events first in home card form", () => {
  const cards = proactiveHomeCards([
    { id: "task:urgent", kind: "task", title: "Ship smoke test", detail: "Due within the hour" },
  ]);
  expect(JSON.stringify(cards)).toBe(
    JSON.stringify([
      {
        id: "proactive-task:urgent",
        kind: "task",
        title: "Ship smoke test",
        body: "Due within the hour",
        when: "Now",
      },
    ]),
  );
});
