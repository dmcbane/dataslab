import { type FormEvent, type ReactNode, useId, useState } from "react";
import { Choice, NumberField, Trouble } from "./bits";
import { k, listed, said, sentences, t, tn } from "./lang";
import { ATTRIBUTES, HEALTH, LASTING, named, PLACES, UNTIL } from "./names";
import { Load } from "./SheetView";
import { isFailure } from "./saver";
import type { Action } from "./types/Action";
import type { Attribute } from "./types/Attribute";
import type { Content } from "./types/Content";
import type { Effort } from "./types/Effort";
import type { Event } from "./types/Event";
import type { Health } from "./types/Health";
import type { Mode } from "./types/Mode";
import type { Past } from "./types/Past";
import type { Place } from "./types/Place";
import type { Playing } from "./types/Playing";
import type { Said } from "./types/Said";
import type { ThingLine } from "./types/ThingLine";
import type { Until } from "./types/Until";

/** Says whether it was done. If not, what was typed for it stays. */
type Do = (action: Action) => Promise<boolean>;

const PLACE_ORDER: Place[] = ["readied", "stowed", "elsewhere"];
const counted = ({ count, name }: { count: number; name: string }) => (count > 1 ? `${count} × ${named(name)}` : named(name));

export function Play(props: {
  /** Nothing while the start isn't finished. */
  playing: Playing | null;
  /** What isn't finished of it. */
  open: string[];
  imported: boolean;
  content: Content;
  /** Gives the rules it breaks. Then nothing was done. */
  onPlay: (action: Action, reason: string | null) => Promise<Said[] | null>;
  onUndo: () => Promise<null>;
  onRecord: (event: Event) => Promise<void>;
  onReload: () => void;
}) {
  const { playing } = props;
  const [trouble, setTrouble] = useState<unknown>(null);
  /** What breaks a rule, until the GM has decided. */
  const [asking, setAsking] = useState<{ action: Action; against: Said[] } | null>(null);

  const attempt = async (job: () => Promise<boolean>) => {
    setTrouble(null);
    try {
      return await job();
    } catch (error) {
      setTrouble(error);
      return false;
    }
  };
  const act = (action: Action, reason: string | null = null) =>
    attempt(async () => {
      setAsking(null);
      const against = await props.onPlay(action, reason);
      if (against) setAsking({ action, against });
      return against === null;
    });

  if (playing === null) {
    return (
      <section className="panel">
        <h2>{t("Play")}</h2>
        <p className="warning">
          {t(
            props.imported
              ? "Complete the sheet first. Still open: {parts}."
              : "Finish level 1 first. Still open: {parts}.",
            { parts: listed(props.open) },
          )}
        </p>
      </section>
    );
  }
  const last = playing.log.findLast((past) => !past.undone);
  return (
    <div className="levels play">
      {trouble !== null && (
        <Trouble error={trouble}>
          {isFailure(trouble) && trouble.kind === "changed_elsewhere" && (
            <button onClick={props.onReload}>{t("Show the changed character")}</button>
          )}
          <button onClick={() => setTrouble(null)}>{t("Dismiss")}</button>
        </Trouble>
      )}
      {asking && (
        <Exception
          key={JSON.stringify(asking)}
          against={asking.against}
          onAllow={(reason) => void act(asking.action, reason)}
          onDrop={() => setAsking(null)}
        />
      )}
      {last && (
        <div className="panel last">
          <p role="log">{said(last.text)}</p>
          <button
            onClick={() =>
              void attempt(async () => {
                setAsking(null);
                await props.onUndo();
                return true;
              })
            }
          >
            {t("Undo")}
          </button>
        </div>
      )}
      <Condition playing={playing} act={act} />
      <Strain playing={playing} act={act} />
      {playing.effort && <EffortPanel effort={playing.effort} act={act} />}
      <div className={playing.effort ? "stack" : "stack apart"}>
        <Time act={act} />
        <Credits credits={playing.credits} act={act} />
      </div>
      <Gear playing={playing} content={props.content} act={act} />
      <Rare
        playing={playing}
        act={act}
        onRecord={(event) =>
          void attempt(async () => {
            await props.onRecord(event);
            return true;
          })
        }
      />
      <Log log={playing.log} />
    </div>
  );
}

