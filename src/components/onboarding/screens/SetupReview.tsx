import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useShortcutCapture } from "@/hooks/useShortcutCapture";
import { formatKeyCombination, type OSType } from "@/lib/utils/keyboard";
import { languageList } from "@/lib/constants/languages";
import { useSettings } from "@/hooks/useSettings";
import type { CatalogModel } from "@/lib/models/catalog";
import { isHistoryOff } from "../../settings/history/HistoryControls";
import { Button } from "../../ui/Button";
import { Switch } from "../../ui/Switch";
import { LinuxGuide } from "../LinuxGuide";
import { OnboardingShell, ScreenHeader, ScreenMain } from "../OnboardingShell";
import { useOnboardingStore } from "../onboardingStore";

interface SetupReviewProps {
  progress: { index: number; count: number };
  os: OSType;
  model: CatalogModel | undefined;
  onEdit: (to: "welcome" | "model") => void;
  onBack: () => void;
  onDone: () => void;
}

export function SetupReview({
  progress,
  os,
  model,
  onEdit,
  onBack,
  onDone,
}: SetupReviewProps) {
  const { t, i18n } = useTranslation();
  const { languages, atLogin, set, preview } = useOnboardingStore();
  const { getSetting, settings } = useSettings();
  const capture = useShortcutCapture("transcribe", os, {
    inert: preview,
    escapeCancels: true,
  });
  const smartKeys =
    getSetting("bindings")?.transcribe_with_post_process?.current_binding;
  const keys = formatKeyCombination(
    capture.partial ||
      getSetting("bindings")?.transcribe?.current_binding ||
      "",
    os,
  );
  useEffect(() => {
    if (!preview) void commands.initializeShortcuts().catch(console.error);
  }, [preview]);
  const shortcut = (
    <div className="setup-shortcut">
      <kbd>{keys}</kbd>
      <Button
        variant="outline"
        onClick={() => {
          if (capture.capturing) capture.cancel();
          else void capture.start();
        }}
      >
        {t(
          capture.capturing
            ? "onboarding.demo.cancel"
            : "onboarding.demo.change",
        )}
      </Button>
      {capture.capturing && (
        <span role="status">{t("onboarding.demo.pressKeys")}</span>
      )}
    </div>
  );

  return (
    <OnboardingShell
      progress={progress}
      onBack={onBack}
      hint={
        os === "linux" ? (
          <LinuxGuide i18nKey="onboarding.linux.done" />
        ) : os === "macos" && settings ? (
          t(
            isHistoryOff(settings)
              ? "workspace:historyOff"
              : "workspace:setupHistory",
          )
        ) : undefined
      }
      primary={
        <Button size="lg" onClick={onDone} disabled={capture.capturing}>
          {t("workspace:openDictate")}
        </Button>
      }
    >
      <ScreenMain
        className="setup-review"
        layout="top"
        align="stretch"
        header={
          <ScreenHeader
            title={t("onboarding.done.title")}
            sub={t(
              os === "macos" &&
                getSetting("keyboard_implementation") === "handy_keys"
                ? "workspace:upgradeHint"
                : "workspace:setupComplete",
            )}
          />
        }
      >
        <div className="setup-summary">
          <div>
            <span>{t("onboarding.done.panel.languages")}</span>
            <Button variant="outline" onClick={() => onEdit("welcome")}>
              {languageList(languages, i18n.language)}
            </Button>
          </div>
          <div>
            <span>{t("onboarding.done.panel.model")}</span>
            <Button variant="outline" onClick={() => onEdit("model")}>
              {model?.name || t("workspace:chooseModel")}
            </Button>
          </div>
          <div>
            <span>{t("workspace:light")}</span>
            {shortcut}
          </div>
          <div>
            <span>{t("workspace:smart")}</span>
            <div className="setup-shortcut">
              {smartKeys ? (
                <kbd>{formatKeyCombination(smartKeys, os)}</kbd>
              ) : (
                t("settings.general.shortcut.none")
              )}
            </div>
          </div>
          <div>
            <span>{t("onboarding.done.atLogin")}</span>
            <Switch
              checked={atLogin}
              onChange={(on) => set({ atLogin: on })}
              ariaLabel={t("onboarding.done.atLogin")}
            />
          </div>
        </div>
      </ScreenMain>
    </OnboardingShell>
  );
}
