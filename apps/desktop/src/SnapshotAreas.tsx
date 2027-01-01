import { type ReactNode, useId, useState } from "react";
import { Choice, type Group, NumberField, Prose } from "./bits";
import { pointFields, skillOf, without } from "./known";
import { AREAS, ATTRIBUTES, CLASSES } from "./names";
import { Section } from "./Section";
import type { Area } from "./types/Area";
import type { ClassChoice } from "./types/ClassChoice";
import type { Content } from "./types/Content";
import type { Inspection } from "./types/Inspection";
import type { Snapshot } from "./types/Snapshot";
import type { Status } from "./types/Status";

export type SnapshotChange = (make: (snapshot: Snapshot) => Partial<Snapshot>) => void;

type Props = { snapshot: Snapshot; inspection: Inspection; content: Content; change: SnapshotChange };

const isOpen = (status: Status) => status !== "done" && status !== "optional" && status !== "allowed";

/** A character taken over from a sheet, to correct and to complete. */
export function SnapshotAreas(props: Props & { locked: boolean; gearLocked: boolean }) {
  const { inspection, locked, gearLocked } = props;
  const [open, setOpen] = useState<Area | null>(
    () => inspection.areas.find(({ status }) => isOpen(status))?.step ?? null,
  );
  return inspection.areas.map((report) => (
    <Section
      key={report.step}
      step={report.step}
      title={AREAS[report.step]}
      report={report}
      open={open === report.step}
      // Its name, goal and notes can change any time, so it locks the rest by itself.
      locked={(locked && report.step !== "identity") || (gearLocked && report.step === "equipment")}
      onToggle={() => setOpen(open === report.step ? null : report.step)}
    >
      <AreaBody area={report.step} {...props} />
    </Section>
  ));
}

function AreaBody({ area, ...props }: Props & { area: Area; locked: boolean }) {
  switch (area) {
    case "identity":
      return <Identity {...props} />;
    case "attributes":
      return <Attributes {...props} />;
    case "skills":
      return <Skills {...props} />;
    case "foci":
      return <Foci {...props} />;
    case "powers":
      return <Powers {...props} />;
    case "hit_points":
      return (
        <NumberField
          label="Maximum hit points"
          value={props.snapshot.hit_points}
          max={9999}
          onChange={(hit_points) => props.change(() => ({ hit_points }))}
        />
      );
    case "equipment":
      return <Equipment {...props} />;
  }
}

function TextField(props: { label: string; value: string; lines?: number; onChange: (value: string) => void }) {
  const id = useId();
  const { label, value, lines, onChange } = props;
  return (
    <div className="field wide">
      <label htmlFor={id}>{label}</label>
      {lines ? (
        <textarea id={id} value={value} rows={lines} onChange={(e) => onChange(e.target.value)} />
      ) : (
        <input id={id} value={value} autoComplete="off" onChange={(e) => onChange(e.target.value)} />
      )}
    </div>
  );
}

/** Something on the sheet, with a way to take it off. */
function Line({ name, onRemove, children }: { name: string; onRemove: () => void; children: ReactNode }) {
  return (
    <div className="row">
      {children}
      <button className="small" aria-label={`Remove ${name}`} onClick={onRemove}>
        Remove
      </button>
    </div>
  );
}

function Adder(props: { label: string; options: (string | Group)[]; onAdd: (name: string) => void }) {
  const [wanted, setWanted] = useState<string | null>(null);
  return (
    <div className="row">
      <Choice label={props.label} value={wanted} options={props.options} onChange={setWanted} />
      <button
        disabled={wanted === null}
        aria-label={`Add to the sheet: ${props.label}`}
        onClick={() => {
          if (wanted === null) return;
          props.onAdd(wanted);
          setWanted(null);
        }}
      >
        Add
      </button>
    </div>
  );
}

