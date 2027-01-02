import { useEffect, useRef, useState } from "react";
import * as api from "./api";
import { StatusIcon, Trouble } from "./bits";
import type { Leaving } from "./Advancement";
import { rich, said, sentences, t, tn } from "./lang";
import { STATUS, STEPS } from "./names";
import { SheetView } from "./SheetView";
import { SnapshotAreas } from "./SnapshotAreas";
import type { Checked } from "./types/Checked";
import type { Claim } from "./types/Claim";
import type { Content } from "./types/Content";
import type { Difference } from "./types/Difference";
import type { LeftOut } from "./types/LeftOut";
import type { Review } from "./types/Review";
import type { Start } from "./types/Start";

/** What was read, as it's corrected, and what the rules make of it. */
type Found = { start: Start; checked: Checked; claims: Claim[]; leftOut: LeftOut[] };

/** Reads a character made elsewhere. Nothing is kept of it until it's added. */
export function ImportScreen(props: {
  content: Content;
  campaign: string;
  busy: boolean;
  onAdd: (start: Start) => void;
  onLeave: () => void;
}) {
  const { content } = props;
  const [found, setFound] = useState<Found | null>(null);
  const [trouble, setTrouble] = useState<unknown>(null);
  const [reading, setReading] = useState(false);
  const [link, setLink] = useState("");
  /** What's wanted, which can be ahead of what's been checked. */
  const latest = useRef<Start | null>(null);
  /** Whether leaving would lose what was read. */
  const unadded = useRef(false);
  const [leaving, setLeaving] = useState<Leaving>(null);
  const isRead = found !== null;
  useEffect(() => {
    window.scrollTo(0, 0);
  }, [isRead]);
  useEffect(() => {
    const asking = api.beforeClosing(async () => {
      if (!unadded.current) return true;
      setLeaving(() => () => {
        api.closeWindow().catch((error) => {
          // It's still here, so it can still be lost.
          unadded.current = true;
          setTrouble(error);
        });
      });
      return false;
    });
    asking.catch(setTrouble);
    return () => void asking.then((stop) => stop());
  }, []);
  const leave = () => {
    if (unadded.current) setLeaving(() => props.onLeave);
    else props.onLeave();
  };

  const read = async (from: () => Promise<Awaited<ReturnType<typeof api.readSheet>> | null>) => {
    setReading(true);
    setTrouble(null);
    try {
      const made = await from();
      if (made === null) return;
      const { start, claims, left_out } = made;
      const checked = await api.checkImport(start, claims);
      latest.current = start;
      setFound({ start, checked, claims, leftOut: left_out });
      unadded.current = true;
    } catch (error) {
      setTrouble(error);
    } finally {
      setReading(false);
    }
  };
  const correct = async (start: Start) => {
    if (found === null) return;
    latest.current = start;
    // The fields follow at once, and what the rules say when it's there.
    setFound((found) => found && { ...found, start });
    try {
      const checked = await api.checkImport(start, found.claims);
      if (latest.current === start) setFound((found) => found && { ...found, checked });
    } catch (error) {
      setTrouble(error);
    }
  };

  const troubled = trouble !== null && (
    <Trouble error={trouble}>
      <button onClick={() => setTrouble(null)}>{t("Dismiss")}</button>
    </Trouble>
  );
  if (found === null) {
    return (
      <main className="narrow">
        <header className="top">
          <div>
            <button className="link" onClick={props.onLeave}>
              ← {props.campaign}
            </button>
            <h1>{t("Import a character")}</h1>
          </div>
        </header>
        {troubled}
        <section className="panel">
          <h2>{t("From a PDF")}</h2>
          <p>
            {t("Sheets saved by swncharactercreator.com or SWN Freebooter, or the official form filled in on a computer. Scans and pictures can't be read.")}
          </p>
          <button
            className="main"
            disabled={reading}
            onClick={() =>
              void read(async () => {
                const path = await api.askForSheet();
                return path === null ? null : api.readSheet(path);
              })
            }
          >
            {t("Choose a PDF…")}
          </button>
        </section>
        <form
          className="panel"
          onSubmit={(e) => {
            e.preventDefault();
            void read(() => api.readLink(link));
          }}
        >
          <h2>{t("From a share link")}</h2>
          <p>
            {t("A link to a character on swncharactercreator.com holds every choice, so the steps of level 1 can still be changed here. Nothing is sent to the site.")}
          </p>
          <div className="field wide">
            <label htmlFor="share-link">{t("Share link")}</label>
            <input id="share-link" value={link} onChange={(e) => setLink(e.target.value)} autoComplete="off" />
          </div>
          <button disabled={reading || link.trim() === ""}>{t("Read the link")}</button>
        </form>
        <p className="quiet">{t("You'll see what was found before anything is added to the campaign.")}</p>
      </main>
    );
  }

  const { start, checked, leftOut } = found;
  const { report } = checked;
  const snapshot = "snapshot" in start ? start.snapshot : null;
  const name = ("snapshot" in start ? start.snapshot : start.creation).name.trim();
  const steps = "review" in report ? report.review.steps : report.inspection.areas;
  const open = steps.filter(({ status }) => !["done", "optional", "allowed"].includes(status)).length;
  return (
    <main>
      <header className="top">
        <div>
          <button className="link" onClick={leave}>
            ← {props.campaign}
          </button>
          <h1>{name || t("Unnamed character")}</h1>
          <p>{t("This isn't in the campaign yet.")}</p>
        </div>
        <div className="row tools">
          <button
            onClick={() => {
              unadded.current = false;
              setLeaving(null);
              setFound(null);
            }}
          >
            {t("Read another one")}
          </button>
          <button className="main" disabled={props.busy} onClick={() => props.onAdd(latest.current ?? start)}>
            {t("Add to the campaign")}
          </button>
        </div>
      </header>
      {leaving && (
        <div className="trouble" role="alert">
          <span>{t("This character isn't in the campaign yet. If you leave now, it's gone, with everything you corrected.")}</span>
          {/* With the focus, it's also seen from further down the page. */}
          <button autoFocus onClick={() => setLeaving(null)}>
            {t("Stay here")}
          </button>
          <button
            className="danger"
            onClick={() => {
              unadded.current = false;
              setLeaving(null);
              leaving();
            }}
          >
            {t("Leave without adding it")}
          </button>
        </div>
      )}
      {troubled}
      <div className="columns">
        <div className="levels">
          <section className="panel found">
            <h2>{t("What was found")}</h2>
            <p>
              {open === 0
                ? t("Everything that's needed is there.")
                : snapshot
                  ? tn(
                      open,
                      "{n} part is still open. You can complete it now, or once the character is added.",
                      "{n} parts are still open. You can complete them now, or once the character is added.",
                    )
                  : tn(
                      open,
                      "{n} part is still open. You can complete it once the character is added.",
                      "{n} parts are still open. You can complete them once the character is added.",
                    )}
            </p>
            <Differences differences={checked.differences} claims={found.claims.length} />
            <NotTakenOver leftOut={leftOut} />
          </section>
          {"review" in report ? (
            <StepList review={report.review} />
          ) : (
            snapshot && (
              <div className="steps">
                <SnapshotAreas
                  snapshot={snapshot}
                  inspection={report.inspection}
                  content={content}
                  locked={false}
                  gearLocked={false}
                  change={(make) => {
                    const now = latest.current;
                    if (now && "snapshot" in now) void correct({ snapshot: { ...now.snapshot, ...make(now.snapshot) } });
                  }}
                />
              </div>
            )
          )}
        </div>
        <SheetView sheet={checked.career.sheet} content={content} />
      </div>
    </main>
  );
}

