import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { events } from "@/bindings";
import { formatKeyCombination } from "@/lib/utils/keyboard";
import { useOsType } from "@/hooks/useOsType";

export function useDictationPhase() {
  const [phase, setPhase] = useState<
    "idle" | "listening" | "processing" | "cancelled" | "failed"
  >("idle");
  useEffect(() => {
    let active = true;
    let latest = -1;
    let finished = -1;
    const subscriptions = [
      events.recordingStateEvent.listen(({ payload }) => {
        if (!active || payload.session < latest || payload.session <= finished)
          return;
        latest = payload.session;
        if (payload.phase === "cancelled") finished = latest;
        if (payload.phase === "cancelled") setPhase("cancelled");
        else if (payload.phase === "stopped") setPhase("processing");
        else setPhase("listening");
      }),
      events.transcriptionCompleteEvent.listen(({ payload }) => {
        if (!active || payload.session < latest || payload.session <= finished)
          return;
        finished = payload.session;
        setPhase(
          ["failed", "blocked", "interrupted"].includes(payload.outcome)
            ? "failed"
            : "idle",
        );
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
  useEffect(() => {
    if (phase !== "cancelled" && phase !== "failed") return;
    const timer = window.setTimeout(
      () => setPhase("idle"),
      phase === "failed" ? 3500 : 1400,
    );
    return () => window.clearTimeout(timer);
  }, [phase]);
  return phase;
}

export function DictationStatus({
  phase,
  status,
  shortcuts,
}: {
  phase: ReturnType<typeof useDictationPhase>;
  status: string;
  shortcuts: { mode: "light" | "smart"; keys: string }[];
}) {
  const { t } = useTranslation();
  const os = useOsType();
  const statusText =
    phase === "failed"
      ? t("workspace:dictationFailed")
      : phase === "cancelled"
        ? t("workspace:recordingCancelled")
        : phase === "listening"
          ? t("workspace:overlayListening")
          : phase === "processing"
            ? t("overlay.transcribing")
            : t(`workspace:${status}`);
  return (
    <div className="dictate-status-strip">
      <div className="voice-band" data-phase={phase}>
        <div>
          <span
            role="status"
            className="dictate-readiness"
            data-ready={status === "ready"}
            data-phase={phase}
          >
            {statusText}
          </span>
          {status === "ready" && phase === "idle" && (
            <p className="dictate-hint">{t("workspace:destinationHint")}</p>
          )}
        </div>
        <VoiceWave listening={phase === "listening"} />
      </div>
      <div
        role="group"
        aria-label={t("workspace:dictationShortcuts")}
        className="dictate-keybar"
        data-preview={status === "missingModel"}
        hidden={!shortcuts.length}
      >
        {shortcuts.map(({ mode, keys }) => (
          <span key={mode} data-mode={mode}>
            <span className="voice-mode">
              {t(`workspace:${mode}`)}
              {status === "ready" && (
                <small>{t(`workspace:${mode}Help`)}</small>
              )}
            </span>
            {status === "ready" && (
              <kbd dir="ltr">
                {formatKeyCombination(keys, os)
                  .split(" + ")
                  .map((keyName, index) => (
                    <span key={index}>
                      {index > 0 && " + "}
                      <b>{keyName}</b>
                    </span>
                  ))}
              </kbd>
            )}
          </span>
        ))}
      </div>
    </div>
  );
}

// The still mark is fixed. Only microphone events drive the live bars.
const mark = Array.from(
  { length: 61 },
  (_, i) =>
    4 +
    145 *
      Math.exp(-(((i - 32) / 19) ** 2)) *
      (0.13 + 0.87 * Math.abs(Math.sin(i * 0.27) * Math.cos(i * 1.07))),
);

function VoiceWave({ listening }: { listening: boolean }) {
  const [levels, setLevels] = useState<number[]>([]);
  useEffect(() => {
    if (!listening) return;
    let active = true;
    const subscription = listen<number[]>("mic-level", ({ payload }) => {
      if (active && Array.isArray(payload)) setLevels(payload);
    });
    void subscription.catch(console.warn);
    return () => {
      active = false;
      void subscription.then((stop) => stop()).catch(console.warn);
      setLevels([]);
    };
  }, [listening]);
  return (
    <svg className="voice-wave" viewBox="0 0 430 190" aria-hidden="true">
      {mark.map((size, i) => {
        const level =
          levels[Math.floor((i * levels.length) / mark.length)] || 0;
        const height = listening
          ? 5 + 172 * Math.min(1, Math.max(0, level))
          : size;
        return (
          <rect
            key={i}
            x={i * 7}
            y={95 - height / 2}
            width="4"
            height={height}
            rx="2"
          />
        );
      })}
    </svg>
  );
}
