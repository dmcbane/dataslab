import { useEffect, useRef, useState } from "react";
import * as api from "./api";
import { Choice, type Group, NumberField, Prose, Trouble } from "./bits";
import { roll } from "./dice";
import { asEvent, type Draft, earlier, isFocus, isStarted, pointsLeft, withChoice, withFocus } from "./gains";
import { listed, said, t, tn } from "./lang";
import { ADVANCE_STEPS } from "./names";
import { Section } from "./Section";
import { isFailure } from "./saver";
import type { AdvanceStep } from "./types/AdvanceStep";
import type { Career } from "./types/Career";
import type { Content } from "./types/Content";
import type { Entry } from "./types/Entry";
import type { Event } from "./types/Event";
import type { Offer } from "./types/Offer";
import type { Pick } from "./types/Pick";
import type { Preview } from "./types/Preview";
import type { Sheet } from "./types/Sheet";

/** What to do once an unfinished level-up is thrown away. */
export type Leaving = (() => void) | null;

type Plan = { draft: Draft; preview: Preview };

export function Advancement(props: {
  id: number;
  career: Career;
  /** What isn't finished of the start. */
  open: string[];
  /** Whether it was taken over from a sheet. */
  imported: boolean;
  content: Content;
  leaving: Leaving;
  onStay: () => void;
  onRecord: (event: Event) => Promise<void>;
  onReload: () => void;
  /** Also with `null`, when there's nothing planned anymore. */
  onPlan: (sheet: Sheet | null, isStarted: boolean) => void;
}) {
  const { career } = props;
  const [plan, setPlan] = useState<Plan | null>(null);
  const [trouble, setTrouble] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const [undoing, setUndoing] = useState(false);
  /** What's wanted, which can be ahead of what's shown. */
  const latest = useRef<Draft | null>(null);

  const tell = useRef(props.onPlan);
  useEffect(() => {
    tell.current = props.onPlan;
  });
  // Gone with the tab. An answer that comes later finds nothing wanted anymore.
  useEffect(
    () => () => {
      latest.current = null;
      tell.current(null, false);
    },
    [],
  );

  const show = (plan: Plan | null) => {
    setPlan(plan);
    props.onPlan(plan?.preview.sheet ?? null, plan !== null && isStarted(plan.draft));
  };
  const put = async (draft: Draft) => {
    latest.current = draft;
    try {
      const preview = await api.previewEvent(props.id, asEvent(draft));
      if (latest.current === draft) show({ draft, preview });
    } catch (error) {
      if (latest.current !== draft) return;
      latest.current = plan?.draft ?? null;
      setTrouble(error);
    }
  };
  const drop = () => {
    latest.current = null;
    setTrouble(null);
    show(null);
  };
  const record = async (event: Event) => {
    setBusy(true);
    setTrouble(null);
    try {
      await props.onRecord(event);
    } catch (error) {
      setTrouble(error);
    } finally {
      setBusy(false);
    }
  };

  const finished = props.open.length === 0;
  const left = pointsLeft(career.points);
  const last = career.history.findLast((entry) => !entry.undone);
  const next = career.level + 1;
  return (
    <div className="levels">
      {trouble !== null && (
        <Trouble error={trouble}>
          {isFailure(trouble) && trouble.kind === "changed_elsewhere" && (
            <button onClick={props.onReload}>{t("Show the changed character")}</button>
          )}
          <button onClick={() => setTrouble(null)}>{t("Dismiss")}</button>
        </Trouble>
      )}
      {props.leaving && (
        <div className="trouble" role="alert">
          <span>{t("This isn't recorded yet.")}</span>
          <button onClick={props.onStay}>{t("Keep working on it")}</button>
          <button
            className="danger"
            onClick={() => {
              const go = props.leaving;
              drop();
              props.onStay();
              go?.();
            }}
          >
            {t("Throw it away")}
          </button>
        </div>
      )}
      {plan ? (
        <Planner
          plan={plan}
          career={career}
          content={props.content}
          busy={busy}
          change={(make) => void put({ ...(latest.current ?? plan.draft), ...make(latest.current ?? plan.draft) })}
          onCancel={drop}
          onRecord={() => void record(asEvent(latest.current ?? plan.draft))}
        />
      ) : (
        <section className="panel">
          <h2>{t("Level {level}", { level: career.level })}</h2>
          <p>
            {t("Level {next} takes {points} experience points in all.", { next, points: career.next_level_at })}
          </p>
          <PointsLeft left={left} />
          {!finished && <p className="warning">{t(
            props.imported
              ? "Complete the sheet first. Still open: {parts}."
              : "Finish level 1 first. Still open: {parts}.",
            { parts: listed(props.open) },
          )}</p>}
          <div className="row">
            <button
              className="main"
              disabled={!finished || busy}
              onClick={() => void put({ dice: Array.from({ length: next }, () => null), gains: [], accepted: {} })}
            >
              {t("Level up to {next}", { next })}
            </button>
            <button disabled={!finished || busy} onClick={() => void put({ dice: null, gains: [], accepted: {} })}>
              {t("Spend skill points")}
            </button>
            {last && !undoing && (
              <button disabled={busy} onClick={() => setUndoing(true)}>
                {t("Undo {what}", { what: said(last.title) })}
              </button>
            )}
          </div>
          {last && undoing && (
            <div className="row">
              <span>{t("Go back to before {what}? It stays in the history, but can't be brought back.", { what: said(last.title) })}</span>
              <button className="danger" disabled={busy} onClick={() => void record("undo")}>
                {t("Undo it")}
              </button>
              <button onClick={() => setUndoing(false)}>{t("Keep it")}</button>
            </div>
          )}
        </section>
      )}
      <History entries={career.history} />
    </div>
  );
}

