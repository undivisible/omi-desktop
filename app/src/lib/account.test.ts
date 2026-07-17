import { expect, test } from "bun:test";
import { planLabel, usageRows } from "./account";

test("formats subscription plans and finite usage", () => {
  expect(planLabel("pro_plus")).toBe("Pro Plus");
  expect(
    usageRows({
      subscription: { plan: "pro", status: "active" },
      transcription_seconds_used: 121,
      transcription_seconds_limit: 600,
      words_transcribed_used: 10,
      words_transcribed_limit: 100,
      insights_gained_used: 1,
      insights_gained_limit: 10,
      show_subscription_ui: true,
    })[0].value,
  ).toBe("2 min / 10 min");
});

test("keeps zero subscription limits unlimited", () => {
  expect(
    JSON.stringify(usageRows({
      subscription: { plan: "unlimited", status: "active" },
      transcription_seconds_used: 60,
      transcription_seconds_limit: 0,
      words_transcribed_used: 4,
      words_transcribed_limit: 0,
      insights_gained_used: 2,
      insights_gained_limit: 0,
      show_subscription_ui: false,
    }).map((row) => row.value)),
  ).toBe('["1 min / Unlimited","4 / Unlimited","2 / Unlimited"]');
});
