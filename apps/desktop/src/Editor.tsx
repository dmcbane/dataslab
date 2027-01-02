import { useEffect, useRef, useState } from "react";
import * as api from "./api";
import { Advancement, type Leaving } from "./Advancement";
import { Trouble } from "./bits";
import { CreationSteps } from "./CreationSteps";
import { Export } from "./Export";
import { t } from "./lang";
import { AREAS, STEPS } from "./names";
import { Play } from "./Play";
import { isFailure, Saver, type SaveState } from "./saver";
import { SheetView } from "./SheetView";
import { SnapshotAreas } from "./SnapshotAreas";
import type { Action } from "./types/Action";
import type { Content } from "./types/Content";
import type { Draft } from "./types/Draft";
import type { Event } from "./types/Event";
import type { Report } from "./types/Report";
import type { Saved } from "./types/Saved";
import type { Sheet } from "./types/Sheet";
import type { Start } from "./types/Start";
import type { Status } from "./types/Status";
import type { Step } from "./types/Step";

export type Tab = "creation" | "levels" | "play" | "export";

/** Where the character was left: at the table, or with levels once there are any. */
export const firstTab = ({ career, playing }: Draft): Tab => {
  if (playing?.log.some((past) => !past.undone)) return "play";
  return career.locked ? "levels" : "creation";
};

const isOpen = ({ status }: { status: Status }) => !["done", "optional", "allowed"].includes(status);

/** The parts of the start that still need something, by name. */
const openParts = (report: Report) =>
  "review" in report
    ? report.review.steps.filter(isOpen).map(({ step }) => t(STEPS[step]))
    : report.inspection.areas.filter(isOpen).map(({ step }) => t(AREAS[step]));