function Differences({ differences, claims }: { differences: Difference[]; claims: number }) {
  if (claims === 0) return null;
  if (differences.length === 0) return <p>{t("The numbers of the sheet are the same as by the rules.")}</p>;
  return (
    <div>
      <h3>{t("Different by the rules")}</h3>
      <p>{t("These numbers follow from others, so Dataslab works them out itself. The sheet says something else:")}</p>
      <ul className="plain">
        {differences.map(({ what, sheet, here, why }) => (
          <li key={what.english}>
            {rich("{what}: {sheet} on the sheet, {here} here", {
              what: <strong>{said(what)}</strong>,
              sheet,
              here: here ?? t("unknown"),
            })}
            {why.english && <span className="quiet"> ({said(why)})</span>}
          </li>
        ))}
      </ul>
    </div>
  );
}

function NotTakenOver({ leftOut }: { leftOut: LeftOut[] }) {
  if (leftOut.length === 0) return <p>{t("Everything was taken over.")}</p>;
  return (
    <div>
      <h3>{t("Not taken over")}</h3>
      <p>{t("This wasn't understood, or has no place in Dataslab. It's gone once the character is added:")}</p>
      <ul className="plain">
        {leftOut.map(({ label, text }, at) => (
          <li key={at}>
            <strong>{said(label)}</strong>: {said(text)}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** The steps can be changed once the character is added. */
function StepList({ review }: { review: Review }) {
  return (
    <ul className="steps list">
      {review.steps.map(({ step, status, notes }) => (
        <li key={step} data-step={step} data-status={status}>
          <StatusIcon status={status} />
          <span className="title">{t(STEPS[step])}</span>
          <span className={`status ${status}`}>{t(STATUS[status])}</span>
          <span className="reason">{sentences(notes.map((note) => said(note.text)))}</span>
        </li>
      ))}
    </ul>
  );
}
