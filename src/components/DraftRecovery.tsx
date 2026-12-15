import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";

type Draft = [
  number,
  "dispatched" | "interrupted" | "unconfirmed",
  string | null,
  number,
];
export function DraftRecovery() {
  const { t } = useTranslation();
  const [draft, setDraft] = useState<Draft>();
  const [failed, setFailed] = useState(false);
  const generation = useRef(0);
  useEffect(() => {
    let disposed = false;
    let expiry: number | undefined;
    async function refresh() {
      if (disposed) return;
      const request = ++generation.current;
      const started = Date.now();
      window.clearTimeout(expiry);
      setDraft(undefined);
      setFailed(false);
      const current = await invoke<Draft | null>("current_draft").catch(
        () => null,
      );
      if (!current || request !== generation.current) return;
      // Deduct IPC time. A remount must never restart the native lifetime.
      const remaining = current[3] - Math.max(0, Date.now() - started);
      if (!(remaining > 0 && remaining <= 60000)) return;
      setDraft(current);
      expiry = window.setTimeout(() => {
        if (request === generation.current) setDraft(undefined);
      }, remaining);
    }
    const ready = listen("draft-state", refresh);
    void ready.then(refresh, refresh);
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      disposed = true;
      ++generation.current;
      window.clearTimeout(expiry);
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", refresh);
      void ready.then((stop) => stop()).catch(console.warn);
    };
  }, []);
  if (!draft) return null;
  async function finish(copy: boolean) {
    if (!draft) return;
    const request = generation.current;
    try {
      await invoke("recover_draft", { session: draft[0], copy });
      setDraft((current) => (current === draft ? undefined : current));
    } catch {
      if (request === generation.current) setFailed(true);
    }
  }
  return (
    <aside className="draft-recovery" aria-label="Draft recovery">
      <div className="draft-content">
        <span role="status">
          {failed
            ? t("workspace:draftFailed")
            : draft[1] === "interrupted"
              ? t("workspace:interruptedDraft")
              : draft[1] === "dispatched"
                ? t("workspace:sentDraft")
                : t("workspace:uncertainDraft")}
        </span>
        {draft[2] && <p dir="auto">{draft[2]}</p>}
      </div>
      <button onClick={() => void finish(true)}>
        {t("workspace:copyDraft")}
      </button>
      <button onClick={() => void finish(false)}>
        {t("workspace:dismissDraft")}
      </button>
    </aside>
  );
}
