import { listen } from "@tauri-apps/api/event";
import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import "./RecordingOverlay.css";
import { LiveEditor, useLiveEditor } from "./LiveEditor";
import { commands, events } from "@/bindings";
import type {
  Notice,
  StreamPhase,
  StreamPhaseEvent,
  StreamTextEvent,
  StreamWorkKind,
} from "@/bindings";
import { NoticeBadgeIcon } from "@/components/icons/NoticeBadgeIcon";
import i18n, { syncLanguageFromSettings } from "@/i18n";
import { noticeDisplay } from "@/lib/notices";
import type { ModelStateEvent } from "@/lib/types/events";
import { getLanguageDirection } from "@/lib/utils/rtl";

type OverlayState =
  | "recording"
  | "streaming"
  | "transcribing"
  | "processing"
  | "notice"
  | "live_notice";

type OverlayPresentation = {
  session?: number;
  state: OverlayState;
  withAi: boolean;
  position: "top" | "bottom";
};

const isNoticeState = (state: OverlayState) =>
  state === "notice" || state === "live_notice";

// Number of reactive bars in the waveform (the simple, smoothed style shared by
// every overlay form). Mic levels arrive as 16 FFT buckets; we take the first N.
const WAVE_BARS = 9;

// Only call out a model load in the Live preview once it has run this long.
// Warm loads finish in well under this (~0.2s on Apple Silicon, ~1.5s on a
// Windows CPU backend), so the common case never flashes a loading notice while
// the user is speaking; cold loads can take 40s+.
const SLOW_MODEL_LOAD_MS = 2000;

// Matches the delay in `hide_recording_overlay`, so a notice can fade out.
const OVERLAY_FADE_MS = 300;

// 13px padding on each side, the 16px badge and its 7px gap.
const NOTICE_PILL_CHROME = 49;

function ListeningTimer({ startedAt }: { startedAt: number }) {
  const [tenths, setTenths] = useState(0);
  useEffect(() => {
    // Realign after a delayed frame instead of accumulating clock drift.
    let id: number;
    const refresh = () => {
      const elapsed = performance.now() - startedAt;
      setTenths(Math.floor(elapsed / 100));
      id = window.setTimeout(refresh, Math.ceil(100 - (elapsed % 100)));
    };
    refresh();
    return () => window.clearTimeout(id);
  }, [startedAt]);

  const minutes = String(Math.floor(tenths / 600)).padStart(2, "0");
  const seconds = String(Math.floor(tenths / 10) % 60).padStart(2, "0");
  return (
    <span className="stimer" role="timer" aria-live="off" dir="ltr">
      <span>{minutes}:</span>
      <strong>{seconds}</strong>
      <span className="stimer-fraction">.{tenths % 10}</span>
    </span>
  );
}

