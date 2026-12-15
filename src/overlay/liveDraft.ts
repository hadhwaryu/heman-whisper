// A correction freezes the words already seen. Re-render the new hypothesis
// from that boundary on every update so a revised partial doesn't get appended
// twice. Offsets use the same UTF-16 units as textarea.selectionStart.
type Anchor = {
  raw: string;
  text: string;
  start: number;
  end: number;
  edited: boolean;
};

const unspaced =
  /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Thai}]/u;

function words(raw: string) {
  return Array.from(raw.matchAll(/[\p{L}\p{N}\p{M}]+/gu));
}

function afterBoundary(before: string, raw: string): string {
  if (!before.trim()) return raw.trim();
  if (!raw.trim() || before === raw) return "";
  if (raw.startsWith(before) && unspaced.test(before.slice(-2))) {
    return raw.slice(before.length).trim();
  }
  const previous = words(before);
  const current = words(raw);
  if (!previous.length)
    return raw.startsWith(before) ? raw.slice(before.length).trim() : "";

  // The decoder can change case, punctuation and even word breaks on stop.
  // Prefer an exact lexical prefix. If a tentative word was revised, align a
  // nearby shared ending, falling back to the old word count for replacements.
  const key = (word: RegExpMatchArray) => word[0].toLowerCase();
  const prefix = previous.map(key).join("");
  const updated = current.map(key).join("");
  let boundary = previous.length;
  if (updated.startsWith(prefix)) {
    let consumed = 0;
    boundary = 0;
    while (consumed < prefix.length)
      consumed += key(current[boundary++]).length;
  } else if (prefix.startsWith(updated)) {
    return "";
  } else {
    // Prefer a matching pair, then the final word alone if the decoder
    // inserted a word immediately before it. Prefer the nearest occurrence.
    const candidates = [0, -1, 1, -2, 2]
      .map((delta) => previous.length + delta)
      .filter((i) => i > 0 && i <= current.length);
    for (let width = Math.min(2, previous.length); width > 0; width--) {
      const ending = previous.slice(-width).map(key).join(" ");
      const match = candidates.find(
        (i) =>
          i >= width &&
          current
            .slice(i - width, i)
            .map(key)
            .join(" ") === ending,
      );
      if (match !== undefined) {
        boundary = match;
        break;
      }
    }
  }
  if (boundary >= current.length) return "";
  // Keep leading symbols belonging to the next word (e.g. .NET or “React”).
  const index = current[boundary].index!;
  const token =
    raw.slice(0, index).match(/(?:^|\s)([^\s\p{L}\p{N}\p{M}]*)$/u)?.[1] ?? "";
  return raw.slice(index - token.length).trimEnd();
}

function space(left: string, right: string) {
  return left &&
    right &&
    !(unspaced.test(left.slice(-2)) && unspaced.test(right.slice(0, 2))) &&
    !/[\s([{“‘/]$/u.test(left) &&
    !/^[\s.,!?;:)}\]”’/]/u.test(right)
    ? " "
    : "";
}

export class LiveDraft {
  text = "";
  start = 0;
  end = 0;
  edited = false;
  private raw = "";
  private anchor?: Anchor;
  private past: Anchor[] = [];
  private future: Anchor[] = [];

  private snapshot(): Anchor {
    const { raw, text, start, end, edited } = this;
    return { raw, text, start, end, edited };
  }

  select(start: number, end: number) {
    if (this.start === start && this.end === end) return;
    this.start = start;
    this.end = end;
    this.anchor = this.snapshot();
  }

  private remember() {
    this.past.push(this.snapshot());
    if (this.past.length > 100) this.past.shift();
    this.future = [];
  }

  edit(text: string, start: number, end: number) {
    if (text === this.text) return this.select(start, end);
    this.remember();
    this.text = text;
    this.start = start;
    this.end = end;
    this.edited = true;
    this.anchor = this.snapshot();
  }

  stream(raw: string, final = false) {
    if (!raw.trim()) return;
    const base = this.anchor;
    if (!base) {
      this.text = raw;
      this.start = this.end = raw.length;
    } else {
      const tail = afterBoundary(base.raw, raw);
      if (tail) {
        if (!this.edited) this.remember();
        const left = base.text.slice(0, base.start);
        const right = base.text.slice(base.end);
        const inserted = left + space(left, tail) + tail;
        this.text = inserted + space(inserted, right) + right;
        this.start = this.end = inserted.length;
        this.edited = true;
      } else if (final) {
        this.text = base.text;
        this.start = base.start;
        this.end = base.end;
      } else if (this.edited) {
        // Keep the last visible draft during a transient decoder rollback.
        return;
      }
    }
    this.raw = raw;
  }

  private restore(from: Anchor[], to: Anchor[]) {
    const saved = from.pop();
    if (!saved) return;
    to.push(this.snapshot());
    this.edited = saved.edited;
    this.text = saved.text;
    this.start = saved.start;
    this.end = saved.end;
    this.anchor = saved;
    if (saved.raw !== this.raw) {
      if (saved.edited) this.stream(this.raw);
      else {
        this.anchor = undefined;
        this.stream(this.raw);
      }
    }
  }

  undo() {
    this.restore(this.past, this.future);
  }

  redo() {
    this.restore(this.future, this.past);
  }
}
