import { type ReactNode, useEffect, useRef, useState } from "react";
import * as api from "./api";
import { StatusIcon, Trouble } from "./bits";
import { STATUS, STEPS } from "./names";
import { isFailure, Saver, type SaveState } from "./saver";
import { SheetView } from "./SheetView";
import { type Change, StepBody } from "./steps";
import type { Content } from "./types/Content";
import type { Creation } from "./types/Creation";
import type { Draft } from "./types/Draft";
import type { Note } from "./types/Note";
import type { Saved } from "./types/Saved";
import type { Step } from "./types/Step";
import type { StepReport } from "./types/StepReport";

export function Editor(props: {
  draft: Draft;
  content: Content;
  campaign: string;
  onLeave: () => void;
  onReload: () => void;
}) {
  const { draft, content } = props;
  const [creation, setCreation] = useState(draft.creation);
  const [review, setReview] = useState(draft.review);
  const [state, setState] = useState<SaveState>({ kind: "saved" });
  const [open, setOpen] = useState<Step | null>(
    () => draft.review.steps.find((s) => s.status !== "done" && s.status !== "optional")?.step ?? null,
  );
  const latest = useRef(draft.creation);
  const [saver] = useState(
    () =>
      new Saver<Creation, Saved>(
        draft.revision,
        (revision, creation) => api.saveCharacter(draft.id, revision, creation),
        { state: setState, saved: (answer) => setReview(answer.review) },
      ),
  );

  const change: Change = (make) => {
    latest.current = { ...latest.current, ...make(latest.current) };
    setCreation(latest.current);
    saver.change(latest.current);
  };
  const leave = async () => {
    if (await saver.flush()) props.onLeave();
  };

  // The window stays open while there's something that can't be saved.
  useEffect(() => {
    const asking = api.beforeClosing(() => saver.flush());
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
        <p className="quiet" role="status">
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
      <div className="columns">
        <div className="steps">
          {review.steps.map((report, at) => (
            <Section
              key={report.step}
              number={at + 1}
              report={report}
              open={open === report.step}
              onToggle={() => setOpen(open === report.step ? null : report.step)}
              onAllow={(key, reason) =>
                change(({ accepted }) => {
                  const { [key]: _, ...others } = accepted;
                  return { accepted: reason === null ? others : { ...others, [key]: reason } };
                })
              }
            >
              <StepBody step={report.step} creation={creation} review={review} content={content} change={change} />
            </Section>
          ))}
        </div>
        <SheetView sheet={review.sheet} content={content} />
      </div>
    </main>
  );
}

/** The most important reason for the status, in words. */
function reason({ status, notes }: StepReport) {
  const first = notes.find((note) => note.key === null || note.accepted === null) ?? notes[0];
  if (status === "allowed") return notes.find((note) => note.accepted !== null)?.accepted ?? "";
  if (status === "breaks_rule") return notes.find((note) => note.key !== null && note.accepted === null)?.text ?? "";
  return first?.text ?? "";
}

function Section(props: {
  number: number;
  report: StepReport;
  open: boolean;
  onToggle: () => void;
  onAllow: (key: string, reason: string | null) => void;
  children: ReactNode;
}) {
  const { report, open } = props;
  const body = `step-${report.step}`;
  return (
    <section className={open ? "step open" : "step"} data-step={report.step} data-status={report.status}>
      <h2>
        <button aria-expanded={open} aria-controls={body} onClick={props.onToggle}>
          <StatusIcon status={report.status} />
          <span className="title">
            {props.number}. {STEPS[report.step]}
          </span>
          <span className={`status ${report.status}`}>{STATUS[report.status]}</span>
          <span className="reason">{reason(report)}</span>
        </button>
      </h2>
      <div id={body} className="body" hidden={!open}>
        {open && props.children}
        {open && report.notes.length > 0 && (
          <ul className="notes">
            {report.notes.map((note, at) => (
              <NoteLine key={`${at}/${note.key ?? note.text}`} note={note} onAllow={props.onAllow} />
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}

function NoteLine({ note, onAllow }: { note: Note; onAllow: (key: string, reason: string | null) => void }) {
  const [why, setWhy] = useState("");
  const { key } = note;
  if (key === null) return <li>{note.text}</li>;
  if (note.accepted !== null) {
    return (
      <li>
        {note.text}. Allowed by the GM: {note.accepted}{" "}
        <button className="small" onClick={() => onAllow(key, null)}>
          Withdraw
        </button>
      </li>
    );
  }
  return (
    <li className="warning">
      {note.text}
      <form
        className="row"
        onSubmit={(e) => {
          e.preventDefault();
          if (why.trim() !== "") onAllow(key, why.trim());
        }}
      >
        <div className="field">
          <label htmlFor={`why-${key}`}>The GM allows it because</label>
          <input id={`why-${key}`} value={why} onChange={(e) => setWhy(e.target.value)} autoComplete="off" />
        </div>
        <button disabled={why.trim() === ""}>Allow</button>
      </form>
    </li>
  );
}
