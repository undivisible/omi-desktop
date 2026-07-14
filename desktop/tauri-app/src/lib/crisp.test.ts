import { expect, test } from "bun:test";
import { crispEmbedUrl, crispNotificationBody, newCrispMessages } from "./crisp";

test("builds the authenticated Crisp embed URL", () => {
  const url = new URL(crispEmbedUrl("omi@example.com", "Omi User"));
  expect(url.searchParams.get("website_id")).toBe("0dcf3d1f-863d-4576-a534-31f2bb102ae5");
  expect(url.searchParams.get("user_email")).toBe("omi@example.com");
  expect(url.searchParams.get("user_nickname")).toBe("Omi User");
});

test("orders only Crisp messages that have not been notified", () => {
  expect(JSON.stringify(newCrispMessages([{ text: "second", timestamp: 2 }, { text: "first", timestamp: 1 }], 1))).toBe(
    JSON.stringify([{ text: "second", timestamp: 2 }]),
  );
  expect(crispNotificationBody("a".repeat(101))).toBe(`${"a".repeat(100)}...`);
});
