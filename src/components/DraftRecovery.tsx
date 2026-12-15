import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";

type Draft = [
  number,
  "clear" | "dispatched" | "interrupted" | "unconfirmed",
  (string | null)?,
];
export function DraftRecovery() {
  const { t } = useTranslation();
  const [draft, setDraft] = useState<Draft>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    const ready = listen<Draft>("draft-state", ({ payload }) => {
      setFailed(false);
      setDraft(payload[1] === "clear" ? undefined : payload);
    });
    return () => {
      void ready.then((stop) => stop()).catch(console.warn);
    };
  }, []);
  if (!draft) return null;
  async function finish(copy: boolean) {
    if (!draft) return;
    try {
      await invoke("recover_draft", { session: draft[0], copy });
      setDraft((current) => (current === draft ? undefined : current));
    } catch {
      setFailed(true);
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