function Identity({ snapshot, content, change, locked }: Props & { locked: boolean }) {
  return (
    <>
      <TextField label="Name" value={snapshot.name} onChange={(name) => change(() => ({ name }))} />
      <fieldset className="plain" disabled={locked}>
        <Choice
          label="Class"
          value={snapshot.class}
          options={(Object.keys(CLASSES) as ClassChoice[]).map((value) => ({ value, label: CLASSES[value].name }))}
          onChange={(to) => change(() => ({ class: to as ClassChoice | null }))}
        />
        <NumberField
          label="Level"
          value={snapshot.level || null}
          onChange={(level) => change(() => ({ level: level ?? 0 }))}
        />
        <Choice
          label="Background"
          value={snapshot.background}
          options={content.backgrounds.map((b) => b.name)}
          empty="None"
          onChange={(background) => change(() => ({ background }))}
        />
      </fieldset>
      <TextField label="Goal" value={snapshot.goal} onChange={(goal) => change(() => ({ goal }))} />
      <TextField label="Notes" value={snapshot.notes} lines={6} onChange={(notes) => change(() => ({ notes }))} />
    </>
  );
}

function Attributes({ snapshot, change }: Props) {
  return (
    <>
      <div className="scores">
        {ATTRIBUTES.map((attribute, at) => (
          <NumberField
            key={attribute}
            label={attribute}
            value={snapshot.scores[at]}
            onChange={(score) => change(({ scores }) => ({ scores: scores.with(at, score) as Snapshot["scores"] }))}
          />
        ))}
      </div>
      <p className="quiet">
        These are the scores as they are now. Each time one is raised with skill points costs more than the time before, so the
        next price depends on how often that was done. Scores raised by other means don't count.
      </p>
      <NumberField
        label="Times a score was raised with skill points"
        value={snapshot.boosts}
        onChange={(boosts) => change(() => ({ boosts }))}
      />
    </>
  );
}

/** The levels of some of the skills. */
function Levels({ names, snapshot, change }: { names: string[]; snapshot: Snapshot; change: SnapshotChange }) {
  return names.map((name) => (
    <Line key={name} name={name} onRemove={() => change(({ skills }) => ({ skills: without(skills, name) }))}>
      <NumberField
        label={name}
        value={snapshot.skills[name] ?? null}
        onChange={(level) => level !== null && change(({ skills }) => ({ skills: { ...skills, [name]: level } }))}
      />
    </Line>
  ));
}

const disciplinesOf = (content: Content) => [...new Set<string>(content.techniques.map((t) => t.discipline))];

function Skills({ snapshot, inspection, content, change }: Props) {
  const disciplines = disciplinesOf(content);
  const left = pointFields(snapshot, inspection.choices);
  return (
    <>
      <div className="levels-known">
        <Levels
          names={Object.keys(snapshot.skills).filter((name) => !disciplines.includes(name))}
          snapshot={snapshot}
          change={change}
        />
      </div>
      <Adder
        label="Another skill"
        options={content.skills.map((s) => s.name).filter((name) => !(name in snapshot.skills) && !disciplines.includes(name))}
        onAdd={(name) => change(({ skills }) => ({ skills: { ...skills, [name]: 0 } }))}
      />
      <h3>Skill points left to spend</h3>
      {left.map((field) => (
        <NumberField
          key={field.label}
          label={field.label}
          value={field.value}
          max={9999}
          onChange={(value) => value !== null && change(() => ({ unspent: field.with(value) }))}
        />
      ))}
      {snapshot.unspent === null && (
        <button className="start" onClick={() => change(() => ({ unspent: left[0].with(0) }))}>
          None are left
        </button>
      )}
    </>
  );
}

