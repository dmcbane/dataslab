import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { Radio, Trouble } from "./bits";
import {
  DEFAULTS,
  FONTS,
  onPreferences,
  PAPERS,
  paperOf,
  prefer,
  type Preferences,
  preferences,
  SIZES,
  THEMES,
} from "./preferences";

export const usePreferences = () => useSyncExternalStore(onPreferences, preferences);

/** On every screen. What's behind it stays as it is, with everything that's typed. */
export function PreferencesButton() {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const close = () => {
    setOpen(false);
    // The browser only goes back to what had the keyboard, and not every system gives it to what's clicked.
    button.current?.focus();
  };
  return (
    <div className="bar">
      <button ref={button} className="small" onClick={() => setOpen(true)}>
        Preferences
      </button>
      {open && <PreferencesDialog onClose={close} />}
    </div>
  );
}

function PreferencesDialog({ onClose }: { onClose: () => void }) {
  const now = usePreferences();
  const [trouble, setTrouble] = useState<unknown>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    // The browser keeps the keyboard inside, and closes it with Escape.
    const shown = dialog.current!;
    shown.showModal();
    return () => shown.close();
  }, []);
  const choose = (change: Partial<Preferences>) => {
    setTrouble(null);
    try {
      prefer(change);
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
          <h2 id="preferences-title">Preferences</h2>
          <button onClick={() => dialog.current?.close()}>Done</button>
        </header>
        <p className="quiet">They count at once, for this computer only.</p>
        {trouble !== null && (
          <Trouble error={trouble}>
            <span>It counts until the app is closed.</span>
          </Trouble>
        )}
        <div className="groups">
          <Radio label="Theme" value={now.theme} options={THEMES} onChange={(theme) => choose({ theme })} />
          <div className="groups stacked">
            <Radio label="Font" value={now.font} options={FONTS} onChange={(font) => choose({ font })} />
            <Radio label="Size of the text" value={now.size} options={SIZES} onChange={(size) => choose({ size })} />
            <Radio label="Paper to print on" value={paperOf(now)} options={PAPERS} onChange={(paper) => choose({ paper })} />
          </div>
        </div>
        <button onClick={() => choose(DEFAULTS)}>Back to how it was at first</button>
      </div>
    </dialog>
  );
}
