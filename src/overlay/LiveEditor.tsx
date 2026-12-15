import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { platform } from "@tauri-apps/plugin-os";
import {
  useEffect,
  useLayoutEffect,
  useReducer,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import type { StreamTextEvent } from "@/bindings";
import { LiveDraft } from "./liveDraft";

type Finish = { id: number; raw: string };

function newSegment() {
  return {
    draft: new LiveDraft(),
    ticket: null as Promise<number> | null,
    composing: false,
    latest: "",
    finished: false,
  };
}

// The editor belongs to the segment, even when switching modes unmounts
// its textarea before the previous segment's final recognition arrives.
export function useLiveEditor() {
  const segment = useRef(newSegment());
  const field = useRef<HTMLTextAreaElement>(null);
  const [, refresh] = useReducer((n) => n + 1, 0);
  const enabled = platform() === "macos";

  useEffect(() => {
    if (!enabled) return;
    const subscription = listen<Finish>(
      "live-edit-finish",
      async ({ payload }) => {
        const current = segment.current;
        const { id, raw } = payload;
        if (!current.ticket || (await current.ticket) !== id) return;
        if (current !== segment.current || current.finished) return;
        const el = field.current;
        el?.blur();
        if (current.composing) {
          if (!el) return;
          current.draft.edit(el.value, el.selectionStart, el.selectionEnd);
          current.composing = false;
        }
        current.finished = true;
        current.draft.stream(raw, true);
        const text = current.draft.edited ? current.draft.text : null;
        refresh();
        // A failed reply times out on the native side. Never retry as unedited.
        await invoke("finish_live_edit", { id, text }).catch(() => {});
      },
    );
    return () => {
      void subscription.then((unsubscribe) => unsubscribe());
    };
  }, [enabled]);

  function reset() {
    segment.current = newSegment();
    refresh();
  }

  function stream({ committed, tentative }: StreamTextEvent) {
    if (!enabled) return;
    const current = segment.current;
    if (current.finished) return;
    current.latest = [committed, tentative].filter(Boolean).join(" ");
    if (!current.composing) current.draft.stream(current.latest);
  }

  return { enabled, segment: segment.current, field, refresh, reset, stream };
}

export function LiveEditor({
  editor,
  readOnly,
}: {
  editor: ReturnType<typeof useLiveEditor>;
  readOnly: boolean;
}) {
  const { t } = useTranslation();
  const { segment, field, refresh } = editor;
  const { draft } = segment;
  const [focused, setFocused] = useState(false);
  const [ready, setReady] = useState(false);
  const caret = useRef<HTMLSpanElement>(null);

  // Let WebKit manage ordinary editing and composition. Write to the field
  // only for a speech revision or an explicit undo/redo.
  useLayoutEffect(() => {
    const el = field.current;
    if (!el || segment.composing) return;
    if (el.value !== draft.text) {
      el.value = draft.text;
      el.setSelectionRange(draft.start, draft.end);
    }
    if (focused) caret.current?.scrollIntoView({ block: "nearest" });
  }, [draft.text, draft.end, field, focused, segment]);

  function change(el: HTMLTextAreaElement) {
    draft.edit(el.value, el.selectionStart, el.selectionEnd);
    refresh();
  }

  return (
    <div className="live-editor">
      {/* Mirror supplies intrinsic height and the position of the native caret. */}
      <p className="committed" aria-hidden="true">
        {draft.text.slice(0, draft.end)}
        <span ref={caret} />
        {draft.text.slice(draft.end)}
        {!focused && !readOnly && <span className="scaret" />}
      </p>
      <textarea
        ref={field}
        aria-label={t("overlay.editTranscript", "Edit live transcript")}
        readOnly={readOnly || segment.finished || !ready}
        data-locked={readOnly || segment.finished}
        tabIndex={readOnly || segment.finished ? -1 : 0}
        spellCheck={false}
        autoCorrect="off"
        autoCapitalize="off"
        onFocus={() => {
          if (readOnly || segment.finished) return;
          setFocused(true);
          // Accept input only after the backend has reserved this segment.
          segment.ticket = invoke<number>("begin_live_edit")
            .then((id) => {
              setReady(true);
              return id;
            })
            .catch(() => {
              field.current?.blur();
              return -1;
            });
        }}
        onBlur={() => {
          setFocused(false);
          void invoke("end_live_focus").catch(() => {});
        }}
        onSelect={({ currentTarget: el }) => {
          if (!segment.composing && el.value === draft.text) {
            draft.select(el.selectionStart, el.selectionEnd);
            refresh();
          }
        }}
        onCompositionStart={() => {
          segment.composing = true;
        }}
        onCompositionEnd={({ currentTarget: el }) => {
          segment.composing = false;
          change(el);
          draft.stream(segment.latest);
        }}
        onChange={({ currentTarget: el }) => {
          if (!segment.composing) change(el);
        }}
        onKeyDown={(event) => {
          if (
            event.metaKey &&
            event.key.toLowerCase() === "z" &&
            !segment.composing &&
            !event.currentTarget.readOnly
          ) {
            event.preventDefault();
            if (event.shiftKey) draft.redo();
            else draft.undo();
            refresh();
          }
        }}
      />
    </div>
  );
}
