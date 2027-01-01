import { useEffect, useRef, useState } from "react";
import * as api from "./api";
import { Advancement, type Leaving } from "./Advancement";
import { Trouble } from "./bits";
import { STEPS } from "./names";
import { isFailure, Saver, type SaveState } from "./saver";
import { Section } from "./Section";
import { SheetView } from "./SheetView";
import { type Change, StepBody } from "./steps";
import type { Content } from "./types/Content";
import type { Creation } from "./types/Creation";
import type { Draft } from "./types/Draft";
import type { Event } from "./types/Event";
import type { Saved } from "./types/Saved";
import type { Sheet } from "./types/Sheet";
import type { Step } from "./types/Step";

export type Tab = "creation" | "levels";

/** Levels first, once there are any. */
export const firstTab = ({ career }: Draft): Tab => (career.locked ? "levels" : "creation");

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
  const { locked } = career;
  const [creation, setCreation] = useState(draft.creation);
  const [review, setReview] = useState(draft.review);
  const [state, setState] = useState<SaveState>({ kind: "saved" });
  const [open, setOpen] = useState<Step | null>(
    () => draft.review.steps.find((s) => s.status !== "done" && s.status !== "optional")?.step ?? null,
  );
  /** What was there before the last random choice. */
  const [before, setBefore] = useState<Creation | null>(null);
  const [trouble, setTrouble] = useState<unknown>(null);
  /** The sheet of a level-up that isn't recorded yet. */
  const [planned, setPlanned] = useState<Sheet | null>(null);
  /** Whether throwing that level-up away would lose anything. */
  const started = useRef(false);
  const [leaving, setLeaving] = useState<Leaving>(null);
  const latest = useRef(draft.creation);
  const [saver] = useState(
    () =>
      new Saver<Creation, Saved>(
        draft.revision,
        (revision, creation) => api.saveCharacter(draft.id, revision, creation),
        {
          state: setState,
          saved: (answer) => {
            setReview(answer.review);
            setCareer(answer.career);
          },
        },
      ),
  );

  const put = (next: Creation) => {
    latest.current = next;
    setCreation(next);
    saver.change(next);
  };
  const change: Change = (make) => {
    // Undoing would take this change back as well.
    setBefore(null);
    put({ ...latest.current, ...make(latest.current) });
  };
  const chooseAtRandom = async (step: Step | null) => {
    setTrouble(null);
    try {
      const from = latest.current;
      const made = await api.randomChoices(from, step);
      // Whatever was chosen by hand in the meantime counts.
      if (latest.current !== from) return;
      setBefore(from);
      put(made);
    } catch (error) {
      setTrouble(error);
    }
  };
  const record = async (event: Event) => {
    // The event counts on what was changed before it.
    if (!(await saver.flush())) return;
    props.onRecorded(await api.recordEvent(draft.id, saver.revision, event));
  };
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
  return (
    <main className="editor">
      <header className="top">
        <div>
          <button className="link" onClick={leave}>
            ← {props.campaign}
          </button>
          <h1>{creation.name.trim() || "New character"}</h1>
        </div>
        {tab === "creation" && !locked && (
          <div className="row tools">
            {before !== null && (
              <button
                onClick={() => {
                  setBefore(null);
                  put(before);
                }}
              >
                Undo random choice
              </button>
            )}
            <button onClick={() => void chooseAtRandom(null)}>Choose everything at random</button>
          </div>
        )}
        <p className="quiet saving" role="status">
          {{ saved: "Saved", saving: "Saving…", failed: "Not saved" }[state.kind]}
        </p>
      </header>
      {state.kind === "failed" && (
        <Trouble error={state.error}>
          {lost === null && <button onClick={() => void saver.flush()}>Try again</button>}
          {lost === "changed_elsewhere" && <button onClick={props.onReload}>Show the changed character</button>}
          <button onClick={props.onLeave}>Leave without saving</button>
        </Trouble>
      )}
      {trouble !== null && (
        <Trouble error={trouble}>
          <button onClick={() => setTrouble(null)}>Dismiss</button>
        </Trouble>
      )}
      <nav className="tabs" aria-label="Parts of the character">
        {(["creation", "levels"] as const).map((to) => (
          <button key={to} aria-current={tab === to ? "page" : undefined} onClick={() => show(to)}>
            {to === "creation" ? "Level 1" : "Levels and training"}
          </button>
        ))}
      </nav>
      <div className="columns">
        {tab === "levels" ? (
          <Advancement
            id={draft.id}
            career={career}
            open={review.steps.filter((s) => !["done", "optional", "allowed"].includes(s.status)).map((s) => STEPS[s.step])}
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
        ) : (
          <div className="steps">
            {locked && (
              <p className="notice">
                The choices of level 1 are locked, as what came later builds on them. Undo that to change them. Name and goal
                can change any time.
              </p>
            )}
            {review.steps.map((report, at) => (
              <Section
                key={report.step}
                step={report.step}
                title={`${at + 1}. ${STEPS[report.step]}`}
                report={report}
                open={open === report.step}
                locked={locked && report.step !== "identity"}
                onToggle={() => setOpen(open === report.step ? null : report.step)}
                onAllow={(key, reason) =>
                  change(({ accepted }) => {
                    const { [key]: _, ...others } = accepted;
                    return { accepted: reason === null ? others : { ...others, [key]: reason } };
                  })
                }
              >
                {!locked && (report.step !== "powers" || review.slots.some((slot) => slot.step === "powers")) && (
                  <button
                    className="random"
                    aria-label={`Choose at random: ${STEPS[report.step]}`}
                    onClick={() => void chooseAtRandom(report.step)}
                  >
                    Choose at random
                  </button>
                )}
                <StepBody step={report.step} creation={creation} review={review} content={content} change={change} />
              </Section>
            ))}
          </div>
        )}
        <SheetView sheet={(tab === "levels" ? planned : null) ?? (locked ? career.sheet : review.sheet)} content={content} />
      </div>
    </main>
  );
}
