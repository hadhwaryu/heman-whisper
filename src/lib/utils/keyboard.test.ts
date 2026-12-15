import assert from "node:assert/strict";
import {
  bindingKeys,
  formatKeyCombination,
  getKeyName,
  isComposingKeyEvent,
  isOnlyModifiers,
  keycapLabel,
  keycapLabels,
  spaceDoesNotClick,
} from "./keyboard";

const keyboardEvent = (value: { code?: string; key?: string }): KeyboardEvent =>
  value as KeyboardEvent;

const compoundKeys = [
  ["ScrollLock", "scrolllock", "Scroll Lock"],
  ["CapsLock", "capslock", "Caps Lock"],
  ["NumLock", "numlock", "Num Lock"],
  ["PageUp", "pageup", "Page Up"],
  ["PageDown", "pagedown", "Page Down"],
  ["PrintScreen", "printscreen", "Print Screen"],
] as const;

for (const [code, stored, displayed] of compoundKeys) {
  assert.equal(getKeyName(keyboardEvent({ code })), stored);
  assert.equal(formatKeyCombination(stored, "linux"), displayed);
}

assert.equal(getKeyName(keyboardEvent({ key: "CapsLock" })), "capslock");
assert.equal(
  getKeyName(keyboardEvent({ code: "AudioVolumeUp" })),
  "audiovolumeup",
);

assert.equal(formatKeyCombination("ctrl", "macos"), "Control");
assert.equal(formatKeyCombination("ctrl_right", "macos"), "Right Control");
assert.equal(formatKeyCombination("ctrl+option", "macos"), "Control + Option");
assert.equal(formatKeyCombination("ctrl", "linux"), "Ctrl");

// The physical shortcut stays stable across keyboard layouts and Shift.
for (const [code, key, expected] of [
  ["KeyQ", "a", "q"],
  ["Digit1", "!", "1"],
  ["Numpad1", "1", "numpad 1"],
] as const) {
  assert.equal(getKeyName(keyboardEvent({ code, key })), expected, code);
}

for (const [os, alt, meta, label] of [
  ["macos", "option", "command", "⌥ Space"],
  ["windows", "alt", "super", "Alt + Space"],
  ["linux", "alt", "super", "Alt + Space"],
] as const) {
  const modifier = getKeyName(keyboardEvent({ code: "AltRight" }), os);
  assert.equal(modifier, alt, os);
  assert.equal(getKeyName(keyboardEvent({ key: "Alt" }), os), alt, os);
  assert.equal(getKeyName(keyboardEvent({ code: "MetaLeft" }), os), meta, os);
  const space = getKeyName(keyboardEvent({ key: " " }), os);
  assert.equal(keycapLabel(modifier + "+" + space, os), label, os);
}

assert.deepEqual(bindingKeys(null), []);
assert.equal(isOnlyModifiers([]), false);
assert.deepEqual(bindingKeys("ctrl+shift+"), ["ctrl", "shift"]);
assert.equal(isOnlyModifiers(bindingKeys("Ctrl+Shift+")), true);
assert.equal(isOnlyModifiers(bindingKeys("ctrl+shift+space")), false);

// The full label distinguishes sides, while keycaps show printed symbols.
const sided = "ctrl_right+option_left+pageup";
assert.equal(
  formatKeyCombination(sided, "macos"),
  "Right Control + Left Option + Page Up",
);
assert.deepEqual(keycapLabels(sided, "macos"), ["⌃", "⌥", "Page Up"]);

// Some IMEs clear isComposing before the last keydown.
for (const [isComposing, keyCode, expected] of [
  [true, 13, true],
  [false, 229, true],
  [false, 13, false],
] as const) {
  assert.equal(
    isComposingKeyEvent({ isComposing, keyCode }),
    expected,
    "isComposing=" + isComposing + ", keyCode=" + keyCode,
  );
}

for (const phase of ["onKeyDown", "onKeyUp"] as const) {
  for (const key of [" ", "Enter", "a"]) {
    let prevented = false;
    const event = {
      key,
      preventDefault: () => {
        prevented = true;
      },
    } as React.KeyboardEvent<HTMLElement>;
    spaceDoesNotClick[phase](event);
    assert.equal(prevented, key === " ", phase + " " + JSON.stringify(key));
  }
}

console.log("keyboard: all assertions passed");
