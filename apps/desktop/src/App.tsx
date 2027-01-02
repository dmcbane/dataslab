import { type FormEvent, useEffect, useState } from "react";
import * as api from "./api";
import { Prose, Trouble } from "./bits";
import { Editor, firstTab, type Tab } from "./Editor";
import { ImportScreen } from "./ImportScreen";
import slab from "./images/slab.webp";
import { listed, said, t, tn, useLanguage } from "./lang";
import { CLASSES, named } from "./names";
import { PreferencesButton, usePreferences } from "./PreferencesDialog";
import { keepRecent, loadRecent, type Recent, withRecent, without } from "./recent";
import { fileName } from "./text";
import type { CharacterLine } from "./types/CharacterLine";
import type { Content } from "./types/Content";
import type { Draft } from "./types/Draft";
import type { OpenCampaign } from "./types/OpenCampaign";

/** `unread`: why the preferences couldn't be read. */
export function App(props: { unread: Error | null }) {
  useLanguage(usePreferences().language);
  const [unread, setUnread] = useState(props.unread);
  const [content, setContent] = useState<Content | null>(null);
  const [campaign, setCampaign] = useState<OpenCampaign | null>(null);
  const [recent, setRecent] = useState<Recent[]>([]);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [importing, setImporting] = useState(false);
  const [tab, setTab] = useState<Tab>("creation");
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);

  const open = (draft: Draft) => {
    setDraft(draft);
    setTab(firstTab(draft));
  };

  const list = (recent: Recent[]) => {
    setRecent(recent);
    keepRecent(recent);
  };
  /** After it was opened, made or renamed. */
  const show = (campaign: OpenCampaign) => {
    setCampaign(campaign);
    list(withRecent(recent, campaign));
  };

  /** Does one thing at a time and shows what goes wrong. */
  const run = async (work: () => Promise<void>) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await work();
    } catch (e) {
      setError(e);
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    void run(async () => {
      const [content, campaign] = await Promise.all([api.content(), api.currentCampaign()]);
      setContent(content);
      setCampaign(campaign);
      setRecent(loadRecent());
    });
  }, []);

  const where = draft ? "character" : importing ? "import" : campaign ? "campaign" : "start";
  useEffect(() => {
    // In braces, as newer browsers return a promise, which React would take for a clean-up.
    window.scrollTo(0, 0);
  }, [where]);

  return (
    <>
      <PreferencesButton />
      {unread !== null && (
        <Trouble error={unread}>
          <button onClick={() => setUnread(null)}>{t("Dismiss")}</button>
        </Trouble>
      )}
      {error !== null && (
        <Trouble error={error}>
          <button onClick={() => setError(null)}>{t("Dismiss")}</button>
        </Trouble>
      )}
      {content && !campaign && (
        <Start
          busy={busy}
          onNew={(name) =>
            run(async () => {
              const path = await api.askWhereToSave(`${fileName(name)}.slab`);
              if (path !== null) show(await api.createCampaign(path, name));
            })
          }
          onOpen={() =>
            run(async () => {
              const path = await api.askWhatToOpen();
              if (path !== null) show(await api.openCampaign(path));
            })
          }
          recent={recent}
          onRecent={(path) => run(async () => show(await api.openCampaign(path)))}
          onForget={(path) => run(async () => list(without(recent, path)))}
        />
      )}
      {content && campaign && !draft && !importing && (
        <Characters
          campaign={campaign}
          busy={busy}
          onAdd={() => run(async () => open(await api.addCharacter(null)))}
          onImport={() => setImporting(true)}
          onRead={(id) => run(async () => open(await api.readCharacter(id)))}
          onRename={(name) => run(async () => show(await api.renameCampaign(name)))}
          onDelete={(line) =>
            run(async () => {
              try {
                setCampaign(await api.deleteCharacter(line.id, line.revision));
              } catch (e) {
                // The list may be out of date. Show what's there now, and why nothing was deleted.
                setCampaign(await api.currentCampaign());
                throw e;
              }
            })
          }
          onClose={() =>
            run(async () => {
              await api.closeCampaign();
              setCampaign(null);
            })
          }
        />
      )}
      {content && campaign && !draft && importing && (
        <ImportScreen
          content={content}
          campaign={campaign.name}
          busy={busy}
          onAdd={(start) =>
            run(async () => {
              open(await api.addCharacter(start));
              setImporting(false);
            })
          }
          onLeave={() => setImporting(false)}
        />
      )}
      {content && campaign && draft && (
        <Editor
          key={`${draft.id}/${draft.revision}`}
          draft={draft}
          content={content}
          campaign={campaign.name}
          tab={tab}
          onTab={setTab}
          onRecorded={setDraft}
          onReload={() => run(async () => setDraft(await api.readCharacter(draft.id)))}
          onLeave={() =>
            run(async () => {
              // First, so there's always a way out, even if the file can't be read anymore.
              setDraft(null);
              setCampaign(await api.currentCampaign());
            })
          }
        />
      )}
      {content && (
        <footer>
          <details>
            <summary>{t("About the game content")}</summary>
            <p lang="en">{content.title}</p>
            <Prose text={content.notice} />
          </details>
        </footer>
      )}
    </>
  );
}

