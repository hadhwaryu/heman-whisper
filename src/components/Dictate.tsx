import { bindingKeys } from "@/lib/utils/keyboard";
import { DictationStatus, type useDictationPhase } from "./DictationStatus";
import { type } from "@tauri-apps/plugin-os";
import { useTranslation } from "react-i18next";
import { useSettings } from "@/hooks/useSettings";
import { useModelStore } from "@/stores/modelStore";
import { CustomWords } from "./settings/CustomWords";
import { ShortcutInput } from "./settings/ShortcutInput";
import { ShortcutActivationSetting } from "./settings/ShortcutActivation";
import { SettingsGroup } from "./ui/SettingsGroup";

export function Dictate({
  phase,
  onSetShortcut,
  onSetUpModel,
  onReviewAccess,
  inputPending,
  accessUnverified,
}: {
  phase: ReturnType<typeof useDictationPhase>;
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
  const shortcuts = [
    { mode: "light", keys: bindings?.transcribe?.current_binding },
    {
      mode: "smart",
      keys: bindings?.transcribe_with_post_process?.current_binding,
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
        phase={phase}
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

// A generic modifier shares a physical key with either side. Preserve
// explicit sides so e.g. Left Option and Right Option remain independent.
function shortcutParts(binding?: string) {
  return bindingKeys(binding?.toLowerCase()).map((part) => {
    const modifier =
      /^(option|opt|alt|shift|control|ctrl|cmd|command|meta|super|win|windows)(?:_?(left|right))?$/.exec(
        part,
      );
    if (!modifier) return { key: part, side: undefined };
    const [, name, side] = modifier;
    const key = name
      .replace(/^(opt|alt)$/, "option")
      .replace(/^control$/, "ctrl")
      .replace(/^(command|meta|super|win|windows)$/, "cmd");
    return { key, side };
  });
}

function shortcutsOverlap(
  a: ReturnType<typeof shortcutParts>,
  b: ReturnType<typeof shortcutParts>,
) {
  return (
    a.length === b.length &&
    a.every(({ key, side }) =>
      b.some(
        (other) =>
          key === other.key && (!side || !other.side || side === other.side),
      ),
    )
  );
}

export function ShortcutSettings() {
  const { t } = useTranslation();
  const os = type();
  const { settings } = useSettings();
  const shortcuts = Object.values(settings?.bindings ?? {})
    .map((binding) => shortcutParts(binding?.current_binding))
    .filter((parts) => parts.length);
  const hasConflict = shortcuts.some((shortcut, index) =>
    shortcuts
      .slice(index + 1)
      .some((other) => shortcutsOverlap(shortcut, other)),
  );
  const supportsUpgrade =
    os === "macos" && settings?.keyboard_implementation === "handy_keys";
  return (
    <div className="workspace-page preference-page">
      <h1>{t("workspace:shortcuts")}</h1>
      <p className="text-sm text-ink-3">
        {t("workspace:shortcutRoles")}{" "}
        {supportsUpgrade && t("workspace:upgradeHint")}
      </p>
      {hasConflict && <p role="alert">{t("workspace:shortcutConflict")}</p>}
      <SettingsGroup>
        <ShortcutInput
          shortcutId="transcribe"
          descriptionMode="inline"
          grouped
        />
        <ShortcutInput
          shortcutId="transcribe_with_post_process"
          descriptionMode="inline"
          grouped
        />
        <ShortcutActivationSetting descriptionMode="tooltip" grouped={true} />
        {/* Cancel shortcut remains hidden on Linux because of dynamic shortcut instability. */}
        {os !== "linux" && <ShortcutInput shortcutId="cancel" grouped={true} />}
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