function Foci({ snapshot, inspection, content, change }: Props) {
  const set = (at: number, to: Partial<Snapshot["foci"][number]>) =>
    change(({ foci }) => ({ foci: foci.with(at, { ...foci[at], ...to }) }));
  return (
    <>
      {snapshot.foci.map((known, at) => {
        const focus = content.foci.find((f) => f.name === known.name);
        const choices = inspection.choices[at] ?? [];
        return (
          <div className="known" key={`${at}/${known.name}`}>
            <Line name={known.name} onRemove={() => change(({ foci }) => ({ foci: foci.toSpliced(at, 1) }))}>
              <NumberField
                label={`${known.name}, level`}
                value={known.level}
                onChange={(level) => level !== null && set(at, { level })}
              />
              {choices.length > 0 && (
                <Choice
                  label={`${known.name}: for which skill`}
                  value={skillOf(known, choices)}
                  options={choices}
                  onChange={(skill) => set(at, { skill })}
                />
              )}
            </Line>
            {focus && <Prose text={focus.text} />}
          </div>
        );
      })}
      <Adder
        label="Another focus"
        options={content.foci.map((f) => f.name)}
        onAdd={(name) => change(({ foci }) => ({ foci: [...foci, { name, level: 1, skill: null }] }))}
      />
    </>
  );
}

function Powers({ snapshot, content, change }: Props) {
  const disciplines = disciplinesOf(content);
  return (
    <>
      <div className="levels-known">
        <Levels names={Object.keys(snapshot.skills).filter((name) => disciplines.includes(name))} snapshot={snapshot} change={change} />
      </div>
      <Adder
        label="Another psychic skill"
        options={disciplines.filter((name) => !(name in snapshot.skills))}
        onAdd={(name) => change(({ skills }) => ({ skills: { ...skills, [name]: 0 } }))}
      />
      <h3>Techniques</h3>
      <p className="quiet">The core technique comes with its skill, and needn't be listed.</p>
      {snapshot.techniques.map((name, at) => (
        <Line
          key={`${at}/${name}`}
          name={name}
          onRemove={() => change(({ techniques }) => ({ techniques: techniques.toSpliced(at, 1) }))}
        >
          <span>{name}</span>
        </Line>
      ))}
      <Adder
        label="Another technique"
        options={disciplines.map((group) => ({
          group,
          options: content.techniques
            .filter((t) => t.discipline === group && !snapshot.techniques.includes(t.name))
            .map((t) => ({ value: t.name, label: `${t.name}, ${group}-${t.level}` })),
        }))}
        onAdd={(name) => change(({ techniques }) => ({ techniques: [...techniques, name] }))}
      />
    </>
  );
}

function Equipment({ snapshot, content, change }: Props) {
  const [other, setOther] = useState("");
  const add = (name: string) =>
    change(({ items }) => {
      const at = items.findIndex((item) => item.name === name && item.called === null);
      if (at === -1) return { items: [...items, { name, called: null, count: 1, place: null }] };
      return { items: items.with(at, { ...items[at], count: items[at].count + 1 }) };
    });
  return (
    <>
      <NumberField
        label="Credits"
        value={snapshot.credits}
        max={999_999_999}
        onChange={(credits) => change(() => ({ credits }))}
      />
      <div className="levels-known">
        {snapshot.items.map(({ name, called, count }, at) => (
          <Line
            key={`${at}/${name}`}
            name={called ?? name}
            onRemove={() => change(({ items }) => ({ items: items.toSpliced(at, 1) }))}
          >
            <NumberField
              label={called === null ? name : `${called} (${name})`}
              value={count}
              min={1}
              max={99_999}
              onChange={(count) =>
                count !== null && change(({ items }) => ({ items: items.with(at, { ...items[at], count }) }))
              }
            />
          </Line>
        ))}
      </div>
      <Adder
        label="Something of the book"
        options={[
          { group: "Armor", options: content.armor.map((a) => a.name) },
          { group: "Weapons", options: content.weapons.map((w) => w.name) },
          { group: "Gear", options: content.gear.map((g) => g.name) },
        ]}
        onAdd={add}
      />
      <form
        className="row"
        onSubmit={(e) => {
          e.preventDefault();
          if (other.trim() === "") return;
          add(other.trim());
          setOther("");
        }}
      >
        <TextField label="Something else" value={other} onChange={setOther} />
        <button disabled={other.trim() === ""}>Add it</button>
      </form>
    </>
  );
}
