import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { Choice, Radio, Trouble } from "./bits";
import { LANGUAGES, spoken, t } from "./lang";
import {
  DEFAULTS,
  FONTS,
  inWords,
  looksOf,
  onPreferences,
  PAPERS,
  paperOf,
  prefer,
  type Preferences,
  preferences,
  rescue,
  SIZES,
  THEMES,
  withoutTheme,
} from "./preferences";
import { ThemeEditor } from "./ThemeEditor";
import { copyOf, type OwnTheme } from "./themes";

/** The word that most people know it by, whatever language the app is in. */
const FINDABLE = "Language";

export const usePreferences = () => useSyncExternalStore(onPreferences, preferences);

/** On every screen. What's behind it stays as it is, with everything that's typed. */
export function PreferencesButton() {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const now = usePreferences();
  const close = () => {
    setOpen(false);
    // The browser only goes back to what had the keyboard, and not every system gives it to what's clicked.
    button.current?.focus();
  };
  return (
    <div className="bar" style={rescue(now)}>
      <button ref={button} className="small" onClick={() => setOpen(true)}>
        {t("Preferences")}
      </button>
      {open && <PreferencesDialog onClose={close} />}
    </div>
  );
}

function PreferencesDialog({ onClose }: { onClose: () => void }) {
  const now = usePreferences();
  const [trouble, setTrouble] = useState<unknown>(null);
  /** The theme that's edited, as it was before. */
  const [before, setBefore] = useState<OwnTheme | null>(null);
  const [deleting, setDeleting] = useState(false);
  const own = now.own.find(({ id }) => id === now.theme);
  const nameOf = (theme: OwnTheme) => theme.name.trim() || t("Unnamed theme");
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    // The browser keeps the keyboard inside, and closes it with Escape.
    const shown = dialog.current!;
    shown.showModal();
    return () => shown.close();
  }, []);
  const choose = (change: Partial<Preferences>) => {
    setTrouble(null);
    setDeleting(false);
    try {
      prefer(change);
    } catch (error) {
      setTrouble(error);
    }
  };
  const edit = (theme: OwnTheme) => {
    setBefore(theme);
    // From its beginning, as the dialog may be scrolled down.
    dialog.current?.scrollTo(0, 0);
  };
  const clone = () => {
    const builtIn = THEMES.find(({ value }) => value === now.theme);
    try {
      if (!own && !builtIn) throw new Error(t("This theme isn't there anymore"));
      const copy = own ? copyOf(nameOf(own), own, now.own) : copyOf(t(builtIn!.label), looksOf(builtIn!.value), now.own);
      choose({ own: [...now.own, copy], theme: copy.id });
      edit(copy);
    } catch (error) {
      setTrouble(error);
    }
  };
  return (
    <dialog
      ref={dialog}
      className="preferences"
      aria-labelledby="preferences-title"
      // In development, React shows everything twice, and the first time's end arrives when it's open again.
      onClose={() => !dialog.current?.open && onClose()}
      // Beside the dialog. Everything in it is inside the div.
      onClick={(e) => e.target === e.currentTarget && dialog.current?.close()}
    >
      <div className="panel">
        <header className="top">
          <h2 id="preferences-title">{t(before ? "Edit a theme" : "Preferences")}</h2>
          <button onClick={() => dialog.current?.close()}>{t("Done")}</button>
        </header>
        <p className="quiet">{t("Changes count at once, for this computer only.")}</p>
        {trouble !== null && (
          <Trouble error={trouble}>
            <span>{t("It counts until the app is closed.")}</span>
          </Trouble>
        )}
        {before && own ? (
          <ThemeEditor
            theme={own}
            before={before}
            rescued={rescue(now) !== undefined}
            onChange={(theme) => choose({ own: now.own.map((one) => (one.id === theme.id ? theme : one)) })}
            onBack={() => setBefore(null)}
          />
        ) : (
          <>
            <Choice
              // Somebody who can't read the others finds it by the English word and by the languages' own names.
              label={now.language === "en" ? t("Language") : `${t("Language")} · ${FINDABLE}`}
              value={spoken(now.language)}
              options={LANGUAGES.map(({ code, name }) => ({ value: code, label: name }))}
              onChange={(language) => language !== null && choose({ language })}
              needed
            />
            <div className="groups">
              <div>
                <Radio
                  label={t("Theme")}
                  value={now.theme}
                  options={[
                    ...inWords(THEMES),
                    ...now.own.map((one) => ({ value: one.id, label: nameOf(one), hint: t("Your own") })),
                  ]}
                  onChange={(theme) => choose({ theme })}
                />
                {deleting && own ? (
                  <div className="theme-tools" role="alert">
                    <p>{t("Delete “{name}” for good?", { name: nameOf(own) })}</p>
                    <div className="row">
                      <button className="danger" onClick={() => choose(withoutTheme(now, own.id))}>
                        {t("Delete the theme")}
                      </button>
                      <button autoFocus onClick={() => setDeleting(false)}>
                        {t("Keep it")}
                      </button>
                    </div>
                  </div>
                ) : (
                  <div className="row theme-tools">
                    <button onClick={clone}>{t("Clone this theme")}</button>
                    {own && <button onClick={() => edit(own)}>{t("Edit")}</button>}
                    {own && <button onClick={() => setDeleting(true)}>{t("Delete")}</button>}
                  </div>
                )}
              </div>
              <div className="groups stacked">
                <Radio label={t("Font")} value={now.font} options={inWords(FONTS)} onChange={(font) => choose({ font })} />
                {own && own.font !== null && <p className="quiet">{t("The theme has its own font, so this one counts in the others.")}</p>}
                <Radio label={t("Size of the text")} value={now.size} options={inWords(SIZES)} onChange={(size) => choose({ size })} />
                <Radio label={t("Paper to print on")} value={paperOf(now)} options={inWords(PAPERS)} onChange={(paper) => choose({ paper })} />
              </div>
            </div>
            <button onClick={() => choose({ ...DEFAULTS, language: now.language, own: now.own })}>{t("Back to how it was at first")}</button>
          </>
        )}
      </div>
    </dialog>
  );
}