function PointsLeft({ left }: { left: string[] }) {
  if (left.length === 0) return <p className="quiet">{t("No skill points to spend.")}</p>;
  return (
    <div>
      <p>{t("Skill points to spend:")}</p>
      <ul className="plain">
        {left.map((text) => (
          <li key={text}>{text}</li>
        ))}
      </ul>
    </div>
  );
}

type Change = (make: (draft: Draft) => Partial<Draft>) => void;
type Body = { plan: Plan; career: Career; content: Content; change: Change };

function Planner(props: Body & { busy: boolean; onCancel: () => void; onRecord: () => void }) {
  const { plan, change } = props;
  const { draft, preview } = plan;
  const title = draft.dice === null ? t("Training") : t("Level {level}", { level: preview.level });
  const [closed, setClosed] = useState<AdvanceStep[]>([]);
  return (
    <section aria-label={title} className="planner">
      <div className="steps">
        <h2 className="heading">{title}</h2>
        {preview.steps.map((report) => (
          <Section
            key={report.step}
            step={report.step}
            title={t(ADVANCE_STEPS[report.step])}
            report={report}
            open={!closed.includes(report.step)}
            onToggle={() =>
              setClosed(closed.includes(report.step) ? closed.filter((s) => s !== report.step) : [...closed, report.step])
            }
            onAllow={(key, reason) =>
              change(({ accepted }) => {
                const { [key]: _, ...others } = accepted;
                return { accepted: reason === null ? others : { ...others, [key]: reason } };
              })
            }
          >
            {report.step === "hit_points" && <HitPoints {...props} />}
            {report.step === "focus" && <Focus {...props} />}
            {report.step === "points" && <Spending {...props} />}
          </Section>
        ))}
        <div className="row finish">
          <button className="main" disabled={!preview.ready || props.busy} onClick={props.onRecord}>
            {draft.dice === null ? t("Record training") : t("Record level {level}", { level: preview.level })}
          </button>
          <button disabled={props.busy} onClick={props.onCancel}>
            {t("Cancel")}
          </button>
          <small>{t(preview.ready ? "It can be undone later." : "Something above is still open.")}</small>
        </div>
      </div>
    </section>
  );
}

function HitPoints({ plan, change }: Body) {
  const dice = plan.draft.dice ?? [];
  return (
    <>
      <p>
        {t(
          "All {n} hit dice are rolled again. The new total counts if it's higher than the one before. Otherwise that one rises by 1.",
          { n: dice.length },
        )}
      </p>
      <button className="start" onClick={() => change(({ dice }) => ({ dice: dice && roll(dice.length, 6) }))}>
        {t("Roll all {n}", { n: dice.length })}
      </button>
      <div className="dice">
        {dice.map((die, at) => (
          <NumberField
            key={at}
            label={t("Die {n}", { n: at + 1 })}
            value={die}
            onChange={(die) => change(({ dice }) => ({ dice: dice && dice.with(at, die) }))}
          />
        ))}
      </div>
    </>
  );
}

/** An offer is told by its English label. */
const offered = (offers: Offer[]) =>
  offers.map(({ label, cost, problem }) => {
    const what = cost > 0 ? listed([said(label), tn(cost, "{n} point", "{n} points")]) : said(label);
    return { value: label.english, label: problem ? `${what} – ${said(problem)}` : what };
  });

function Focus({ plan, career, content, change }: Body) {
  const { gains } = plan.draft;
  const at = gains.findIndex(isFocus);
  const what = gains[at]?.what;
  const chosen = what && "focus" in what ? what.focus : null;
  const offer = plan.preview.foci.find(
    ({ what }) => "focus" in what && what.focus.name === chosen?.name && what.focus.again === chosen.again,
  );
  const focus = content.foci.find((f) => f.name === chosen?.name);
  const had = chosen?.again ? undefined : career.sheet.foci.find((line) => line.name === chosen?.name);
  const level = Math.min((had?.level ?? 0) + 1, focus?.level.length ?? 1);
  return (
    <>
      <Choice
        label={t("Focus")}
        value={offer?.label.english ?? chosen?.name ?? null}
        options={offered(plan.preview.foci)}
        onChange={(label) => {
          const to = plan.preview.foci.find((offer) => offer.label.english === label)?.what;
          change(({ gains }) => ({ gains: withFocus(gains, to && "focus" in to ? to.focus : null) }));
        }}
      />
      {at !== -1 && <Slots slots={plan.preview.gains[at].slots} at={at} content={content} change={change} />}
      {focus && (
        <>
          <Prose text={focus.text} />
          <Prose text={`Level ${level}: ${focus.level[level - 1]?.text ?? ""}`} />
        </>
      )}
    </>
  );
}

