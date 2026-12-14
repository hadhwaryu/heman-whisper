import { DictationStatus } from "./DictationStatus";
import { type } from "@tauri-apps/plugin-os";
import { useTranslation } from "react-i18next";
import { useSettings } from "@/hooks/useSettings";
import { useModelStore } from "@/stores/modelStore";
import { CustomWords } from "./settings/CustomWords";
import { ShortcutInput } from "./settings/ShortcutInput";
import { ShortcutActivationSetting } from "./settings/ShortcutActivation";
import { SettingsGroup } from "./ui/SettingsGroup";

export function Dictate({
  onSetShortcut,
  onSetUpModel,
  onReviewAccess,
  inputPending,
  accessUnverified,
}: {
  onSetShortcut: () => void;
  onSetUpModel: () => void;
  onReviewAccess: () => void;
  inputPending: boolean;
  accessUnverified: boolean;
}) {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const { models, currentModel, loading, error, loadModels } = useModelStore();
  const model = models.find((entry) => entry.id === currentModel);
  const bindings = settings?.bindings;
  const primary = bindings?.transcribe?.current_binding;
  const smartEnabled = settings?.post_process_enabled;
  const shortcuts = [
    { mode: "light", keys: bindings?.transcribe_raw?.current_binding },
    { mode: smartEnabled ? "smart" : "light", keys: primary },
    {
      mode: "smart",
      keys: smartEnabled
        ? bindings?.transcribe_with_post_process?.current_binding
        : undefined,
    },
  ] as const;
  const active = shortcuts.flatMap(({ mode, keys }) =>
    keys ? [{ mode, keys }] : [],
  );
  const ready = model?.is_downloaded && active.length > 0;
  const status = accessUnverified
    ? "permissionStatusError"
    : inputPending || loading || !settings
      ? "checking"
      : error
        ? "statusError"
        : !model?.is_downloaded
          ? "missingModel"
          : ready
            ? "ready"
            : "missingShortcut";

  return (
    <div className="workspace-page dictate-workspace">
      <h1 className="sr-only">{t("workspace:dictate")}</h1>
      <DictationStatus
        status={status}
        shortcuts={
          status === "ready" || status === "missingModel" ? active : []
        }
      />
      <div className="dictate-lead">
        {status === "permissionStatusError" && (
          <button
            className="workspace-action"
            type="button"
            onClick={onReviewAccess}
          >
            {t("workspace:reviewAccess")}
          </button>
        )}
        {status === "missingModel" && (
          <button
            className="workspace-action"
            type="button"
            onClick={onSetUpModel}
          >
            {t("workspace:setUpModel")}
          </button>
        )}
        {status === "statusError" && (
          <button
            className="workspace-action"
            type="button"
            onClick={() => void loadModels()}
          >
            {t("workspace:retry")}
          </button>
        )}
        {status === "missingShortcut" && (
          <button
            className="workspace-action"
            type="button"
            onClick={onSetShortcut}
          >
            {t("workspace:shortcuts")}
          </button>
        )}
      </div>
    </div>
  );
}

export function ShortcutSettings() {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const isLinux = type() === "linux";
  return (
    <div className="workspace-page preference-page">
      <h1>{t("workspace:shortcuts")}</h1>
      <SettingsGroup>
        {settings?.bindings?.transcribe_raw && (
          <ShortcutInput shortcutId="transcribe_raw" grouped />
        )}
        <ShortcutInput shortcutId="transcribe" grouped />
        {settings?.post_process_enabled && (
          <ShortcutInput shortcutId="transcribe_with_post_process" grouped />
        )}
        <ShortcutActivationSetting descriptionMode="tooltip" grouped={true} />
        {/* Cancel shortcut remains hidden on Linux because of dynamic shortcut instability. */}
        {!isLinux && <ShortcutInput shortcutId="cancel" grouped={true} />}
      </SettingsGroup>
    </div>
  );
}

export function Vocabulary() {
  const { t } = useTranslation();
  return (
    <div className="workspace-page">
      <h1>{t("workspace:vocabulary")}</h1>
      <CustomWords />
    </div>
  );
}
