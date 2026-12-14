import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type AppSettings } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { Input } from "../../ui/Input";
import { Switch } from "../../ui/Switch";

export const isHistoryOff = (settings: AppSettings) =>
  settings.history_paused === true ||
  (settings.history_limit === 0 &&
    settings.recording_retention_period === "preserve_limit");

export function HistoryControls({
  onLimitChanged,
}: {
  onLimitChanged: () => void;
}) {
  const { t } = useTranslation();
  const { settings, refreshSettings } = useSettings();
  const limit = settings?.history_limit ?? 0;
  const [draft, setDraft] = useState(String(limit));
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const cancel = useRef<HTMLButtonElement>(null);
  const inputId = useId();
  useEffect(() => setDraft(String(limit)), [limit]);
  if (!settings) return null;

  const enabled = !isHistoryOff(settings);
  const countPolicy = settings.recording_retention_period === "preserve_limit";
  const next = Number(draft);
  const valid = Number.isInteger(next) && next >= 1 && next <= 1000;

  const save = async (
    operation: () => ReturnType<typeof commands.updateHistoryLimit>,
  ) => {
    setSaving(true);
    setFailed(false);
    try {
      const result = await operation();
      await refreshSettings();
      onLimitChanged();
      setFailed(result.status === "error");
    } catch {
      setFailed(true);
    } finally {
      setSaving(false);
    }
  };

  const applyLimit = () => {
    setConfirm(false);
    void save(() => commands.updateHistoryLimit(next));
  };

  return (
    <section
      className="history-controls"
      aria-label={t("workspace:historyCapture")}
    >
      <div className="history-control-row">
        <div>
          <strong>{t("workspace:historyCapture")}</strong>
          <p>
            {t(
              enabled
                ? "workspace:historyEnableHelp"
                : "workspace:historyOffDescription",
            )}
          </p>
        </div>
        <Switch
          checked={enabled}
          ariaLabel={t("workspace:historyCapture")}
          disabled={saving}
          onChange={(on) => void save(() => commands.setHistoryCapture(on))}
        />
      </div>
      <form
        className="history-control-row"
        onSubmit={(event) => {
          event.preventDefault();
          if (!enabled || !countPolicy || !valid || saving || next === limit)
            return;
          if (next < limit) setConfirm(true);
          else applyLimit();
        }}
      >
        <div>
          <label htmlFor={inputId}>
            <strong>{t("workspace:historyEntriesToKeep")}</strong>
          </label>
          <p>
            {t(
              countPolicy
                ? "workspace:historyKeepHelp"
                : "workspace:historyLimitOtherPolicy",
            )}
          </p>
        </div>
        <div className="history-limit-action">
          <Input
            id={inputId}
            type="number"
            min={1}
            max={1000}
            value={draft}
            disabled={saving || !enabled || !countPolicy}
            onChange={(event) => setDraft(event.target.value)}
          />
          <Button
            type="submit"
            variant="outline"
            disabled={
              saving || !enabled || !countPolicy || !valid || next === limit
            }
          >
            {t("workspace:historyApplyLimit")}
          </Button>
        </div>
      </form>
      {failed && (
        <p className="history-control-error" role="alert">
          {t("workspace:historySettingsError")}
        </p>
      )}
      <Dialog
        open={confirm}
        onOpenChange={setConfirm}
        tone="danger"
        initialFocusRef={cancel}
        closeLabel={t("common.close")}
        title={t("workspace:historyLimitConfirm")}
        footer={
          <>
            <Button
              ref={cancel}
              variant="outline"
              onClick={() => setConfirm(false)}
            >
              {t("common.cancel")}
            </Button>
            <Button variant="danger" onClick={applyLimit}>
              {t("workspace:historyApplyLimit")}
            </Button>
          </>
        }
      >
        <p>{t("workspace:historyLimitConfirmBody")}</p>
      </Dialog>
    </section>
  );
}
