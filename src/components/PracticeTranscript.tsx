import {
  AudioLines,
  CircleCheck,
  CircleAlert,
  ScanText,
  Trash2,
} from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { events } from "@/bindings";
import { formatKeyCombination } from "@/lib/utils/keyboard";
import { useOsType } from "@/hooks/useOsType";

export function PracticeTranscript({ ready }: { ready: boolean }) {
  const { t } = useTranslation();
  const field = useRef<HTMLTextAreaElement>(null);
  const id = useId();
  return (
    <div className="dictate-editor">
      <div className="practice-tools">
        <label htmlFor={id}>
          <ScanText size={18} aria-hidden="true" />
          {t("workspace:practiceTranscript")}
        </label>
        <button
          type="button"
          onClick={() => {
            if (!field.current) return;
            field.current.value = "";
            field.current.focus();
          }}
        >
          <Trash2 size={15} aria-hidden="true" />
          {t("common.clear")}
        </button>
      </div>
      <textarea
        id={id}
        ref={field}
        aria-describedby={id + "-hint"}
        spellCheck={false}
      />
      <div className="dictate-editor-footer">
        <p id={id + "-hint"}>{t("workspace:practiceHint")}</p>
        <button
          type="button"
          className={ready ? "workspace-action" : "practice-focus"}
          onClick={() => field.current?.focus()}
        >
          {t("workspace:focusTranscript")}
        </button>
      </div>
    </div>
  );
}

export function DictationStatus({
  status,
  raw,
  smart,
}: {
  status: string;
  raw?: string;
  smart?: string;
}) {
  const { t } = useTranslation();
  const os = useOsType();
  const [phase, setPhase] = useState<"idle" | "listening" | "processing">(
    "idle",
  );
  useEffect(() => {
    let active = true;
    const subscriptions = [
      events.recordingStateEvent.listen(({ payload }) => {
        if (!active) return;
        if (payload.phase === "cancelled") setPhase("idle");
        else if (payload.phase === "stopped") setPhase("processing");
        else setPhase("listening");
      }),
      events.transcriptionCompleteEvent.listen(() => {
        if (active) setPhase("idle");
      }),
    ];
    subscriptions.forEach(
      (subscription) => void subscription.catch(console.warn),
    );
    return () => {
      active = false;
      subscriptions.forEach(
        (subscription) =>
          void subscription.then((unlisten) => unlisten()).catch(console.warn),
      );
    };
  }, []);
  const statusText =
    phase === "listening"
      ? t("workspace:overlayListening")
      : phase === "processing"
        ? t("overlay.transcribing")
        : t(`workspace:${status}`);
  return (
    <div className="dictate-status-strip">
      <span
        role="status"
        className="dictate-readiness"
        data-ready={status === "ready"}
        data-phase={phase}
      >
        {phase !== "idle" || status === "checking" ? (
          <AudioLines aria-hidden="true" size={18} />
        ) : status === "ready" ? (
          <CircleCheck aria-hidden="true" size={18} />
        ) : (
          <CircleAlert aria-hidden="true" size={18} />
        )}
        {statusText}
      </span>
      <div
        role="group"
        aria-label={t("workspace:dictationShortcuts")}
        className="dictate-keybar"
      >
        {raw && (
          <span>
            {t("workspace:raw")} <kbd>{formatKeyCombination(raw, os)}</kbd>
          </span>
        )}
        {smart && (
          <span>
            {t("workspace:smart")} <kbd>{formatKeyCombination(smart, os)}</kbd>
          </span>
        )}
      </div>
    </div>
  );
}