function Exception(props: { against: Said[]; onAllow: (reason: string) => void; onDrop: () => void }) {
  const id = useId();
  const [why, setWhy] = useState("");
  return (
    <form
      className="trouble"
      role="alert"
      onSubmit={(e) => {
        e.preventDefault();
        if (why.trim() !== "") props.onAllow(why.trim());
      }}
    >
      <span>
        {sentences(props.against.map(said))}
        {t(". ")}
      </span>
      <div className="field">
        <label htmlFor={id}>{t("The GM allows it because")}</label>
        <input id={id} value={why} onChange={(e) => setWhy(e.target.value)} autoComplete="off" />
      </div>
      <button disabled={why.trim() === ""}>{t("Do it anyway")}</button>
      <button type="button" onClick={props.onDrop}>
        {t("Leave it")}
      </button>
    </form>
  );
}

function TextInput(props: { label: string; value: string; onChange: (value: string) => void }) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{props.label}</label>
      <input id={id} value={props.value} onChange={(e) => props.onChange(e.target.value)} autoComplete="off" />
    </div>
  );
}

/** A row that does its first button on Enter. */
function Row({ onSubmit, children }: { onSubmit: () => void; children: ReactNode }) {
  const submit = (e: FormEvent) => {
    e.preventDefault();
    onSubmit();
  };
  return (
    <form className="row" onSubmit={submit}>
      {children}
    </form>
  );
}

/** How much there is of something, as a bar with its numbers beside it. */
function Meter({ label, value, of, low }: { label: string; value: number; of: number; low?: boolean }) {
  return (
    <div className="meter">
      <strong>
        {t("{n} of {most}", { n: value, most: of })}
      </strong>
      <progress aria-label={label} className={low ? "low" : undefined} value={Math.min(value, of)} max={Math.max(of, 1)} />
    </div>
  );
}

type Part = { playing: Playing; act: Do };

function Condition({ playing, act }: Part) {
  const { health, hit_points, maximum, extra } = playing;
  const [damage, setDamage] = useState<number | null>(null);
  const [healing, setHealing] = useState<number | null>(null);
  const [strain, setStrain] = useState<number | null>(null);
  const [used, setUsed] = useState<string | null>(null);
  const things = playing.things.filter((thing) => thing.place !== "elsewhere" && thing.usable);
  // It may be used up by now.
  const item = things.find((thing) => String(thing.id) === used)?.id ?? null;
  const hurt = async (lethal: boolean) => {
    if (damage && (await act({ hurt: { points: damage, lethal } }))) setDamage(null);
  };
  const heal = async () => {
    if (!healing || !(await act({ heal: { points: healing, strain: strain ?? 0, item } }))) return;
    setHealing(null);
    setStrain(null);
    setUsed(null);
  };
  return (
    <section className="panel" aria-label={t("Hit points")}>
      <h2>{t("Hit points")}</h2>
      <Meter label={t("Hit points")} value={hit_points} of={maximum} low={hit_points * 3 <= maximum} />
      {extra > 0 && <p>{tn(extra, "And {n} on top, which goes first.", "And {n} on top, which go first.")}</p>}
      {health !== "well" && (
        <p className="warning">
          <strong>{t(HEALTH[health])}</strong>
          {t(". ")}
          {
            {
              dying: t("Dies at the end of the sixth round without help. Any more damage kills at once."),
              frail: t("Any damage kills, until they regain hit points."),
              unconscious: t("Comes round after ten minutes."),
              dead: "",
            }[health]
          }
        </p>
      )}
      {health !== "dead" && (
        <Row onSubmit={() => void hurt(true)}>
          <NumberField label={t("Damage")} value={damage} max={9999} onChange={setDamage} />
          <button className="main" disabled={!damage}>
            {t("Take damage")}
          </button>
          <button type="button" disabled={!damage} onClick={() => void hurt(false)}>
            {t("Non-lethal")}
          </button>
        </Row>
      )}
      {(health === "dying" || hit_points < maximum || health === "frail") && health !== "dead" && (
        <>
          <Choice
            label={t("Uses up")}
            value={item === null ? null : String(item)}
            empty={t("Nothing")}
            options={things.map((thing) => ({ value: String(thing.id), label: counted(thing) }))}
            onChange={setUsed}
          />
          {health === "dying" ? (
            <button
              onClick={async () => {
                if (await act({ stabilize: { item } })) setUsed(null);
              }}
            >
              {t("Stabilized")}
            </button>
          ) : (
            <Row onSubmit={() => void heal()}>
              <NumberField label={t("Healing")} value={healing} max={9999} onChange={setHealing} />
              <NumberField label={t("Its System Strain")} value={strain} max={99} onChange={setStrain} />
              <button disabled={!healing}>{t("Heal")}</button>
            </Row>
          )}
        </>
      )}
      <div className="row">
        {(health === "unconscious" || (health === "frail" && hit_points === 0)) && (
          <button onClick={() => void act("recover")}>{t("Ten minutes later")}</button>
        )}
        {health === "frail" && <button onClick={() => void act("mend")}>{t("Nursed for a week or more")}</button>}
      </div>
    </section>
  );
}

