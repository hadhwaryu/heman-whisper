import { AudioLines, BookOpen, History, Settings2 } from "lucide-react";
import React from "react";
import { useTranslation } from "react-i18next";
import WhisperIcon from "./icons/WhisperIcon";
import { ShortcutSettings } from "./Dictate";
import { LanguageSettings } from "./settings/general/GeneralSettings";
import type { AppSettings } from "@/bindings";
import {
  InsertionSettings,
  PrivacySettings,
} from "./settings/advanced/AdvancedSettings";
import { useSettings } from "../hooks/useSettings";
import {
  GeneralSettings,
  AdvancedSettings,
  HistorySettings,
  AboutSettings,
  PostProcessingSettings,
  ModelsSettings,
} from "./settings";

export type SidebarSection =
  | keyof typeof SECTIONS_CONFIG
  | "dictate"
  | "vocabulary";

interface SectionConfig {
  labelKey: string;
  /** `null` when App renders the section itself (Debug, with its handlers). */
  component: React.ComponentType | null;
  enabled: (settings: AppSettings | null) => boolean;
}

export const SECTIONS_CONFIG = {
  general: {
    labelKey: "workspace:speechSound",
    component: GeneralSettings,
    enabled: () => true,
  },
  shortcuts: {
    labelKey: "workspace:shortcuts",
    component: ShortcutSettings,
    enabled: () => true,
  },
  languages: {
    labelKey: "settings.languages.title",
    component: LanguageSettings,
    enabled: () => true,
  },
  insertion: {
    labelKey: "workspace:insertion",
    component: InsertionSettings,
    enabled: () => true,
  },
  history: {
    labelKey: "sidebar.history",
    component: HistorySettings,
    enabled: () => true,
  },
  models: {
    labelKey: "sidebar.models",
    component: ModelsSettings,
    enabled: () => true,
  },
  privacy: {
    labelKey: "workspace:privacy",
    component: PrivacySettings,
    enabled: () => true,
  },
  advanced: {
    labelKey: "sidebar.advanced",
    component: AdvancedSettings,
    enabled: () => true,
  },
  postprocessing: {
    labelKey: "workspace:smart",
    component: PostProcessingSettings,
    enabled: (settings) => settings?.post_process_enabled ?? false,
  },
  debug: {
    labelKey: "sidebar.debug",
    component: null,
    enabled: (settings) => settings?.debug_mode ?? false,
  },
  about: {
    labelKey: "sidebar.about",
    component: AboutSettings,
    enabled: () => true,
  },
} as const satisfies Record<string, SectionConfig>;

interface SidebarProps {
  activeSection: SidebarSection;
  onSectionChange: (section: SidebarSection) => void;
}

export const Sidebar: React.FC<SidebarProps> = ({
  activeSection,
  onSectionChange,
}) => {
  const { t } = useTranslation();
  const primary =
    activeSection === "dictate" ||
    activeSection === "vocabulary" ||
    activeSection === "history";
  const buttonClass = "workspace-link";

  return (
    <header className="workspace-header">
      <div className="workspace-brand">
        <WhisperIcon size={32} />
        {t("workspace:brand")}
      </div>
      <nav aria-label={t("workspace:navigation")} className="workspace-nav">
        <button
          type="button"
          className={buttonClass}
          aria-current={activeSection === "dictate" ? "page" : undefined}
          onClick={() => onSectionChange("dictate")}
        >
          <AudioLines size={18} aria-hidden="true" />
          {t("workspace:dictate")}
        </button>
        <button
          type="button"
          className={buttonClass}
          aria-current={activeSection === "vocabulary" ? "page" : undefined}
          onClick={() => onSectionChange("vocabulary")}
        >
          <BookOpen size={18} aria-hidden="true" />
          {t("workspace:vocabulary")}
        </button>
        <button
          type="button"
          className={buttonClass}
          aria-current={activeSection === "history" ? "page" : undefined}
          onClick={() => onSectionChange("history")}
        >
          <History size={18} aria-hidden="true" />
          {t("sidebar.history")}
        </button>
        <button
          type="button"
          className={buttonClass}
          aria-current={!primary ? "page" : undefined}
          onClick={() => onSectionChange("general")}
        >
          <Settings2 size={18} aria-hidden="true" />
          {t("workspace:preferences")}
        </button>
      </nav>
    </header>
  );
};

export function PreferenceNavigation({
  activeSection,
  onSectionChange,
}: SidebarProps) {
  const { t } = useTranslation();
  const { settings } = useSettings();

  const availableSections = Object.entries(SECTIONS_CONFIG)
    .filter(([id, config]) => id !== "history" && config.enabled(settings))
    .map(([id, config]) => ({
      id: id as keyof typeof SECTIONS_CONFIG,
      ...config,
    }));

  return (
    <nav
      aria-label={t("workspace:preferenceCategories")}
      className="workspace-subnav"
    >
      {availableSections.map(({ id, labelKey }) => (
        <button
          key={id}
          type="button"
          className="workspace-link"
          aria-current={activeSection === id ? "page" : undefined}
          onClick={() => onSectionChange(id)}
        >
          {t(labelKey)}
        </button>
      ))}
    </nav>
  );
}
