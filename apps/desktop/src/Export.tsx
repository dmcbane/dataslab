import { useState } from "react";
import * as api from "./api";
import { Radio, Trouble } from "./bits";
import { t } from "./lang";
import { inWords, PAPERS, paperOf, prefer } from "./preferences";
import { usePreferences } from "./PreferencesDialog";
import { fileName } from "./text";

/** Puts the character on paper, or into a note. It's saved by now, and nothing here changes it. */
export function Export({ id, name }: { id: number; name: string }) {
  const paper = paperOf(usePreferences());
  const [texts, setTexts] = useState(true);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<{ text: string; missing: string } | null>(null);
  const [trouble, setTrouble] = useState<unknown>(null);

  const run = async (job: () => Promise<{ text: string; missing: string } | null>) => {
    setBusy(true);
    setDone(null);
    setTrouble(null);
    try {
      setDone(await job());
    } catch (error) {
      setTrouble(error);
    } finally {
      setBusy(false);
    }
  };
  const print = () =>
    run(async () => ({
      missing: await api.printSheet(id, paper, texts),
      text: t("The sheet was sent to your program for PDFs. Print it from there. If nothing opens, save it as PDF instead."),
    }));
  const save = (kind: "pdf" | "md") =>
    run(async () => {
      const path = await api.askWhereToSaveSheet(fileName(name, t("character")), kind);
      if (path === null) return null;
      const saved = await api.saveSheet(id, path, kind === "pdf" ? { pdf: paper } : "markdown", texts);
      return { text: t("Saved as {path}", { path: saved.path }), missing: saved.missing };
    });

  return (
    <div className="levels play">
      <section className="panel wide">
        <label className="tick">
          <input type="checkbox" checked={texts} onChange={(e) => setTexts(e.target.checked)} />
          {t("With the rules text of foci and techniques")}
        </label>
        <div role="status" aria-label={t("What was done")}>
          {done && <p>{done.text}</p>}
          {done?.missing && (
            <p className="warning">{t("The sheet's font doesn't have these letters, so they're boxes: {letters}", { letters: done.missing })}</p>
          )}
        </div>
        {trouble !== null && (
          <Trouble error={trouble}>
            <button onClick={() => setTrouble(null)}>{t("Dismiss")}</button>
          </Trouble>
        )}
      </section>
      <section className="panel" aria-label={t("On paper")}>
        <h2>{t("On paper")}</h2>
        <p>{t("What changes during play gets an empty box to write in, and says what it was when it was printed.")}</p>
        <Radio
          label={t("Paper")}
          value={paper}
          options={inWords(PAPERS)}
          onChange={(paper) => {
            try {
              prefer({ paper });
            } catch (error) {
              setTrouble(error);
            }
          }}
        />
        <div className="row">
          <button disabled={busy} onClick={print}>
            {t("Print…")}
          </button>
          <button disabled={busy} onClick={() => save("pdf")}>
            {t("Save as PDF…")}
          </button>
        </div>
      </section>
      <section className="panel" aria-label={t("As a note")}>
        <h2>{t("As a note")}</h2>
        <p>{t("A Markdown file, such as for an Obsidian vault, with the main numbers as properties.")}</p>
        <p className="quiet">
          {t("To bring an older note up to date, choose it again. Only the sheet in it is replaced, so what you wrote above or below it stays, even if your system asks whether to replace the file.")}
        </p>
        <div className="row">
          <button disabled={busy} onClick={() => save("md")}>
            {t("Save as Markdown…")}
          </button>
        </div>
      </section>
    </div>
  );
}