const RecordingOverlay: React.FC = () => {
  const { t } = useTranslation();
  const [cancellation, setCancellation] = useState<Promise<void> | null>(null);
  const [isVisible, setIsVisible] = useState(false);
  const [state, setState] = useState<OverlayState>("recording");
  // `Stream::play()` returning does not mean hardware callbacks are flowing.
  // Stay visually in an arming state until the backend processes the first
  // actual microphone sample chunk.
  const [startedAt, setStartedAt] = useState<number | null>(null);
  const captureReady = startedAt !== null;
  // Recording starts while the model loads in the background. Say so, otherwise
  // a cold start looks like an empty Live preview that ignores speech, then a
  // hung "Transcribing..." spinner. Once recording stops, any in-flight load is
  // the wait, so the working label reflects it immediately; the Live notice
  // waits for the load to be slow so fast loads don't flash it mid-speech.
  const [modelLoading, setModelLoading] = useState(false);
  const [modelLoadSlow, setModelLoadSlow] = useState(false);
  const modelLoadTimerRef = useRef<ReturnType<typeof setTimeout>>();
  // Latched per Live session: once the loading notice has opened the panel, keep
  // it open after the load so it doesn't collapse and reopen when text arrives.
  const [loadNoticeShown, setLoadNoticeShown] = useState(false);
  const [levels, setLevels] = useState<number[]>(Array(WAVE_BARS).fill(0));
  const [streamText, setStreamText] = useState<
    Omit<StreamTextEvent, "session">
  >({
    committed: "",
    tentative: "",
  });
  const editor = useLiveEditor();
  const [smart, setSmart] = useState(false);
  const [phase, setPhase] = useState<StreamPhase>("listening");
  const [gesture, setGesture] = useState<"holding" | "handsFree" | null>(null);
  const [workKind, setWorkKind] = useState<StreamWorkKind>("transcribing");
  // Bumped on each new streaming session so the Live card remounts fresh (replays
  // the pop-in, and never animates in from the previous panel's open size).
  const [session, setSession] = useState(0);
  // Overlay placement (top vs bottom of the screen). The Live panel grows downward
  // from a top overlay (oldest line under the pill) and upward from a bottom one.
  const [position, setPosition] = useState<"top" | "bottom">("bottom");
  // True once live text overflows the cap. A top overlay fades its top edge only
  // while overflowing, so the resting first line stays crisp flush under the pill.
  const [overflowing, setOverflowing] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [noticeWidth, setNoticeWidth] = useState<number>();
  const noticeProbeRef = useRef<HTMLSpanElement>(null);
  const liveSession = useRef<number>();
  const ended = useRef(false);
  const [showEnding, setShowEnding] = useState(false);
  const exitTimer = useRef<ReturnType<typeof setTimeout>>();
  const fadeTimerRef = useRef<ReturnType<typeof setTimeout>>();

  const smoothedLevelsRef = useRef<number[]>(Array(16).fill(0));
  // Live-text scroll-back: the text region "sticks" to the newest line while the
  // user is at the bottom; if they scroll up to read history, auto-follow pauses
  // until they scroll back down.
  const capRef = useRef<HTMLDivElement>(null);
  const pinnedRef = useRef(true);
  const direction = getLanguageDirection(i18n.language);

  useEffect(() => {
    const setupEventListeners = async () => {
      const unlistenNotice = await listen<Notice>("overlay-notice", (event) => {
        clearTimeout(fadeTimerRef.current);
        setNotice(event.payload);
      });

      // Native presentation can arrive after the shortcut events. Only the
      // coordinator knows whether a release locked this take or finished it.
      const unlistenGesture = await events.recordingStateEvent.listen(
        ({ payload: { phase } }) => {
          setGesture(
            phase === "started"
              ? "holding"
              : phase === "locked"
                ? "handsFree"
                : null,
          );
        },
      );

      const unlistenShow = await listen<OverlayPresentation>(
        "show-overlay",
        ({ payload }) => {
          clearTimeout(exitTimer.current);
          liveSession.current =
            payload.state === "streaming" ? payload.session : undefined;
          ended.current = false;
          setShowEnding(false);
          setCancellation(null);
          const { state: overlayState, withAi, position } = payload;
          clearTimeout(fadeTimerRef.current);
          if (!isNoticeState(overlayState)) setNotice(null);

          if (overlayState === "recording" || overlayState === "streaming") {
            setSmart(withAi);
            setStartedAt(null);
            smoothedLevelsRef.current = Array(16).fill(0);
            setLevels(Array(WAVE_BARS).fill(0));
            setStreamText({ committed: "", tentative: "" });
          }

          setPosition(position);
          setState(overlayState);
          if (overlayState === "streaming") {
            editor.reset();
            setPhase("listening");
            setWorkKind("transcribing");
            setLoadNoticeShown(false);
            setSession((s) => s + 1); // remount the card fresh for this session
          }
          setIsVisible(true);
          void syncLanguageFromSettings();
        },
      );

      // Processing presentations don't carry a mode. Keep this recording's
      // selection until the next start, without resetting its clock or text.
      const unlistenUpgrade = await listen<boolean>(
        "upgrade-cleanup",
        ({ payload }) => setSmart(payload),
      );

      const unlistenHide = await listen("hide-overlay", () => {
        editor.reset();
        liveSession.current = undefined;
        // Use the native 300 ms dismissal window. Paste never waits on this timer.
        if (ended.current)
          exitTimer.current = setTimeout(() => setIsVisible(false), 160);
        else setIsVisible(false);
        setStartedAt(null);
        // A notice keeps rendering while it fades. Dropping the transcript here
        // stops a later notice from showing an old session's text.
        clearTimeout(fadeTimerRef.current);
        fadeTimerRef.current = setTimeout(() => {
          setNotice(null);
          setShowEnding(false);
          setStreamText({ committed: "", tentative: "" });
        }, OVERLAY_FADE_MS);
      });

      const unlistenReady = await listen("recording-ready", () => {
        const now = performance.now();
        setStartedAt((previous) => previous ?? now);
      });

      const unlistenLevel = await listen<number[]>("mic-level", (event) => {
        const newLevels = event.payload as number[];
        // Exponential smoothing across the 16 buckets, then take the first N
        // bars for the shared waveform.
        const smoothed = smoothedLevelsRef.current.map((prev, i) => {
          const target = newLevels[i] || 0;
          return prev * 0.7 + target * 0.3;
        });
        smoothedLevelsRef.current = smoothed;
        setLevels(smoothed.slice(0, WAVE_BARS));
      });

      const unlistenStream = await events.streamTextEvent.listen((event) => {
        if (!ended.current && event.payload.session === liveSession.current) {
          editor.stream(event.payload);
          setStreamText(event.payload);
        }
      });
      const unlistenEnding = await listen<{ session: number; text: string }>(
        "live-ending",
        ({ payload }) => {
          if (payload.session !== liveSession.current || !payload.text.trim())
            return;
          ended.current = true;
          setShowEnding(true);
          pinnedRef.current = true;
          setStreamText({ committed: payload.text, tentative: "" });
        },
      );

      const unlistenPhase = await events.streamPhaseEvent.listen((event) => {
        const payload: StreamPhaseEvent = event.payload;
        setPhase(payload.phase);
        if (payload.kind) setWorkKind(payload.kind);
      });

      // The backend ends every `loading_started` with exactly one of completed
      // or failed, so only those end a load. Other events (e.g. `unloaded` from
      // the idle watcher) aren't ordered against an in-flight load and must not
      // clear it.
      const unlistenModel = await listen<ModelStateEvent>(
        "model-state-changed",
        (event) => {
          const type = event.payload.event_type;
          if (type === "loading_started") {
            clearTimeout(modelLoadTimerRef.current);
            setModelLoading(true);
            setModelLoadSlow(false);
            modelLoadTimerRef.current = setTimeout(
              () => setModelLoadSlow(true),
              SLOW_MODEL_LOAD_MS,
            );
          } else if (
            type === "loading_completed" ||
            type === "loading_failed"
          ) {
            clearTimeout(modelLoadTimerRef.current);
            setModelLoading(false);
            setModelLoadSlow(false);
          }
        },
      );

      return () => {
        unlistenNotice();
        unlistenGesture();
        unlistenShow();
        unlistenUpgrade();
        unlistenHide();
        unlistenReady();
        unlistenLevel();
        unlistenStream();
        unlistenEnding();
        clearTimeout(exitTimer.current);
        unlistenPhase();
        unlistenModel();
        clearTimeout(modelLoadTimerRef.current);
        clearTimeout(fadeTimerRef.current);
      };
    };

    const listeners = setupEventListeners();
    return () => {
      void listeners.then((unlisten) => unlisten());
    };
  }, []);

  // Stick to the bottom as text streams in — but only while pinned, so a user who
  // has scrolled up to read history isn't yanked back down by the next chunk.
  useLayoutEffect(() => {
    const el = capRef.current;
    if (!el) return;
    // Fade the top edge only once text actually overflows the cap.
    setOverflowing(el.scrollHeight > el.clientHeight + 1);
    if (pinnedRef.current && !el.matches(":focus-within"))
      el.scrollTop = el.scrollHeight;
  }, [streamText]);

  // `session` re-runs this when a new Live session starts mid-load (e.g. a
  // retry during a cold load), since the reset doesn't change the other deps.
  useEffect(() => {
    if (modelLoadSlow && state === "streaming") setLoadNoticeShown(true);
  }, [modelLoadSlow, state, session]);

  // Each fresh streaming session starts pinned to the bottom, fade cleared.
  useEffect(() => {
    pinnedRef.current = true;
    setOverflowing(false);
  }, [session]);

  const shownNotice = notice && isNoticeState(state) ? notice : null;
  const noticeTitle = shownNotice
    ? t(noticeDisplay(shownNotice.code).title)
    : "";

  // CSS can't animate to an intrinsic width, so a notice pill gets a measured one.
  useLayoutEffect(() => {
    const probe = noticeProbeRef.current;
    if (!probe) return;
    setNoticeWidth(
      Math.ceil(probe.getBoundingClientRect().width) + NOTICE_PILL_CHROME,
    );
  }, [noticeTitle, isVisible]);

  if (!isVisible && !shownNotice && !showEnding) return null;

  // Re-pin when the user is within ~a line of the bottom; unpin otherwise.
  const handleStreamScroll = () => {
    const el = capRef.current;
    if (!el) return;
    pinnedRef.current = el.scrollHeight - el.scrollTop - el.clientHeight <= 16;
  };

  const cleanupLabel = t(smart ? "workspace:refining" : "workspace:cleaning");
  const modeClass = shownNotice ? "" : smart ? "mode-smart" : "mode-light";
  const transcribingLabel = modelLoading
    ? t("overlay.loadingModel")
    : t("overlay.transcribing");

  // ---- Shared building blocks (one visual language for every overlay form) ----
  const waveform = (
    <div
      className={`swave ${captureReady ? "ready" : "arming"}`}
      aria-hidden="true"
    >
      {levels.map((v, i) => (
        <i
          key={i}
          style={{
            height: `${Math.max(3, Math.min(18, 3 + Math.pow(v, 0.7) * 15))}px`,
          }}
        />
      ))}
    </div>
  );

  const cancelButton = (disabled = false) => (
    <button
      className="sx"
      disabled={disabled}
      aria-label={t("tray.cancel")}
      onClick={() => {
        const request = commands.cancelOperation();
        setCancellation(request);
        // Native hide confirms cancellation. Allow retry if the command fails.
        void request.catch(() => {
          setCancellation((active) => (active === request ? null : active));
        });
      }}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true">
        <path
          d="M4 4 L12 12 M12 4 L4 12"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinecap="round"
        />
      </svg>
    </button>
  );

  const cancellingRow = (
    <div className="sbase cancelling">
      <span className="swork-label" role="status">
        {t("workspace:overlayCancelling")}
      </span>
      {cancelButton(true)}
    </div>
  );

  const listeningRow = (
    <div className="sbase slistening">
      <span className="swork-label" role="status">
        <span className="smode">
          {state === "streaming" && editor.segment.draft.edited
            ? t("overlay.edited", "Edited")
            : t(smart ? "workspace:overlaySmart" : "workspace:overlayLight")}
        </span>{" "}
        {captureReady && (
          <span className="sready">
            {t("workspace:overlayListening")}
            {gesture && (
              <span className="sgesture">
                {gesture === "holding"
                  ? t("workspace:overlayHolding")
                  : t("workspace:overlayHandsFree")}
              </span>
            )}
          </span>
        )}
      </span>
      {waveform}
      <div className="sbase-r">
        {captureReady && (
          <ListeningTimer key={startedAt} startedAt={startedAt} />
        )}
        {cancelButton(!captureReady)}
      </div>
    </div>
  );

  const workingRow = (label: string) => (
    <div className="sbase">
      <span className="swork-label" role="status">
        {label}
      </span>
      <span className="sspinner" aria-hidden="true" />
      <div className="sbase-r">{cancelButton()}</div>
    </div>
  );

  const noticeRow = (
    <div className="sbase snotice">
      <NoticeBadgeIcon className="nglyph" />
      <span className="nlabel" role="status">
        {noticeTitle}
      </span>
    </div>
  );
  const noticeProbe = shownNotice && (
    <span ref={noticeProbeRef} className="nlabel nprobe" aria-hidden="true">
      {noticeTitle}
    </span>
  );
  const noticeClass = shownNotice ? `cnotice level-${shownNotice.level}` : "";
  const dismissNotice = shownNotice
    ? () => commands.dismissOverlayNotice()
    : undefined;

  // ---- Live overlay: a pill that sculpts open into a panel ----
  const liveNotice = state === "live_notice" ? shownNotice : null;
  if (state === "streaming" || liveNotice) {
    const hasText =
      editor.segment.draft.edited ||
      streamText.committed.length > 0 ||
      streamText.tentative.length > 0;
    const working = !liveNotice && phase === "working";
    // A notice keeps the transcript; with none, the panel explains the notice.
    const noticeText =
      liveNotice && !hasText
        ? (noticeDisplay(liveNotice.code).explanation?.(t) ?? liveNotice.detail)
        : null;
    // While listening, a slow model load opens the panel with a notice where the
    // text would be, so speech that isn't transcribing yet doesn't look ignored.
    const loadingNotice = !liveNotice && modelLoadSlow && !working && !hasText;
    // Keep the panel open whenever there's text — even while finalizing — so the
    // transcript stays put under a working spinner instead of collapsing and
    // squishing the text mid-stream. Only fall back to the small working pill
    // when there was no text to preserve.
    const open = liveNotice
      ? hasText || !!noticeText
      : hasText || loadingNotice || (loadNoticeShown && !working);

    return (
      <div dir={direction} className={`ov-stage ${position}`}>
        {noticeProbe}
        <div
          key={session}
          className={`scard ${open ? "open" : ""} ${
            isVisible ? "" : "leaving"
          } ${noticeClass} ${modeClass} ${showEnding ? "live-text live-final" : hasText ? "live-text" : ""} ${working && !cancellation ? "live-working" : captureReady && !cancellation && !liveNotice ? "live-listening" : ""}`}
          style={liveNotice && !open ? { width: noticeWidth } : undefined}
          onClick={dismissNotice}
        >
          <div className="stext">
            <div className="stext-clip">
              <div
                className={`stext-cap ${overflowing ? "overflowing" : ""}`}
                ref={capRef}
                onScroll={handleStreamScroll}
              >
                {editor.enabled && !liveNotice && !showEnding && hasText ? (
                  <LiveEditor
                    editor={editor}
                    readOnly={working || !!cancellation}
                  />
                ) : (
                  <p>
                    {loadingNotice && (
                      <span className="sloading">
                        {t("overlay.loadingModel")}
                      </span>
                    )}
                    {noticeText && (
                      <span className="ndetail">{noticeText}</span>
                    )}
                    {editor.segment.draft.edited ? (
                      editor.segment.draft.text
                    ) : (
                      <>
                        <span className="committed">
                          {streamText.committed
                            ? streamText.committed + " "
                            : ""}
                        </span>
                        <span className="tentative">
                          {streamText.tentative}
                        </span>
                      </>
                    )}
                    {/* Drop the blinking caret once finalizing — it's no longer
                      capturing, and a static spinner conveys the work. */}
                    {!working &&
                      !loadingNotice &&
                      !liveNotice &&
                      !cancellation && <span className="scaret" />}
                  </p>
                )}
              </div>
            </div>
          </div>
          {liveNotice
            ? noticeRow
            : cancellation
              ? cancellingRow
              : working
                ? workingRow(
                    workKind === "polishing" ? cleanupLabel : transcribingLabel,
                  )
                : listeningRow}
        </div>
      </div>
    );
  }

  // A single compact row shares its controls with the live overlay.
  const working = state === "transcribing" || state === "processing";
  const workLabel = state === "processing" ? cleanupLabel : transcribingLabel;

  return (
    <div
      dir={direction}
      className={`ov-stage ${position} ov-fade ${isVisible ? "show" : ""}`}
    >
      {noticeProbe}
      <div
        className={`scard compact ${working && isVisible ? "cworking" : ""} ${noticeClass} ${modeClass}`}
        style={shownNotice ? { width: noticeWidth } : undefined}
        onClick={dismissNotice}
      >
        {shownNotice
          ? noticeRow
          : cancellation
            ? cancellingRow
            : working
              ? workingRow(workLabel)
              : listeningRow}
      </div>
    </div>
  );
};

export default RecordingOverlay;