function Strain({ playing, act }: Part) {
  const { strain, permanent, most_strain } = playing;
  const [points, setPoints] = useState<number | null>(null);
  const [what, setWhat] = useState("");
  const [forGood, setForGood] = useState(false);
  const change = async (sign: 1 | -1) => {
    if (!points || !(await act({ strain: { points: sign * points, permanent: forGood, what } }))) return;
    setPoints(null);
    setWhat("");
    setForGood(false);
  };
  return (
    <section className="panel" aria-label={t("System Strain")}>
      <h2>{t("System Strain")}</h2>
      <Meter label={t("System Strain")} value={strain} of={most_strain} low={strain >= most_strain} />
      {permanent > 0 && <p>{t("{n} of it is permanent.", { n: permanent })}</p>}
      <Row onSubmit={() => void change(1)}>
        <NumberField label={t("Strain")} value={points} max={99} onChange={setPoints} />
        <TextInput label={t("Strain from")} value={what} onChange={setWhat} />
        <button disabled={!points}>{t("Add strain")}</button>
        <button type="button" disabled={!points} onClick={() => void change(-1)}>
          {t("Take it off")}
        </button>
      </Row>
      <label className="tick">
        <input type="checkbox" checked={forGood} onChange={(e) => setForGood(e.target.checked)} />
        {t("Permanent, as from cyberware")}
      </label>
    </section>
  );
}

function EffortPanel({ effort, act }: { effort: Effort; act: Do }) {
  const [what, setWhat] = useState("");
  const commit = async (until: Until) => {
    if (await act({ commit: { what, until } })) setWhat("");
  };
  return (
    <section className="panel" aria-label={t("Effort")}>
      <h2>{t("Effort")}</h2>
      <Meter label={t("Effort")} value={effort.free} of={effort.maximum + effort.extra} low={effort.free === 0} />
      {effort.extra > 0 && <p>{t("{n} of it only for this scene.", { n: effort.extra })}</p>}
      {effort.committed.length > 0 && (
        <ul className="lines">
          {effort.committed.map(({ what, until }, at) => (
            <li key={at}>
              <span>
                {what || t("Committed")} <span className="quiet">{t(LASTING[until])}</span>
              </span>
              <button
                className="small"
                aria-label={t("Effort back: {what}", { what: what || t("Committed") })}
                onClick={() => void act({ release: { at } })}
              >
                {t("Effort back")}
              </button>
            </li>
          ))}
        </ul>
      )}
      <TextInput label={t("Commit Effort for")} value={what} onChange={setWhat} />
      <div className="row">
        {(["in_use", "scene", "day"] as const).map((until) => (
          <button key={until} onClick={() => void commit(until)}>
            {t(UNTIL[until])}
          </button>
        ))}
        <button onClick={() => void act("extra_effort")}>{t("1 more for this scene")}</button>
      </div>
    </section>
  );
}

function Time({ act }: { act: Do }) {
  const [fed, setFed] = useState(true);
  return (
    <section className="panel" aria-label={t("Time")}>
      <h2>{t("Time")}</h2>
      <div className="row">
        <button onClick={() => void act("end_scene")}>{t("End of the scene")}</button>
        <button onClick={() => void act({ rest: { fed } })}>{t("A night's rest")}</button>
        <label className="tick">
          <input type="checkbox" checked={fed} onChange={(e) => setFed(e.target.checked)} />
          {t("Well fed and not sick")}
        </label>
      </div>
    </section>
  );
}

