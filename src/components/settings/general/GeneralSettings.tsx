import React from "react";
import { useTranslation } from "react-i18next";
import { MicrophoneSelector } from "../MicrophoneSelector";
import { ChannelSelector } from "../ChannelSelector";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { OutputDeviceSelector } from "../OutputDeviceSelector";
import { AudioFeedback } from "../AudioFeedback";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { useOsType } from "../../../hooks/useOsType";
import { useSettings } from "../../../hooks/useSettings";
import { VolumeSlider } from "../VolumeSlider";
import { MuteWhileRecording } from "../MuteWhileRecording";
import { ModelSettingsCard } from "./ModelSettingsCard";
import { PreferredLanguages } from "../PreferredLanguages";
import { ChineseScriptSetting } from "../ChineseScript";
import { isChinese } from "@/lib/utils/languageSuggestions";

export const LanguageSettings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  // Only for Chinese speakers, or anyone who already picked a script.
  const speaksChinese =
    (getSetting("spoken_languages") ?? []).some(isChinese) ||
    (getSetting("chinese_script") ?? "as_transcribed") !== "as_transcribed";
  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <SettingsGroup>
        <PreferredLanguages descriptionMode="tooltip" grouped={true} />
        {speaksChinese && (
          <ChineseScriptSetting descriptionMode="tooltip" grouped={true} />
        )}
      </SettingsGroup>
      <ModelSettingsCard />
    </div>
  );
};

export const GeneralSettings: React.FC = () => {
  const { t } = useTranslation();
  const { audioFeedbackEnabled, getSetting, updateSetting, isUpdating } =
    useSettings();
  const osType = useOsType();
  return (
    <div className="workspace-page preference-page sound-preferences">
      <h1>{t("workspace:speechSound")}</h1>
      <SettingsGroup>
        <MicrophoneSelector descriptionMode="inline" grouped />
        <ChannelSelector descriptionMode="inline" grouped />
        {osType === "macos" && (
          <ToggleSwitch
            checked={getSetting("noise_reduction") ?? false}
            onChange={(enabled) => updateSetting("noise_reduction", enabled)}
            isUpdating={isUpdating("noise_reduction")}
            label={t("settings.sound.noiseReduction.label")}
            description={t("settings.sound.noiseReduction.description")}
            descriptionMode="inline"
            grouped
          />
        )}
        <AudioFeedback descriptionMode="inline" grouped />
        <OutputDeviceSelector
          descriptionMode="inline"
          grouped={true}
          disabled={!audioFeedbackEnabled}
        />
        <VolumeSlider disabled={!audioFeedbackEnabled} />
        <MuteWhileRecording descriptionMode="inline" grouped />
      </SettingsGroup>
    </div>
  );
};
