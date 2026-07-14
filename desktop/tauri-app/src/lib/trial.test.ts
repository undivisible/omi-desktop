import { expect, test } from "bun:test";
import { trialNudge, trialNudgeMessage } from "./trial";

test("selects the most urgent trial warning", () => {
  expect(trialNudge({ trial_remaining_seconds: 86400, trial_expired: false, plan_after_trial: "Free" })).toBe("day");
  expect(trialNudge({ trial_remaining_seconds: 3600, trial_expired: false, plan_after_trial: "Free" })).toBe("hour");
  expect(trialNudge({ trial_remaining_seconds: 0, trial_expired: true, plan_after_trial: "Free" })).toBe("expired");
  expect(trialNudgeMessage("expired").title).toBe("Trial Ended");
});