/** Choices that come with something gained. */
function Slots({ slots, at, content, change }: { slots: Pick[]; at: number; content: Content; change: Change }) {
  return slots.map((slot) => {
    const text = content.techniques.find((t) => t.name === slot.chosen)?.text;
    return (
      <div className="slot" key={slot.key}>
        <Choice
          label={said(slot.label)}
          value={slot.chosen}
          options={slot.options}
          onChange={(choice) => change(({ gains }) => ({ gains: withChoice(gains, at, slot.key, choice) }))}
        />
        {text && <Prose text={text} />}
      </div>
    );
  });
}

function Spending({ plan, content, change }: Body) {
  const { draft, preview } = plan;
  const [wanted, setWanted] = useState<string | null>(null);
  const isDiscipline = (name: string) => content.techniques.some((t) => t.discipline === name);
  const of = (test: (what: Offer["what"]) => boolean) => offered(preview.offers.filter(({ what }) => test(what)));
  const groups: Group[] = [
    { group: t("Skills"), options: of((what) => "skill" in what && !isDiscipline(what.skill)) },
    { group: t("Psychic skills"), options: of((what) => "skill" in what && isDiscipline(what.skill)) },
    { group: t("Techniques"), options: of((what) => "technique" in what) },
    { group: t("Attributes"), options: of((what) => "attribute" in what) },
    { group: t("A focus from the GM"), options: offered(preview.foci) },
  ].filter(({ options }) => options.length > 0);
  const first = draft.gains.findIndex(isFocus);
  const hasFocusStep = preview.steps.some((step) => step.step === "focus");
  return (
    <>
      <PointsLeft left={pointsLeft(preview.points)} />
      {draft.gains.length > 0 && (
        <ol className="gains">
          {draft.gains.map((_, at) => {
            const { text, slots } = preview.gains[at];
            return (
              <li key={at}>
                <div className="row">
                  <span>{said(text)}</span>
                  {at > 0 && (
                    <button
                      className="small"
                      aria-label={t("Move {what} up", { what: said(text) })}
                      onClick={() => change(({ gains }) => ({ gains: earlier(gains, at) }))}
                    >
                      {t("Move up")}
                    </button>
                  )}
                  <button
                    className="small"
                    aria-label={t("Remove {name}", { name: said(text) })}
                    onClick={() => change(({ gains }) => ({ gains: gains.toSpliced(at, 1) }))}
                  >
                    {t("Remove")}
                  </button>
                </div>
                {/* The first focus has its choices in its own step. */}
                {!(hasFocusStep && at === first) && <Slots slots={slots} at={at} content={content} change={change} />}
              </li>
            );
          })}
        </ol>
      )}
      {draft.gains.length > 1 && (
        <p className="quiet">{t("They count in this order. A focus can lift a skill you buy before it further than your level allows.")}</p>
      )}
      <div className="row">
        <Choice label={t("Learn")} value={wanted} options={groups} onChange={setWanted} />
        <button
          disabled={wanted === null}
          onClick={() => {
            const offer = [...preview.offers, ...preview.foci].find((offer) => offer.label.english === wanted);
            if (offer) change(({ gains }) => ({ gains: [...gains, { what: offer.what, picks: {} }] }));
            setWanted(null);
          }}
        >
          {t("Add")}
        </button>
      </div>
    </>
  );
}

function History({ entries }: { entries: Entry[] }) {
  if (entries.length === 0) return null;
  return (
    <section className="panel history">
      <h2>{t("History")}</h2>
      <ol>
        {entries.toReversed().map((entry) => (
          <li key={entry.at} className={entry.undone ? "undone" : undefined}>
            <strong>{said(entry.title)}</strong>
            {entry.undone && <span className="quiet"> {t("Undone")}</span>}
            <ul>
              {entry.lines.map((line, at) => (
                <li key={at}>{said(line)}</li>
              ))}
              {entry.notes.map((note, at) => (
                <li key={`note ${at}`} className={note.accepted === null ? "warning" : "allowed"}>
                  {note.accepted === null
                    ? said(note.text)
                    : t("{rule}. Allowed by the GM: {reason}", { rule: said(note.text), reason: note.accepted })}
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ol>
    </section>
  );
}
