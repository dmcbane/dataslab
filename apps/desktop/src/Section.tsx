import { type ReactNode, useState } from "react";
import { StatusIcon } from "./bits";
import { STATUS } from "./names";
import type { Note } from "./types/Note";
import type { StepReport } from "./types/StepReport";

type Allow = (key: string, reason: string | null) => void;
type Report = Omit<StepReport, "step">;

/** The most important reason for the status, in words. */
function reason({ status, notes }: Report) {
  const first = notes.find((note) => note.key === null || note.accepted === null) ?? notes[0];
  if (status === "allowed") return notes.find((note) => note.accepted !== null)?.accepted ?? "";
  if (status === "breaks_rule") return notes.find((note) => note.key !== null && note.accepted === null)?.text ?? "";
  return first?.text ?? "";
}

/** A step with its status, which stays visible when it's closed. */
export function Section(props: {
  /** Names it in the page. */
  step: string;
  title: string;
  report: Report;
  open: boolean;
  onToggle: () => void;
  /** Nothing in it can be changed. */
  locked?: boolean;
  /** Needed where rules can be broken. */
  onAllow?: Allow;
  children: ReactNode;
}) {
  const { report, open } = props;
  const body = `step-${props.step}`;
  return (
    <section className={open ? "step open" : "step"} data-step={props.step} data-status={report.status}>
      <h2>
        <button aria-expanded={open} aria-controls={body} onClick={props.onToggle}>
          <StatusIcon status={report.status} />
          <span className="title">{props.title}</span>
          <span className={`status ${report.status}`}>{STATUS[report.status]}</span>
          <span className="reason">{reason(report)}</span>
        </button>
      </h2>
      <fieldset id={body} className="body" hidden={!open} disabled={props.locked}>
        {open && props.children}
        {open && report.notes.length > 0 && (
          <ul className="notes">
            {report.notes.map((note, at) => (
              <NoteLine key={`${at}/${note.key ?? note.text}`} note={note} onAllow={props.onAllow} />
            ))}
          </ul>
        )}
      </fieldset>
    </section>
  );
}

function NoteLine({ note, onAllow }: { note: Note; onAllow?: Allow }) {
  const [why, setWhy] = useState("");
  const { key } = note;
  if (key === null || !onAllow) return <li>{note.text}</li>;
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
