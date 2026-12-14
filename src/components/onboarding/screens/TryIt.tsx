import { useEffect, useId } from "react";
import { Trans, useTranslation } from "react-i18next";
import { formatKeyCombination, type OSType } from "@/lib/utils/keyboard";
import { languageList } from "@/lib/constants/languages";
import { useSettings } from "@/hooks/useSettings";
import type { CatalogModel } from "@/lib/models/catalog";
import { Button } from "../../ui/Button";
import { Switch } from "../../ui/Switch";
import { TextLink } from "../../ui/TextLink";
import { MicrophoneDropdown } from "../../settings/MicrophoneSelector";
import { LinuxGuide } from "../LinuxGuide";
import { OnboardingShell, ScreenHeader, ScreenMain } from "../OnboardingShell";
import { useOnboardingStore } from "../onboardingStore";
import { useTryEngine } from "../useTryEngine";

interface TryItProps {
  progress: { index: number; count: number };
  os: OSType;
  finished: boolean;
  model: CatalogModel | undefined;
  ready: boolean;
  download: React.ReactNode;
  onChangeModel: () => void;
  onEdit: (to: "welcome" | "model") => void;
  onBack: () => void;
  onArrive: () => void;
  onUnfinish: () => void;
  onDone: () => void;
}

export function TryIt({
  progress,
  os,
  finished,
  model,
  ready,
  download,
  onChangeModel,
  onEdit,
  onBack,
  onArrive,
  onUnfinish,
  onDone,
}: TryItProps) {
  const { t, i18n } = useTranslation();
  const engine = useTryEngine({ os });
  const { languages, atLogin, set } = useOnboardingStore();
  const { refreshAudioDevices } = useSettings();
  const transcriptId = useId();
  const silent = engine.result.kind === "silent";
  const attempted = engine.lessons.hold || engine.lessons.tap;
  const keys = formatKeyCombination(
    engine.capture.partial || engine.shortcut,
    os,
  );
  useEffect(() => {
    if (silent) void refreshAudioDevices();
  }, [silent, refreshAudioDevices]);

  const stateText = !ready
    ? t("workspace:checkingModel")
    : engine.phase === "listening"
      ? t("workspace:overlayListening")
      : engine.phase === "typing"
        ? t("overlay.transcribing")
        : silent
          ? t("onboarding.try.silentSub")
          : engine.result.kind === "noWords"
            ? t("onboarding.try.noWordsSub")
            : engine.result.kind === "nothingTyped"
              ? t("onboarding.try.nothingTypedSub")
              : attempted
                ? t("workspace:practiceRecorded")
                : t("workspace:ready");

  const shortcut = (
    <div className="setup-shortcut">
      <kbd>{keys}</kbd>
      <Button
        variant="outline"
        onClick={() => {
          if (engine.capture.capturing) engine.capture.cancel();
          else void engine.capture.start();
        }}
      >
        {t(
          engine.capture.capturing ? "common.cancel" : "onboarding.demo.change",
        )}
      </Button>
      {engine.capture.capturing && (
        <span role="status">{t("onboarding.demo.pressKeys")}</span>
      )}
    </div>
  );

  return (
    <OnboardingShell
      progress={progress}
      onBack={finished ? onUnfinish : onBack}
      hint={
        os === "linux" ? (
          <LinuxGuide
            i18nKey={
              finished ? "onboarding.linux.done" : "onboarding.linux.tryIt"
            }
          />
        ) : undefined
      }
      primary={
        <Button
          size="lg"
          onClick={finished ? onDone : onArrive}
          disabled={
            finished
              ? !ready
              : engine.phase !== "idle" || engine.capture.capturing
          }
        >
          {t(
            finished
              ? "workspace:openDictate"
              : attempted
                ? "onboarding.try.finish"
                : "workspace:skipPractice",
          )}
        </Button>
      }
    >
      <ScreenMain
        className="setup-practice"
        layout="top"
        align="stretch"
        header={
          <ScreenHeader
            title={t(
              finished ? "onboarding.done.title" : "workspace:tryDictation",
            )}
            sub={t(
              finished
                ? "workspace:setupComplete"
                : "workspace:practiceInstruction",
            )}
          />
        }
      >
        <div className="dictate-editor setup-practice-editor" hidden={finished}>
          <label htmlFor={transcriptId}>
            {t("workspace:practiceTranscript")}
          </label>
          <textarea ref={engine.field} id={transcriptId} spellCheck={false} />
          <div className="dictate-editor-footer">{shortcut}</div>
        </div>
        {finished ? (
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
              <span>{t("onboarding.done.panel.shortcut")}</span>
              {shortcut}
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
        ) : (
          <p className="setup-practice-status" role="status">
            {stateText}
          </p>
        )}
        {!ready && download}
        {!finished && silent && (
          <MicrophoneDropdown onPicked={() => engine.field.current?.focus()} />
        )}
        {!finished && engine.slowWait !== null && (
          <p className="setup-practice-status">
            <Trans
              i18nKey="onboarding.try.slowLine"
              values={{
                name: model?.name,
                wait: t("onboarding.try.seconds", {
                  value: new Intl.NumberFormat(i18n.language, {
                    maximumFractionDigits: 1,
                  }).format(engine.slowWait),
                }),
              }}
              components={{ faster: <TextLink onClick={onChangeModel} /> }}
            />
          </p>
        )}
      </ScreenMain>
    </OnboardingShell>
  );
}
