import { AudioLines, CircleAlert } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { events } from "@/bindings";
import { formatKeyCombination } from "@/lib/utils/keyboard";
import { useOsType } from "@/hooks/useOsType";

export function DictationStatus({
  status,
  shortcuts,
}: {
  status: string;
  shortcuts: { mode: "raw" | "smart"; keys: string }[];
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
        {phase !== "idle" || status === "checking" || status === "ready" ? (
          <AudioLines aria-hidden="true" size={44} strokeWidth={1.6} />
        ) : (
          <CircleAlert aria-hidden="true" size={40} />
        )}
        {statusText}
      </span>
      {status === "ready" && phase === "idle" && (
        <p className="dictate-hint">{t("workspace:destinationHint")}</p>
      )}
      <div
        role="group"
        aria-label={t("workspace:dictationShortcuts")}
        className="dictate-keybar"
        data-preview={status === "missingModel"}
        hidden={!shortcuts.length}
      >
        {shortcuts.map(({ mode, keys }) => (
          <span key={mode + keys}>
            {mode === "raw" ? t("workspace:raw") : t("workspace:smart")}{" "}
            {status === "ready" && <kbd>{formatKeyCombination(keys, os)}</kbd>}
          </span>
        ))}
      </div>
    </div>
  );
}