function Gear({ playing, content, act }: Part & { content: Content }) {
  /** One at a time, so the list stays short. */
  const [open, setOpen] = useState<number | null>(null);
  return (
    <section className="panel wide" aria-label={t("Gear")}>
      <h2>{t("Gear")}</h2>
      {playing.carrying && <Load carrying={playing.carrying} />}
      {PLACE_ORDER.map((place) => {
        const things = playing.things.filter((thing) => thing.place === place);
        if (things.length === 0) return null;
        return (
          <div key={place} data-place={place}>
            <h3>{t(PLACES[place])}</h3>
            <ul className="lines">
              {things.map((thing) => (
                <Thing
                  key={thing.id}
                  thing={thing}
                  open={open === thing.id}
                  onToggle={() => setOpen(open === thing.id ? null : thing.id)}
                  act={act}
                />
              ))}
            </ul>
          </div>
        );
      })}
      <Adder content={content} act={act} />
    </section>
  );
}

/** What's on the button, and what it's for somebody who only hears it. */
const MODES: Record<Mode, [string, string]> = {
  single: [k("Fire"), k("Fire {name}")],
  burst: [k("Burst"), k("Burst {name}")],
  suppress: [k("Suppress"), k("Suppress {name}")],
};

function Thing(props: { thing: ThingLine; open: boolean; onToggle: () => void; act: Do }) {
  const { thing, open, act } = props;
  const { id, loaded, rounds, spent, items } = thing;
  const name = named(thing.name);
  const body = useId();
  const canFire = thing.place === "readied" || items === null;
  const modes: Mode[] = loaded ? ["single", ...(loaded.burst ? ["burst" as const] : []), ...(loaded.suppresses ? ["suppress" as const] : [])] : [];
  return (
    <li>
      <span>
        {counted(thing)}
        <span className="quiet">
          {thing.of && ` (${named(thing.of)})`}
          {[
            loaded && t("{left} of {most} loaded", { left: loaded.left, most: loaded.of }),
            rounds !== null && tn(rounds, "{n} round", "{n} rounds"),
            spent && t("spent"),
          ].map((part) => part && t(", ") + part)}
        </span>
      </span>
      <div className="row">
        {canFire &&
          modes.map((mode) => (
            <button
              key={mode}
              className="small"
              aria-label={t(MODES[mode][1], { name })}
              onClick={() => void act({ fire: { id, mode } })}
            >
              {t(MODES[mode][0])}
            </button>
          ))}
        {loaded && loaded.left < loaded.of && (
          <button className="small" aria-label={t("Reload {name}", { name })} onClick={() => void act({ reload: { id } })}>
            {t("Reload")}
          </button>
        )}
        {spent && (
          <button className="small" aria-label={t("Recharge {name}", { name })} onClick={() => void act({ recharge: { id } })}>
            {t("Recharge")}
          </button>
        )}
        {thing.usable && (
          <button className="small" aria-label={t("Use up {name}", { name })} onClick={() => void act({ use: { id } })}>
            {t("Use up 1")}
          </button>
        )}
        <button
          className="small"
          aria-label={t("More about {name}", { name })}
          aria-expanded={open}
          aria-controls={body}
          onClick={props.onToggle}
        >
          {t("More")}
        </button>
      </div>
      <div id={body} className="more" hidden={!open}>
        {open && <More thing={thing} act={act} />}
      </div>
    </li>
  );
}

/** Moving, selling and correcting, which is rarer. */
function More({ thing, act }: { thing: ThingLine; act: Do }) {
  const { id, loaded, items } = thing;
  const [typed, setCount] = useState<number | null>(null);
  const [price, setPrice] = useState<number | null>(null);
  const [left, setLeft] = useState<number | null>(null);
  // All of it, unless something else is wanted.
  const count = typed ?? thing.count;
  return (
    <>
      <p className="quiet">{items === null ? t("Too heavy to carry.") : t("Encumbrance {n}.", { n: items })}</p>
      {thing.count > 1 && <NumberField label={t("How many of them")} value={count} max={4_294_967_295} onChange={setCount} />}
      <div className="row">
        {PLACE_ORDER.filter((to) => to !== thing.place && (items !== null || to === "elsewhere")).map((to) => (
          <button key={to} onClick={() => void act({ move: { id, count, place: to } })}>
            {{ readied: t("Ready"), stowed: t("Stow"), elsewhere: t("Leave elsewhere") }[to]}
          </button>
        ))}
      </div>
      <Row onSubmit={() => void (price && act({ remove: { id, count, price } }))}>
        <NumberField label={t("Credits for it")} value={price} max={4_294_967_295} onChange={setPrice} />
        <button disabled={!price}>{t("Sell")}</button>
        <button type="button" onClick={() => void act({ remove: { id, count, price: 0 } })}>
          {t("Give up")}
        </button>
      </Row>
      {loaded && (
        <Row onSubmit={() => void (left !== null && act({ left: { id, left } }))}>
          <NumberField label={t("Rounds left in it")} value={left} max={loaded.of} onChange={setLeft} />
          <button disabled={left === null}>{t("Correct")}</button>
        </Row>
      )}
    </>
  );
}

