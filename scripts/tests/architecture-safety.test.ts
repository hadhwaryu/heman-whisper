import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { summary } from "../dictation-latency";

test("latency reports missing confirmations and separates warm modes", () => {
  const rows = Array.from({ length: 30 }, () => ({
    mode: "Light",
    state: "warm",
    listening: 120,
    insertion: 800,
  }));
  const result = summary([
    ...rows,
    { mode: "Smart", state: "cold", listening: 200, insertion: null },
  ]);
  expect(result["warm Light"].p95).toBe(800);
  expect(result["cold Smart"].unconfirmed).toBe(1);
  expect(result["cold Smart"].p95).toBeNull();
  expect(result["cold Smart"].pass).toBe(false);
});
test("local and hosted regression commands stay aligned", () => {
  const workflow = readFileSync(".github/workflows/application.yml", "utf8");
  for (const step of [
    "cargo test --locked",
    "bun run build",
    "bun test scripts/tests",
    "bun run test:playwright",
    "unittest discover -s evaluations",
    "bun run lint",
  ])
    expect(workflow).toContain(step);
});