export function Editor(props: {
  draft: Draft;
  content: Content;
  campaign: string;
  tab: Tab;
  onTab: (tab: Tab) => void;
  /** After an event was recorded. */
  onRecorded: (draft: Draft) => void;
  onLeave: () => void;
  onReload: () => void;
}) {
  const { draft, content, tab } = props;
  const [career, setCareer] = useState(draft.career);
  const [playing, setPlaying] = useState(draft.playing);
  const { locked } = career;
  const gearLocked = playing?.tracks_gear ?? false;
  const [start, setStart] = useState(draft.start);
  const [report, setReport] = useState(draft.report);
  const [state, setState] = useState<SaveState>({ kind: "saved" });
  /** What was there before the last random choice. */
  const [before, setBefore] = useState<Start | null>(null);
  const [trouble, setTrouble] = useState<unknown>(null);
  /** The sheet of a level-up that isn't recorded yet. */
  const [planned, setPlanned] = useState<Sheet | null>(null);
  /** Whether throwing that level-up away would lose anything. */
  const started = useRef(false);
  const [leaving, setLeaving] = useState<Leaving>(null);
  const latest = useRef(draft.start);
  const [saver] = useState(
    () =>
      new Saver<Start, Saved>(
        draft.revision,
        (revision, start) => api.saveCharacter(draft.id, revision, start),
        {
          state: setState,
          saved: (answer) => {
            setReport(answer.report);
            setCareer(answer.career);
            setPlaying(answer.playing);
          },
        },
      ),
  );

  const put = (next: Start) => {
    latest.current = next;
    setStart(next);
    saver.change(next);
  };
  const change = (make: (start: Start) => Start) => {
    // Undoing would take this change back as well.
    setBefore(null);
    put(make(latest.current));
  };
  const chooseAtRandom = async (step: Step | null) => {
    setTrouble(null);
    const from = latest.current;
    // Sheets from elsewhere have nothing to choose.
    if (!("creation" in from)) return;
    try {
      const creation = await api.randomChoices(from.creation, step);
      // Whatever was chosen by hand in the meantime counts.
      if (latest.current !== from) return;
      setBefore(from);
      put({ creation });
    } catch (error) {
      setTrouble(error);
    }
  };
  const record = async (event: Event) => {
    // The event counts on what was changed before it.
    if (!(await saver.flush())) return;
    props.onRecorded(await api.recordEvent(draft.id, saver.revision, event));
  };
  /** What happens at the table doesn't begin anew, so nothing typed is lost. */
  const played = (now: Draft) => {
    setCareer(now.career);
    setPlaying(now.playing);
    return now.revision;
  };
  const play = (action: Action, reason: string | null) =>
    saver.act(async (revision) => {
      const answer = await api.play(draft.id, revision, action, reason);
      if ("against" in answer) return { revision: null, answer: answer.against };
      return { revision: played(answer.done), answer: null };
    });
  const undoPlay = () =>
    saver.act(async (revision) => ({ revision: played(await api.undoPlay(draft.id, revision)), answer: null }));
  /** Does it at once, or asks first if there's a level-up that would be lost. */
  const unlessStarted = (next: () => void) => {
    if (started.current) setLeaving(() => next);
    else next();
  };
  const leave = () =>
    unlessStarted(async () => {
      if (await saver.flush()) props.onLeave();
    });

  const show = (to: Tab) =>
    unlessStarted(async () => {
      // Levels are worked out from what's saved.
      if (to === "creation" || (await saver.flush())) props.onTab(to);
    });

  // The window stays open while there's something that can't be saved.
  useEffect(() => {
    const asking = api.beforeClosing(async () => {
      if (started.current) {
        setLeaving(() => () => void api.closeWindow().catch(setTrouble));
        return false;
      }
      return saver.flush();
    });
    asking.catch((error) => setState({ kind: "failed", error }));
    return () => void asking.then((stop) => stop());
  }, [saver]);

  const lost = state.kind === "failed" && isFailure(state.error) && state.error.kind !== "other" ? state.error.kind : null;
  const imported = "snapshot" in start;
  const name = ("snapshot" in start ? start.snapshot : start.creation).name.trim();
  return (
    <main className="editor">
      <header className="top">
        <div>
          <button className="link" onClick={leave}>
            ← {props.campaign}
          </button>
          <h1>{name || t(imported ? "Unnamed character" : "New character")}</h1>
        </div>
        {tab === "creation" && !locked && !gearLocked && !imported && (
          <div className="row tools">
            {before !== null && (
              <button
                onClick={() => {
                  setBefore(null);
                  put(before);
                }}
              >
                {t("Undo random choice")}
              </button>
            )}
            <button onClick={() => void chooseAtRandom(null)}>{t("Choose everything at random")}</button>
          </div>
        )}
        <p className="quiet saving" role="status">
          {{ saved: t("Saved"), saving: t("Saving…"), failed: t("Not saved") }[state.kind]}
        </p>
      </header>
      {state.kind === "failed" && (
        <Trouble error={state.error}>
          {lost === null && <button onClick={() => void saver.flush()}>{t("Try again")}</button>}
          {lost === "changed_elsewhere" && <button onClick={props.onReload}>{t("Show the changed character")}</button>}
          <button onClick={props.onLeave}>{t("Leave without saving")}</button>
        </Trouble>
      )}
      {trouble !== null && (
        <Trouble error={trouble}>
          <button onClick={() => setTrouble(null)}>{t("Dismiss")}</button>
        </Trouble>
      )}
      <nav className="tabs" aria-label={t("Parts of the character")}>
        {(["creation", "levels", "play", "export"] as const).map((to) => (
          <button key={to} aria-current={tab === to ? "page" : undefined} onClick={() => show(to)}>
            {
              {
                creation: t(imported ? "Imported sheet" : "Level 1"),
                levels: t("Levels and training"),
                play: t("Play"),
                export: t("Print or export"),
              }[to]
            }
          </button>
        ))}
      </nav>
      <div className="columns">
        {tab === "levels" ? (
          <Advancement
            id={draft.id}
            career={career}
            open={openParts(report)}
            imported={imported}
            content={content}
            leaving={leaving}
            onStay={() => setLeaving(null)}
            onRecord={record}
            onReload={props.onReload}
            onPlan={(sheet, isStarted) => {
              setPlanned(sheet);
              started.current = isStarted;
            }}
          />
        ) : tab === "play" ? (
          <Play
            playing={playing}
            open={openParts(report)}
            imported={imported}
            content={content}
            onPlay={play}
            onUndo={undoPlay}
            onRecord={record}
            onReload={props.onReload}
          />
        ) : tab === "export" ? (
          <Export id={draft.id} name={name} />
        ) : (
          <div className="steps">
            {locked && (
              <p className="notice">
                {t(
                  imported
                    ? "The numbers of the sheet are locked, as what came later builds on them. Undo that to change them. Name, goal and notes can change any time."
                    : "The choices of level 1 are locked, as what came later builds on them. Undo that to change them. Name and goal can change any time.",
                )}
              </p>
            )}
            {gearLocked && !locked && (
              <p className="notice">
                {t("Gear and credits are tracked under Play now, so what the character began with is locked. Undo what changed them there to change it here.")}
              </p>
            )}
            {"creation" in start && "review" in report && (
              <CreationSteps
                creation={start.creation}
                review={report.review}
                content={content}
                locked={locked}
                gearLocked={gearLocked}
                change={(make) =>
                  change((from) => ("creation" in from ? { creation: { ...from.creation, ...make(from.creation) } } : from))
                }
                onRandom={(step) => void chooseAtRandom(step)}
              />
            )}
            {"snapshot" in start && "inspection" in report && (
              <SnapshotAreas
                snapshot={start.snapshot}
                inspection={report.inspection}
                content={content}
                locked={locked}
                gearLocked={gearLocked}
                change={(make) =>
                  change((from) => ("snapshot" in from ? { snapshot: { ...from.snapshot, ...make(from.snapshot) } } : from))
                }
              />
            )}
          </div>
        )}
        <SheetView sheet={(tab === "levels" ? planned : null) ?? career.sheet} content={content} />
      </div>
    </main>
  );
}
