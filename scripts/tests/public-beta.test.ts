import { expect, test } from "bun:test";
import { checkArtifact, verifyImage } from "../public-beta";

const team = "ABC1234567";
const details = [
  "Identifier=com.hadhwaryu.hemanwhisper",
  "Authority=Developer ID Application: Example (ABC1234567)",
  "TeamIdentifier=ABC1234567",
  "CodeDirectory v=20500 size=123 flags=0x10000(runtime) hashes=4",
].join("\n");

test("require the app identity, expected signing team and hardened runtime", () => {
  expect(() => checkArtifact(details, team, true)).not.toThrow();
  for (const invalid of [
    "",
    details.replace("Developer ID Application", "Local"),
    details.replace("hemanwhisper", "differentapp"),
    details.replace("runtime", "none"),
    details.replace("TeamIdentifier=A", "TeamIdentifier=B"),
  ]) {
    expect(() => checkArtifact(invalid, team, true)).toThrow();
  }
});

test("image may have a different identifier but must have the same publisher", () => {
  const dmg = details.split("\n").slice(1, 3).join("\n");
  expect(() => checkArtifact(dmg, team, false)).not.toThrow();
  expect(() => checkArtifact(dmg, "ABCD123456", false)).toThrow();
});

test("reject missing inputs, an app path and a missing disk image before mounting", () => {
  expect(() => verifyImage("", team, "1.0.0")).toThrow("Usage");
  expect(() => verifyImage("example.app", team, "1.0.0")).toThrow("Usage");
  expect(() =>
    verifyImage("__missing_whisperpace_beta_candidate__.dmg", "", "1.0.0"),
  ).toThrow("Usage");
  expect(() =>
    verifyImage("__missing_whisperpace_beta_candidate__.dmg", team, ""),
  ).toThrow("Usage");
  expect(() =>
    verifyImage("__missing_whisperpace_beta_candidate__.dmg", team, "1.0.0"),
  ).toThrow("codesign");
});
