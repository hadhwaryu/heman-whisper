import React, { useState, useEffect } from "react";
import { getVersion } from "@tauri-apps/api/app";

import ModelSelector from "../model-selector";
import NoticeChip from "./NoticeChip";
import TranscriptionStatus from "./TranscriptionStatus";

interface FooterProps {
  historyStatus: string | null;
  onShowHistory: () => void;
}

const Footer: React.FC<FooterProps> = ({ onShowHistory, historyStatus }) => {
  const [version, setVersion] = useState("");

  useEffect(() => {
    const fetchVersion = async () => {
      try {
        const appVersion = await getVersion();
        setVersion(appVersion);
      } catch (error) {
        console.error("Failed to get app version:", error);
        setVersion("0.1.2");
      }
    };

    fetchVersion();
  }, []);

  return (
    <footer className="w-full border-t border-line pt-3">
      <div className="flex flex-wrap gap-3 justify-between items-center text-xs px-4 pb-3 text-ink-2">
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <ModelSelector />
          {historyStatus && <span>{historyStatus}</span>}
          <TranscriptionStatus onShowHistory={onShowHistory} />
        </div>

        <div className="flex items-center gap-3">
          <div className="flex items-center gap-1">
            {/* eslint-disable-next-line i18next/no-literal-string */}
            <span>v{version}</span>
          </div>
          <NoticeChip />
        </div>
      </div>
    </footer>
  );
};

export default Footer;
