import { useId, useRef, useState } from "react";
import { BookOpen, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useSettings } from "../../hooks/useSettings";
import { isComposingKeyEvent } from "../../lib/utils/keyboard";
import { Button } from "../ui/Button";
import "./CustomWords.css";

const normalizeCustomWord = (word: string) =>
  word
    .replace(/[<>"']/g, "")
    .replace(/\s+/g, " ")
    .trim();

export function CustomWords() {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const field = useRef<HTMLInputElement>(null);
  const id = useId();
  const [newWord, setNewWord] = useState("");
  const customWords = getSetting("custom_words") ?? [];
  const normalizedWord = normalizeCustomWord(newWord);
  const tooLong = normalizedWord.length > 50;
  const duplicate = !tooLong && customWords.includes(normalizedWord);
  const error = tooLong
    ? t("workspace:vocabularyLimit")
    : duplicate
      ? t("settings.advanced.customWords.duplicate", { word: normalizedWord })
      : null;
  const saving = isUpdating("custom_words");

  const handleAddWord = () => {
    if (!normalizedWord || error || saving) return;
    void updateSetting("custom_words", [...customWords, normalizedWord]);
    setNewWord("");
    field.current?.focus();
  };

  const handleRemoveWord = (wordToRemove: string) => {
    if (saving) return;
    field.current?.focus();
    void updateSetting(
      "custom_words",
      customWords.filter((word) => word !== wordToRemove),
    );
  };

  return (
    <div className="vocabulary-panel">
      <p className="vocabulary-description">
        {t("settings.advanced.customWords.description")}
      </p>
      <div className="vocabulary-editor">
        <label htmlFor={id}>{t("workspace:vocabularyField")}</label>
        <div className="vocabulary-field-row">
          <input
            id={id}
            ref={field}
            type="text"
            value={newWord}
            onChange={(event) => setNewWord(event.target.value)}
            onKeyDown={(event) => {
              if (
                event.key !== "Enter" ||
                isComposingKeyEvent(event.nativeEvent)
              )
                return;
              event.preventDefault();
              handleAddWord();
            }}
            placeholder={t("settings.advanced.customWords.placeholder")}
            readOnly={saving}
            aria-invalid={error ? true : undefined}
            aria-describedby={error ? id + "-error" : undefined}
          />
          <Button
            type="button"
            onClick={handleAddWord}
            disabled={!normalizedWord || error !== null || saving}
          >
            {t("settings.advanced.customWords.add")}
          </Button>
        </div>
        {error && (
          <p className="vocabulary-error" role="status" id={id + "-error"}>
            {error}
          </p>
        )}
      </div>
      <section className="vocabulary-saved" aria-labelledby={id + "-saved"}>
        <h2 id={id + "-saved"}>{t("workspace:vocabularyEntries")}</h2>
        {customWords.length === 0 ? (
          <p className="vocabulary-empty">
            <BookOpen size={26} aria-hidden="true" />
            {t("workspace:vocabularyEmpty")}
          </p>
        ) : (
          <ul className="vocabulary-list">
            {customWords.map((word) => (
              <li key={word}>
                <span>{word}</span>
                <button
                  type="button"
                  onClick={() => handleRemoveWord(word)}
                  disabled={saving}
                  aria-label={t("settings.advanced.customWords.remove", {
                    word,
                  })}
                >
                  <X width={16} height={16} aria-hidden="true" />
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