const OTHER = "\u0000other";

function Adder({ content, act }: { content: Content; act: Do }) {
  const [chosen, setChosen] = useState<string | null>(null);
  const [other, setOther] = useState("");
  const [each, setEach] = useState<number | null>(1);
  const [count, setCount] = useState<number | null>(1);
  const [typed, setTyped] = useState<number | null>(null);
  const [place, setPlace] = useState<Place>("stowed");
  const isOther = chosen === OTHER;
  const known = [...content.armor, ...content.weapons, ...content.gear].find((entry) => entry.name === chosen);
  const isMounted = known?.encumbrance === "mounted";
  const listed = known && known.cost !== "not_listed" ? known.cost.credits * (count ?? 0) : null;
  const price = typed ?? listed;
  const name = isOther ? other.trim() : (chosen ?? "");
  const choose = (to: string | null) => {
    setChosen(to);
    setTyped(null);
  };
  const add = async (price: number) => {
    if (name === "" || !count) return;
    const where = isMounted ? "elsewhere" : place;
    const action: Action = {
      add: { name, called: null, count, place: where, encumbrance: isOther ? (each ?? 1) : null, price },
    };
    if (!(await act(action))) return;
    choose(null);
    setOther("");
    setCount(1);
    setEach(1);
  };
  const names = <Entry extends { name: string }>(entries: Entry[]) => entries.map((entry) => entry.name);
  return (
    <div className="adder">
      <h3>{t("Something new")}</h3>
      <div className="row">
        <Choice
          label={t("New gear")}
          value={chosen}
          options={[
            { value: OTHER, label: t("Something that isn't in the book") },
            { group: t("Armor"), options: names(content.armor) },
            // Nobody has to pick up their fists.
            { group: t("Weapons"), options: names(content.weapons.filter((w) => w.encumbrance === "mounted" || w.encumbrance.items > 0 || w.cost !== "not_listed")) },
            { group: t("Gear"), options: names(content.gear) },
          ]}
          onChange={choose}
        />
        {isOther && <TextInput label={t("What it is")} value={other} onChange={setOther} />}
        {isOther && <NumberField label={t("Encumbrance of one")} value={each} max={999} onChange={setEach} />}
        {chosen !== null && <NumberField label={t("How many")} value={count} min={1} max={99_999} onChange={setCount} />}
      </div>
      {chosen !== null && (
        <div className="row">
          {!isMounted && (
            <Choice
              label={t("Where it goes")}
              value={place}
              options={PLACE_ORDER.map((value) => ({ value, label: t(PLACES[value]) }))}
              onChange={(to) => to !== null && setPlace(to as Place)}
            />
          )}
          <NumberField label={t("Price of all")} value={price} max={4_294_967_295} onChange={setTyped} />
          <button disabled={name === "" || !count || !price} onClick={() => void add(price ?? 0)}>
            {t("Buy")}
          </button>
          <button disabled={name === "" || !count} onClick={() => void add(0)}>
            {t("Get it for free")}
          </button>
        </div>
      )}
    </div>
  );
}

function Credits({ credits, act }: { credits: number; act: Do }) {
  const [amount, setAmount] = useState<number | null>(null);
  const [what, setWhat] = useState("");
  const change = async (sign: 1 | -1) => {
    if (!amount || !(await act({ credits: { change: sign * amount, what } }))) return;
    setAmount(null);
    setWhat("");
  };
  return (
    <section className="panel" aria-label={t("Credits")}>
      <h2>{t("Credits")}</h2>
      <p className={credits < 0 ? "big warning" : "big"}>{credits}</p>
      <Row onSubmit={() => void change(-1)}>
        <NumberField label={t("Amount")} value={amount} max={999_999_999_999} onChange={setAmount} />
        <TextInput label={t("Credits for")} value={what} onChange={setWhat} />
        <button disabled={!amount}>{t("Pay")}</button>
        <button type="button" disabled={!amount} onClick={() => void change(1)}>
          {t("Receive")}
        </button>
      </Row>
    </section>
  );
}