function Start(props: {
  busy: boolean;
  recent: Recent[];
  onNew: (name: string) => void;
  onOpen: () => void;
  onRecent: (path: string) => void;
  onForget: (path: string) => void;
}) {
  const { busy, recent, onNew, onOpen } = props;
  const [name, setName] = useState("");
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (name.trim() !== "") onNew(name.trim());
  };
  return (
    <main className="start">
      <div className="choices">
        <h1>Dataslab</h1>
        <p>{t("Characters for Stars Without Number: Revised Edition. Each campaign is one file on your computer.")}</p>
        <div className="panel">
          <h2>{t("Open a campaign")}</h2>
          <button disabled={busy} onClick={onOpen}>
            {t("Open a file…")}
          </button>
          {recent.length > 0 && (
            <>
              <h3>{t("Recent campaigns")}</h3>
              <ul className="recent">
                {recent.map(({ name, path }) => (
                  <li key={path}>
                    <button className="campaign" disabled={busy} onClick={() => props.onRecent(path)}>
                      <strong>{name}</strong>
                      <span className="quiet">{path}</span>
                    </button>
                    <button
                      disabled={busy}
                      title={t("Take it off this list. The campaign stays.")}
                      aria-label={t("Take {name} off the list", { name })}
                      onClick={() => props.onForget(path)}
                    >
                      ×
                    </button>
                  </li>
                ))}
              </ul>
            </>
          )}
        </div>
        <form className="panel" onSubmit={submit}>
          <h2>{t("Start a campaign")}</h2>
          <div className="field">
            <label htmlFor="campaign-name">{t("Name of the campaign")}</label>
            <input id="campaign-name" value={name} onChange={(e) => setName(e.target.value)} autoComplete="off" />
          </div>
          <button className="main" disabled={busy || name.trim() === ""}>
            {t("Choose where to keep it…")}
          </button>
        </form>
      </div>
      <img className="slab" src={slab} width="640" height="640" alt="" />
    </main>
  );
}

function Characters(props: {
  campaign: OpenCampaign;
  busy: boolean;
  onAdd: () => void;
  onImport: () => void;
  onRename: (name: string) => void;
  onRead: (id: number) => void;
  onDelete: (line: CharacterLine) => void;
  onClose: () => void;
}) {
  const { campaign, busy } = props;
  const [deleting, setDeleting] = useState<number | null>(null);
  /** The new name, as it's typed. */
  const [renaming, setRenaming] = useState<string | null>(null);
  const rename = (e: FormEvent) => {
    e.preventDefault();
    if (renaming === null || renaming.trim() === "") return;
    setRenaming(null);
    props.onRename(renaming);
  };
  return (
    <main className="narrow">
      <header className="top">
        <div>
          <h1>{campaign.name}</h1>
          <p className="quiet">{campaign.path}</p>
        </div>
        <div className="row tools">
          {renaming === null && (
            <button disabled={busy} onClick={() => setRenaming(campaign.name)}>
              {t("Rename campaign")}
            </button>
          )}
          <button disabled={busy} onClick={props.onClose}>
            {t("Close campaign")}
          </button>
        </div>
      </header>
      {renaming !== null && (
        <form className="panel" onSubmit={rename}>
          <div className="field">
            <label htmlFor="new-name">{t("New name of the campaign")}</label>
            <input id="new-name" autoFocus value={renaming} onChange={(e) => setRenaming(e.target.value)} autoComplete="off" />
          </div>
          <p className="quiet">{t("The file keeps its name and place.")}</p>
          <div className="row">
            <button className="main" disabled={busy || renaming.trim() === ""}>
              {t("Rename it")}
            </button>
            <button type="button" onClick={() => setRenaming(null)}>
              {t("Cancel")}
            </button>
          </div>
        </form>
      )}
      {campaign.characters.length === 0 && <p>{t("No characters yet.")}</p>}
      <ul className="characters">
        {campaign.characters.map((line) => {
          const name = line.name.trim() || t("Unnamed character");
          return (
            <li key={line.id} className="panel">
              <div>
                <h2>{name}</h2>
                {line.problem !== null ? (
                  <p className="warning">{t("This character can't be read: {why}", { why: said(line.problem) })}</p>
                ) : (
                  <p className="quiet">
                    {listed(
                      [
                        t("Level {level}", { level: line.level }),
                        line.background && named(line.background),
                        line.class && t(CLASSES[line.class].name),
                      ].filter((part) => part !== null),
                    )}
                    {" · "}
                    {line.open === 0 ? t("Finished") : tn(line.open, "{n} step open", "{n} steps open")}
                  </p>
                )}
              </div>
              {deleting === line.id ? (
                <div className="row">
                  <button
                    className="danger"
                    disabled={busy}
                    onClick={() => {
                      setDeleting(null);
                      props.onDelete(line);
                    }}
                  >
                    {t("Delete for good")}
                  </button>
                  <button onClick={() => setDeleting(null)}>{t("Keep")}</button>
                </div>
              ) : (
                <div className="row">
                  {line.problem === null && (
                    <button disabled={busy} aria-label={t("Open {name}", { name })} onClick={() => props.onRead(line.id)}>
                      {t("Open")}
                    </button>
                  )}
                  <button disabled={busy} aria-label={t("Delete {name}", { name })} onClick={() => setDeleting(line.id)}>
                    {t("Delete")}
                  </button>
                </div>
              )}
            </li>
          );
        })}
      </ul>
      <div className="row">
        <button className="main" disabled={busy} onClick={props.onAdd}>
          {t("New character")}
        </button>
        <button disabled={busy} onClick={props.onImport}>
          {t("Import a character")}
        </button>
      </div>
    </main>
  );
}
