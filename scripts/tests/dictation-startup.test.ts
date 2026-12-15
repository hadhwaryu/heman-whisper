import { expect, test } from "bun:test";

test("register the recorder before starting the dictation worker", async () => {
  const source = await Bun.file(
    new URL("../../src-tauri/src/lib.rs", import.meta.url),
  ).text();
  const setup = source.slice(source.indexOf("fn initialize_core_logic("));
  const core = setup.slice(0, setup.indexOf("\n}"));
  const recorder = core.indexOf(".manage(recording_manager");
  expect(recorder).toBeGreaterThanOrEqual(0);
  expect(core.indexOf("TranscriptionCoordinator::new(")).toBeGreaterThan(recorder);
  expect(source.match(/TranscriptionCoordinator::new\(/g)).toHaveLength(1);
});