/** What hardly ever happens, or didn't happen like that. */
function Rare({ playing, act, onRecord }: Part & { onRecord: (event: Event) => void }) {
  const { hit_points, extra, permanent, health } = playing;
  const strain = playing.strain - permanent;
  const now = { hit_points, extra, strain, permanent, health };
  const [typed, setTyped] = useState<Partial<typeof now>>({});
  const to = { ...now, ...typed };
  const [attribute, setAttribute] = useState<Attribute | null>(null);
  const [points, setPoints] = useState<number | null>(1);
  const [what, setWhat] = useState("");
  const [onTop, setOnTop] = useState<number | null>(null);
  const number = (key: "hit_points" | "extra" | "strain" | "permanent", label: string) => (
    <NumberField
      label={label}
      value={to[key]}
      max={9999}
      onChange={(value) => value !== null && setTyped({ ...typed, [key]: value })}
    />
  );
  const harm = (sign: 1 | -1) =>
    attribute && points && onRecord({ harm: { attribute, points: sign * points, what } });
  return (
    <details className="panel wide rare">
      <summary>{t("Rarely needed")}</summary>
      <h3>{t("Hit points on top, until the scene ends")}</h3>
      <Row
        onSubmit={async () => {
          if (onTop && (await act({ extra: { points: onTop } }))) setOnTop(null);
        }}
      >
        <NumberField label={t("On top")} value={onTop} max={9999} onChange={setOnTop} />
        <button disabled={!onTop}>{t("Put on top")}</button>
      </Row>
      <h3>{t("Attribute points lost, as to radiation")}</h3>
      <p className="quiet">
        {t("This goes into the history under Levels and training, as later hit dice depend on it. It's undone there.")}
      </p>
      <div className="row">
        <Choice label={t("Attribute")} value={attribute} options={ATTRIBUTES} onChange={(to) => setAttribute(to as Attribute | null)} />
        <NumberField label={t("Points")} value={points} max={15} onChange={setPoints} />
        <TextInput label={t("Lost to")} value={what} onChange={setWhat} />
        <button disabled={!attribute || !points} onClick={() => harm(1)}>
          {t("Lose")}
        </button>
        <button disabled={!attribute || !points} onClick={() => harm(-1)}>
          {t("Regain")}
        </button>
      </div>
      <h3>{t("Correct by hand")}</h3>
      <Row
        onSubmit={async () => {
          if (await act({ correct: to })) setTyped({});
        }}
      >
        {number("hit_points", t("Hit points now"))}
        {number("extra", t("On top of them"))}
        {number("strain", t("Passing strain"))}
        {number("permanent", t("Permanent strain"))}
        <Choice
          label={t("Condition")}
          value={to.health}
          options={Object.entries(HEALTH).map(([value, label]) => ({ value, label: t(label) }))}
          onChange={(health) => health !== null && setTyped({ ...typed, health: health as Health })}
        />
        <button disabled={Object.keys(typed).length === 0}>{t("Correct it")}</button>
      </Row>
    </details>
  );
}

const SHORT = 20;

function Log({ log }: { log: Past[] }) {
  const [all, setAll] = useState(false);
  if (log.length === 0) return null;
  const shown = all ? log : log.slice(-SHORT);
  return (
    <section className="panel wide history" aria-label={t("Log")}>
      <h2>{t("Log")}</h2>
      <ol reversed start={log.length}>
        {shown.toReversed().map((past, at) => (
          <li key={log.length - at} className={past.undone ? "undone" : undefined}>
            <span>{said(past.text)}</span>
            {past.undone && <span className="quiet"> {t("Undone")}</span>}
            {past.broken.map((rule) => (
              <small key={rule.english} className="allowed">
                {t("{rule}. Allowed by the GM: {reason}", { rule: said(rule), reason: past.reason ?? "" })}
              </small>
            ))}
          </li>
        ))}
      </ol>
      {log.length > shown.length && <button onClick={() => setAll(true)}>{t("Show all {n}", { n: log.length })}</button>}
    </section>
  );
}
