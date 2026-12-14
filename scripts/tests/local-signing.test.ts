import { test, expect } from "bun:test";
import { verifyLocalIdentity } from "../local-signing";

const pin = "A".repeat(40);
const requirement = (hash: string) =>
  'identifier "com.hadhwaryu.hemanwhisper" and certificate leaf = H"' +
  hash +
  '"';
test("a pinned local update must stay tied to the same signing key and bundle", () => {
  expect(verifyLocalIdentity(pin, requirement(pin))).toBeTrue();
  for (const wrong of [
    requirement("B".repeat(40)),
    requirement(pin).replace("hemanwhisper", "other"),
    'cdhash H"' + pin + '"',
    requirement(pin) + " or true",
    "",
  ]) {
    expect(() => verifyLocalIdentity(pin, wrong)).toThrow();
  }
  expect(() => verifyLocalIdentity("", requirement(""))).toThrow();
});
