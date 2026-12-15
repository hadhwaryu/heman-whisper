import { expect, test } from "@playwright/test";
import { LiveDraft } from "../src/overlay/liveDraft";

function draft(text = "use Angular today") {
  const d = new LiveDraft();
  d.stream(text);
  return d;
}

test("leave untouched cleanup alone, and place speech at a selection", () => {
  const d = draft();
  d.select(4, 11);
  d.stream("Use Angular today.");
  expect(d.edited).toBe(false);
  d.stream("Use Angular today React");
  expect(d.text).toBe("use React today");
  expect(d.edited).toBe(true);
  expect(d.start).toBe(9);
});

test("delete in the middle and update only new tentative speech", () => {
  const d = draft();
  d.edit("use  today", 4, 4);
  d.stream("use Angular today real");
  d.stream("use Angular today React");
  d.stream("Use Angular today, React and TS.", true);
  expect(d.text).toBe("use React and TS. today");
  expect(d.start).toBe(d.end);
  expect(d.start).toBe(17);
});

test("delete all, receive late revisions and resume", () => {
  const d = draft();
  d.edit("", 0, 0);
  d.stream("Use");
  d.stream("Use angular today.");
  expect(d.text).toBe("");
  d.stream("Use Angular today hello hello", true);
  expect(d.text).toBe("hello hello");
});

test("typed edits survive final punctuation, undo and redo", () => {
  const d = draft("hello");
  d.edit("hello 🐑", 8, 8);
  d.undo();
  expect(d.text).toBe("hello");
  d.redo();
  d.stream("Hello.", true);
  expect(d.text).toBe("hello 🐑");
  expect(d.start).toBe(8);
});

test("undo across new speech keeps the added words", () => {
  const d = draft("hello world");
  d.edit("hello Earth", 11, 11);
  d.stream("hello world again");
  d.undo();
  expect(d.text).toBe("hello world again");
  d.redo();
  expect(d.text).toBe("hello Earth again");
});

test("protect repeated edits, including when a word splits", () => {
  const d = draft("use frontend");
  d.edit("use UI", 6, 6);
  d.stream("use front end testing");
  expect(d.text).toBe("use UI testing");
  d.edit("use UI tests", 12, 12);
  d.stream("use front end testing again", true);
  expect(d.text).toBe("use UI tests again");
});

test("new speech at a caret between words has natural spacing", () => {
  const d = draft("two words");
  d.select(3, 3);
  d.stream("two words more");
  expect(d.text).toBe("two more words");
  expect(d.start).toBe(8);
});

test("keep a quoted or technical name at the start of new speech", () => {
  const d = draft("use Angular");
  d.edit("use ", 4, 4);
  d.stream("Use Angular, “React”");
  expect(d.text).toBe("use “React”");
  d.stream("Use Angular, .NET", true);
  expect(d.text).toBe("use .NET");
});

test("do not resurrect deleted text when recognition adds a word before it", () => {
  const d = draft("use Angular");
  d.edit("use ", 4, 4);
  d.stream("please use Angular React", true);
  expect(d.text).toBe("use React");
});

test("discard superseded tentative speech when the final result retracts it", () => {
  const d = draft("use Angular");
  d.edit("use React", 9, 9);
  d.stream("use Angular again");
  d.stream("Use Angular.", true);
  expect(d.text).toBe("use React");
});

test("no deleted word returns across punctuation without a space", () => {
  const d = draft("obsolete");
  d.edit("new", 3, 3);
  d.stream("obsolete,more", true);
  expect(d.text).toBe("new more");
});

test("a revised prefix cannot revive a single deleted word", () => {
  const d = draft("Angular");
  d.edit("", 0, 0);
  d.stream("Use Angular React", true);
  expect(d.text).toBe("React");
});

test("a word inserted before the deleted ending does not restore it", () => {
  const d = draft("use Angular");
  d.edit("use ", 4, 4);
  d.stream("use the Angular React", true);
  expect(d.text).toBe("use React");
});

test("continue unspaced speech after a deletion", () => {
  const d = draft("你好世界");
  d.edit("你好", 2, 2);
  d.stream("你好世界明天", true);
  expect(d.text).toBe("你好明天");
});
