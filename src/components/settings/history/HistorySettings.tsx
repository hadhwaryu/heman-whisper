import React, {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { readFile } from "@tauri-apps/plugin-fs";
import {
  Check,
  Copy,
  FileAudio,
  FilePlus,
  History,
  FolderOpen,
  RotateCcw,
  Star,
  Trash2,
  X,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { notify } from "@/stores/noticeStore";
import {
  commands,
  events,
  type HistoryEntry,
  type HistoryUpdatePayload,
} from "@/bindings";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import {
  useTranscriptionJobsStore,
  type ActiveJobStatus,
} from "@/stores/transcriptionJobsStore";
import { formatDateTime } from "@/utils/dateFormat";
import { AudioPlayer, AudioPlayerGroup } from "../../ui/AudioPlayer";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import "./HistorySettings.css";
import { HistoryControls, isHistoryOff } from "./HistoryControls";
import { copyToClipboard } from "./clipboard";
import {
  pickAndTranscribeFiles,
  useFileReadsStore,
  type FileRead,
} from "./transcribeFiles";

const IconButton: React.FC<{
  onClick: () => void;
  title: string;
  disabled?: boolean;
  active?: boolean;
  children: React.ReactNode;
}> = ({ onClick, title, disabled, active, children }) => (
  <button
    onClick={onClick}
    disabled={disabled}
    type="button"
    className="history-icon-button"
    aria-pressed={active}
    aria-label={title}
    title={title}
  >
    {children}
  </button>
);

const PAGE_SIZE = 30;

// Long text folds to this many lines until "Show more".
const FOLDED_LINES = 4;

// The pulse of an entry's text while it's being transcribed.
const TRANSCRIBE_PULSE = {
  animation: "transcribe-pulse 3s ease-in-out infinite",
};

const TranscribePulseKeyframes: React.FC = () => (
  <style>{`
    @keyframes transcribe-pulse {
      0%, 100% { color: var(--color-ink-3); }
      50% { color: var(--color-text); }
    }
  `}</style>
);

// A dropped or picked file while its audio is read, before it's an entry.
const FileReadRow: React.FC<{ read: FileRead }> = ({ read }) => {
  const { t } = useTranslation();
  return (
    <div className="history-record" role="status">
      <span
        className="flex items-center gap-1 min-w-0 h-7 text-sm text-ink-3"
        title={read.name}
      >
        <FileAudio width={14} height={14} className="shrink-0" />
        <span className="truncate">{read.name}</span>
      </span>
      <p className="italic text-sm w-full" style={TRANSCRIBE_PULSE}>
        <TranscribePulseKeyframes />
        {t("settings.history.readingFile")}
      </p>
    </div>
  );
};

interface HeaderButtonProps {
  onClick: () => void;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
}

const HeaderButton: React.FC<HeaderButtonProps> = ({
  onClick,
  label,
  icon: Icon,
}) => (
  <Button
    onClick={onClick}
    variant="secondary"
    size="sm"
    className="history-toolbar-button"
    title={label}
  >
    <Icon className="w-4 h-4" />
    <span>{label}</span>
  </Button>
);

export const HistorySettings: React.FC = () => {
  const { t } = useTranslation();
  const osType = useOsType();
  const { settings } = useSettings();
  const historyOff = settings ? isHistoryOff(settings) : false;
  const headingRef = useRef<HTMLHeadingElement>(null);
  const jobs = useTranscriptionJobsStore((state) => state.jobs);
  const reads = useFileReadsStore((state) => state.reads);
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [cleanupPending, setCleanupPending] = useState(false);
  const [loadError, setLoadError] = useState(false);
  const [hasMore, setHasMore] = useState(true);
  const sentinelRef = useRef<HTMLDivElement>(null);
  const entriesRef = useRef<HistoryEntry[]>([]);
  const loadingRef = useRef(false);
  const loadSequence = useRef(0);
  // Keep the latest event per ID until the in-flight snapshot is reconciled.
  const pageChanges = useRef(
    new Map<number, { entry: HistoryEntry; added: boolean }>(),
  );

  // Keep ref in sync for use in IntersectionObserver callback
  useEffect(() => {
    entriesRef.current = entries;
  }, [entries]);

  const loadPage = useCallback(async (cursor?: number) => {
    const isFirstPage = cursor === undefined;
    if (!isFirstPage && loadingRef.current) return;
    loadingRef.current = true;
    const sequence = ++loadSequence.current;
    const changes = new Map<number, { entry: HistoryEntry; added: boolean }>();
    pageChanges.current = changes;

    if (isFirstPage) setLoading(true);
    setLoadError(false);

    try {
      const result = await commands.getHistoryEntries(
        cursor ?? null,
        PAGE_SIZE,
      );
      if (sequence !== loadSequence.current) return;
      if (result.status === "ok") {
        if (result.data.cleanup_pending) setCleanupPending(true);
        const { entries: newEntries, has_more } = result.data;
        setEntries((prev) => {
          const page = newEntries.map(
            (entry) => changes.get(entry.id)?.entry ?? entry,
          );
          if (isFirstPage) {
            const added = [...changes.values()]
              .filter((change) => change.added)
              .reverse();
            return [
              ...added.map((change) => change.entry),
              ...page.filter((entry) => !changes.get(entry.id)?.added),
            ];
          }
          const existingIds = new Set(prev.map((entry) => entry.id));
          return [
            ...prev,
            ...page.filter((entry) => !existingIds.has(entry.id)),
          ];
        });
        setHasMore(has_more);
      } else {
        setLoadError(true);
      }
    } catch (error) {
      if (sequence === loadSequence.current) {
        setLoadError(true);
        console.error("Failed to load history entries:", error);
      }
    } finally {
      if (sequence === loadSequence.current) {
        setLoading(false);
        loadingRef.current = false;
        pageChanges.current = new Map();
      }
    }
  }, []);

  // Initial load
  useEffect(() => {
    loadPage();
  }, [loadPage]);

  // Infinite scroll via IntersectionObserver
  useEffect(() => {
    if (loading || loadError) return;

    const sentinel = sentinelRef.current;
    if (!sentinel || !hasMore) return;

    const observer = new IntersectionObserver(
      (observerEntries) => {
        const first = observerEntries[0];
        if (first.isIntersecting) {
          const lastEntry = entriesRef.current[entriesRef.current.length - 1];
          if (lastEntry) {
            loadPage(lastEntry.id);
          }
        }
      },
      { threshold: 0 },
    );

    observer.observe(sentinel);
    return () => observer.disconnect();
  }, [loading, hasMore, loadError, loadPage]);

  // Listen for new entries added from the transcription pipeline
  useEffect(() => {
    const unlisten = events.historyUpdatePayload.listen((event) => {
      const payload: HistoryUpdatePayload = event.payload;
      if (
        loadingRef.current &&
        (payload.action === "added" || payload.action === "updated")
      ) {
        const { entry } = payload;
        const changes = pageChanges.current;
        changes.set(entry.id, {
          entry,
          added: payload.action === "added" || !!changes.get(entry.id)?.added,
        });
      }
      if (payload.action === "added") {
        setEntries((prev) => [
          payload.entry,
          ...prev.filter((entry) => entry.id !== payload.entry.id),
        ]);
      } else if (payload.action === "cleanup_pending") {
        setCleanupPending(true);
      } else if (payload.action === "deleted") {
        if (payload.cleanup_pending) setCleanupPending(true);
        setEntries((prev) => prev.filter((entry) => entry.id !== payload.id));
        if (loadingRef.current) void loadPage();
      } else if (payload.action === "updated") {
        setEntries((prev) =>
          prev.map((e) => (e.id === payload.entry.id ? payload.entry : e)),
        );
      }
      // Toggle requests already update the UI optimistically.
    });

    return () => {
      unlisten.then((fn) => fn());
    };
  }, [loadPage]);

  const toggleSaved = async (id: number) => {
    // Optimistic update
    setEntries((prev) =>
      prev.map((e) => (e.id === id ? { ...e, saved: !e.saved } : e)),
    );
    try {
      const result = await commands.toggleHistoryEntrySaved(id);
      if (result.status !== "ok") {
        // Revert on failure
        setEntries((prev) =>
          prev.map((e) => (e.id === id ? { ...e, saved: !e.saved } : e)),
        );
      }
    } catch (error) {
      console.error("Failed to toggle saved status:", error);
      // Revert on failure
      setEntries((prev) =>
        prev.map((e) => (e.id === id ? { ...e, saved: !e.saved } : e)),
      );
    }
  };

  const getAudioUrl = useCallback(
    async (entryId: number) => {
      try {
        if (osType !== "linux") {
          return convertFileSrc(String(entryId), "recording");
        }
        const result = await commands.getAudioFilePath(entryId);
        if (result.status === "ok") {
          const fileData = await readFile(result.data);
          const blob = new Blob([fileData], { type: "audio/wav" });
          return URL.createObjectURL(blob);
        }
        return null;
      } catch (error) {
        console.error("Failed to get audio file path:", error);
        return null;
      }
    },
    [osType],
  );

  const deleteAudioEntry = async (id: number) => {
    const result = await commands.deleteHistoryEntry(id);
    if (result.status !== "ok") {
      throw new Error(String(result.error));
    }
    setEntries((prev) => prev.filter((entry) => entry.id !== id));
    headingRef.current?.focus();
  };

  const transcribeFile = async () => {
    try {
      await pickAndTranscribeFiles();
    } catch (error) {
      console.error("Failed to pick a file to transcribe:", error);
      notify({ title: t("settings.history.transcribeFailed") });
    }
  };

  const openRecordingsFolder = async () => {
    try {
      const result = await commands.openRecordingsFolder();
      if (result.status !== "ok") {
        throw new Error(String(result.error));
      }
    } catch (error) {
      console.error("Failed to open recordings folder:", error);
    }
  };

  let content: React.ReactNode;

  if (loading) {
    content = (
      <div className="history-state" role="status">
        {t("settings.history.loading")}
      </div>
    );
  } else if (entries.length === 0 && reads.length === 0) {
    content = !loadError && (
      <div className="history-state">
        <History size={26} aria-hidden="true" />
        {historyOff ? t("workspace:historyOff") : t("workspace:historyEmpty")}
      </div>
    );
  } else {
    content = (
      <>
        <AudioPlayerGroup>
          <div className="divide-y divide-line">
            {reads.map((read) => (
              <FileReadRow key={`read-${read.id}`} read={read} />
            ))}
            {entries.map((entry) => (
              <HistoryEntryComponent
                key={entry.id}
                entry={entry}
                job={jobs[entry.id]}
                onToggleSaved={() => toggleSaved(entry.id)}
                onCopyText={() => copyToClipboard(entry.transcription_text)}
                getAudioUrl={getAudioUrl}
                deleteAudio={deleteAudioEntry}
                retryTranscription={commands.retryHistoryEntryTranscription}
                cancelTranscription={commands.cancelHistoryEntryTranscription}
              />
            ))}
          </div>
        </AudioPlayerGroup>
        {/* Sentinel for infinite scroll */}
        <div ref={sentinelRef} className="h-1" />
      </>
    );
  }

  return (
    <div className="workspace-page preference-page history-page">
      <header className="history-header">
        <h1 tabIndex={-1} ref={headingRef}>
          {t("settings.history.title")}
        </h1>
        <div className="history-toolbar">
          <HeaderButton
            onClick={transcribeFile}
            label={t("settings.history.transcribeFile")}
            icon={FilePlus}
          />
          <HeaderButton
            onClick={openRecordingsFolder}
            label={t("settings.history.openFolder")}
            icon={FolderOpen}
          />
        </div>
      </header>
      {cleanupPending && (
        <p role="alert">{t("workspace:historyCleanupPending")}</p>
      )}
      <HistoryControls onLimitChanged={() => void loadPage()} />
      <section
        className="history-list"
        aria-label={t("settings.history.title")}
      >
        {content}
        {loadError && (
          <div className="history-state history-recovery">
            <p role="alert">{t("workspace:historyLoadError")}</p>
            <Button
              type="button"
              variant="secondary"
              onClick={() => void loadPage()}
            >
              {t("workspace:retry")}
            </Button>
          </div>
        )}
      </section>
    </div>
  );
};

interface HistoryEntryProps {
  entry: HistoryEntry;
  job?: ActiveJobStatus;
  onToggleSaved: () => void;
  onCopyText: () => Promise<boolean>;
  getAudioUrl: (entryId: number) => Promise<string | null>;
  deleteAudio: (id: number) => Promise<void>;
  retryTranscription: (id: number) => Promise<void>;
  cancelTranscription: (id: number) => Promise<void>;
}

const HistoryEntryComponent: React.FC<HistoryEntryProps> = ({
  entry,
  job,
  onToggleSaved,
  onCopyText,
  getAudioUrl,
  deleteAudio,
  retryTranscription,
  cancelTranscription,
}) => {
  const { t, i18n } = useTranslation();
  const [showCopied, setShowCopied] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const cancelDeleteRef = useRef<HTMLButtonElement>(null);
  // Pressed cancel: a running job stops after its current chunk.
  const [cancelling, setCancelling] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const [overflows, setOverflows] = useState(false);
  const textRef = useRef<HTMLParagraphElement>(null);

  // Queued or being transcribed in the background.
  const retrying = job !== undefined;
  useEffect(() => {
    if (!retrying) setCancelling(false);
  }, [retrying]);
  const hasTranscription = entry.transcription_text.trim().length > 0;
  const folded = hasTranscription && !retrying && !expanded;

  // Offer "Show more" only when the folded text is actually cut off.
  useLayoutEffect(() => {
    const el = textRef.current;
    if (!el || !folded) return;
    const measure = () => setOverflows(el.scrollHeight > el.clientHeight + 1);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [folded, entry.transcription_text]);

  const handleLoadAudio = useCallback(
    () => getAudioUrl(entry.id),
    [getAudioUrl, entry.id],
  );

  const handleCopyText = async () => {
    if (!hasTranscription) {
      return;
    }

    const copied = await onCopyText();
    if (!copied) {
      notify({ title: t("settings.history.copyError") });
      return;
    }

    setShowCopied(true);
    setTimeout(() => setShowCopied(false), 2000);
  };

  const handleDeleteEntry = async () => {
    setDeleting(true);
    try {
      await deleteAudio(entry.id);
    } catch (error) {
      console.error("Failed to delete entry:", error);
      setDeleting(false);
      notify({ title: t("settings.history.deleteError") });
    }
  };

  const formattedDate = formatDateTime(String(entry.timestamp), i18n.language);

  let progressText = t("settings.history.transcribing");
  if (job?.state === "queued") {
    progressText = t("settings.history.waiting");
  } else if (job?.state === "running" && job.percent > 0) {
    progressText = t("settings.history.transcribingPercent", {
      percent: job.percent,
    });
  }

  return (
    <article className="history-record">
      <div className="history-record-header">
        <div className="flex items-center gap-2 min-w-0">
          <p className="history-date">{formattedDate}</p>
          <span role="status" className="history-copy-status">
            {showCopied && t("settings.debug.liveLogs.copied")}
          </span>
          {entry.source_name && (
            <span
              className="flex items-center gap-1 min-w-0 text-sm text-ink-3"
              title={entry.source_name}
            >
              <FileAudio width={14} height={14} className="shrink-0" />
              <span className="truncate">{entry.source_name}</span>
            </span>
          )}
        </div>
        <div className="flex items-center shrink-0">
          <IconButton
            onClick={handleCopyText}
            disabled={!hasTranscription || retrying}
            title={t("settings.history.copyToClipboard")}
          >
            {showCopied ? (
              <Check width={16} height={16} />
            ) : (
              <Copy width={16} height={16} />
            )}
          </IconButton>
          <IconButton
            onClick={onToggleSaved}
            active={entry.saved}
            title={
              entry.saved
                ? t("settings.history.unsave")
                : t("settings.history.save")
            }
          >
            <Star
              width={16}
              height={16}
              fill={entry.saved ? "currentColor" : "none"}
            />
          </IconButton>
          {retrying ? (
            <IconButton
              onClick={() => {
                setCancelling(true);
                void cancelTranscription(entry.id);
              }}
              disabled={cancelling}
              title={t("settings.history.cancelTranscription")}
            >
              <X width={16} height={16} />
            </IconButton>
          ) : (
            <IconButton
              onClick={() => retryTranscription(entry.id)}
              title={t("settings.history.retranscribe")}
            >
              <RotateCcw width={16} height={16} />
            </IconButton>
          )}
          <IconButton
            onClick={() => setConfirmDelete(true)}
            title={t("settings.history.delete")}
          >
            <Trash2 width={16} height={16} />
          </IconButton>
        </div>
      </div>

      <div className="flex flex-col items-start gap-1 pb-2">
        <p
          ref={textRef}
          className={`history-transcript w-full ${
            retrying
              ? ""
              : hasTranscription
                ? "text-text select-text cursor-text whitespace-pre-wrap break-words"
                : "text-ink-3"
          }`}
          style={
            retrying
              ? TRANSCRIBE_PULSE
              : folded
                ? {
                    display: "-webkit-box",
                    WebkitLineClamp: FOLDED_LINES,
                    WebkitBoxOrient: "vertical",
                    overflow: "hidden",
                  }
                : undefined
          }
        >
          {retrying && <TranscribePulseKeyframes />}
          {retrying
            ? progressText
            : hasTranscription
              ? entry.transcription_text
              : entry.source_name
                ? // Cancelled, interrupted by a quit, or failed.
                  t("settings.history.notTranscribed")
                : t("settings.history.transcriptionFailed")}
        </p>
        {hasTranscription && !retrying && (expanded || overflows) && (
          <button
            type="button"
            onClick={() => setExpanded(!expanded)}
            className="history-expand"
            aria-expanded={expanded}
          >
            {expanded
              ? t("settings.history.showLess")
              : t("settings.history.showMore")}
          </button>
        )}
      </div>

      <AudioPlayer onLoadRequest={handleLoadAudio} className="history-player" />
      <Dialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title={t("workspace:historyDeleteTitle")}
        closeLabel={t("common.close")}
        showCloseButton={false}
        dismissible={!deleting}
        initialFocusRef={cancelDeleteRef}
        tone="danger"
        description={t("workspace:historyDeleteDescription")}
        footer={
          <>
            <Button
              ref={cancelDeleteRef}
              type="button"
              variant="outline"
              disabled={deleting}
              onClick={() => setConfirmDelete(false)}
            >
              {t("settings.models.cancel")}
            </Button>
            <Button
              type="button"
              variant="danger"
              disabled={deleting}
              onClick={handleDeleteEntry}
            >
              {t("settings.history.delete")}
            </Button>
          </>
        }
      />
    </article>
  );
};
