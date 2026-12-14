import assert from "node:assert/strict";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { useSettingsStore } from "./settingsStore";

const calls: unknown[] = [];
const previousWindow = Object.getOwnPropertyDescriptor(globalThis, "window");
Object.defineProperty(globalThis, "window", { value: {}, configurable: true });
try {
  mockIPC((command, args) => {
    calls.push([command, args]);
    return null;
  });
  for (const enabled of [true, false]) {
    await useSettingsStore.getState().updateSetting("noise_reduction", enabled);
    assert.deepEqual(calls.shift(), [
      "change_noise_reduction_setting",
      { enabled },
    ]);
  }
} finally {
  clearMocks();
  if (previousWindow)
    Object.defineProperty(globalThis, "window", previousWindow);
  else Reflect.deleteProperty(globalThis, "window");
}
