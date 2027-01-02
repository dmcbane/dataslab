import { useId, useRef, useState } from "react";
import { Choice, type Group, NumberField, Prose, Radio } from "./bits";
import { roll } from "./dice";
import { listed, said, t, tn } from "./lang";
import { ATTRIBUTES, CLASSES, named } from "./names";
import { assign, type Scores, withPick } from "./picks";
import { signed } from "./text";
import type { AttributeChoice } from "./types/AttributeChoice";
import type { Attribute } from "./types/Attribute";
import type { ClassChoice } from "./types/ClassChoice";
import type { Content } from "./types/Content";
import type { Creation } from "./types/Creation";
import type { Equipment } from "./types/Equipment";
import type { Foci } from "./types/Foci";
import type { Price } from "./types/Price";
import type { Review } from "./types/Review";
import type { Slot } from "./types/Slot";
import type { Step } from "./types/Step";
import type { Table } from "./types/Table";
import type { Training } from "./types/Training";

export type Change = (make: (creation: Creation) => Partial<Creation>) => void;

type Props = { creation: Creation; review: Review; content: Content; change: Change };

export function StepBody({ step, ...props }: Props & { step: Step }) {
  const slots = props.review.slots
    .filter((slot) => slot.step === step)
    .map((slot) => <SlotField key={slot.key} slot={slot} {...props} />);
  switch (step) {
    case "attributes":
      return <AttributesStep {...props} />;
    case "background":
      return (
        <>
          <BackgroundStep {...props} />
          {slots}
        </>
      );
    case "class":
      return (
        <>
          <ClassStep {...props} />
          {slots}
        </>
      );
    case "foci":
      return (
        <>
          <FociStep {...props} />
          {slots}
        </>
      );
    case "powers":
      return slots.length > 0 ? slots : <p>{t("There's no technique to choose.")}</p>;
    case "free_skill":
      return (
        <>
          <p>{t("One more skill of your choice, as long as it isn't psychic.")}</p>
          {slots}
        </>
      );
    case "hit_points":
      return (
        <NumberField
          label={t("Hit die, 1d6")}
          value={props.creation.hit_die}
          dice={[1, 6]}
          onChange={(hit_die) => props.change(() => ({ hit_die }))}
        />
      );
    case "equipment":
      return <EquipmentStep {...props} />;
    case "identity":
      return <IdentityStep {...props} />;
  }
}

/** Remembers each way to do a step, so that trying another one loses nothing. */
function useKept<Value>() {
  const kept = useRef(new Map<string, Value>());
  return (from: string | null, value: Value | null, to: string, fresh: Value) => {
    if (from !== null && value !== null) kept.current.set(from, value);
    return kept.current.get(to) ?? fresh;
  };
}

function describe(content: Content, name: string) {
  const list = [content.skills, content.techniques, content.foci].flat();
  return list.find((entry) => entry.name === name)?.text;
}

function SlotField({ slot, creation, content, change }: Props & { slot: Slot }) {
  const stored = creation.picks[slot.key] ?? [];
  const places = Array.from({ length: slot.count }, (_, at) => at);
  return (
    <div className="slot">
      {places.map((at) => {
        const text = stored[at] && describe(content, stored[at]);
        return (
          <div key={at}>
            <Choice
              label={slot.count > 1 ? t("{what}: choice {n}", { what: said(slot.label), n: at + 1 }) : said(slot.label)}
              value={stored[at] ?? null}
              options={slot.options}
              onChange={(name) => change(({ picks }) => ({ picks: withPick(picks, slot.key, at, name ?? "") }))}
            />
            {text && <Prose text={text} />}
          </div>
        );
      })}
    </div>
  );
}

const NONE: Scores = [null, null, null, null, null, null];
const ARRAY = [14, 12, 11, 10, 9, 7];

function AttributesStep({ creation, review, change }: Props) {
  const keep = useKept<AttributeChoice>();
  const choice = creation.attributes;
  const kind = choice === null ? null : "rolled" in choice ? "rolled" : "array";
  const set = (attributes: AttributeChoice) => change(() => ({ attributes }));
  const scores = choice === null ? NONE : "rolled" in choice ? choice.rolled.scores : choice.array.scores;
  const raised = choice !== null && "rolled" in choice ? choice.rolled.raised : null;
  const give = (scores: Scores) =>
    set(kind === "array" ? { array: { scores } } : { rolled: { scores, raised } });
  const result = (at: number) => {
    const { score, modifier } = review.sheet.attributes[at];
    return score && modifier !== null ? t("{score}, modifier {modifier}", { score: score.value, modifier: signed(modifier) }) : "";
  };
  return (
    <>
      <Radio
        label={t("How to get the scores")}
        value={kind}
        options={[
          { value: "rolled", label: t("Roll 3d6 for each, in order"), hint: t("One of them may be changed to 14.") },
          { value: "array", label: t("Assign 14, 12, 11, 10, 9 and 7") },
        ]}
        onChange={(to) =>
          set(
            keep(kind, choice, to, to === "array" ? { array: { scores: NONE } } : { rolled: { scores: NONE, raised: null } }),
          )
        }
      />
      {kind === "rolled" && (
        <button onClick={() => give(NONE.map(() => roll(3, 6).reduce((a, b) => a + b, 0)) as Scores)}>{t("Roll all six")}</button>
      )}
      {kind !== null && (
        <div className="scores">
          {ATTRIBUTES.map((attribute, at) => (
            <div key={attribute}>
              {kind === "rolled" ? (
                <NumberField
                  label={t(attribute)}
                  value={scores[at]}
                  dice={[3, 6]}
                  onChange={(score) => give(scores.with(at, score) as Scores)}
                />
              ) : (
                <Choice
                  label={t(attribute)}
                  value={scores[at] === null ? null : String(scores[at])}
                  options={ARRAY.map(String)}
                  empty="–"
                  onChange={(score) => give(assign(scores, at, score === null ? null : Number(score)))}
                />
              )}
              <small>{result(at)}</small>
            </div>
          ))}
        </div>
      )}
      {kind === "rolled" && (
        <Choice
          label={t("Change to 14")}
          value={raised}
          options={ATTRIBUTES}
          empty={t("None")}
          onChange={(name) => set({ rolled: { scores, raised: name as Attribute | null } })}
        />
      )}
    </>
  );
}

function BackgroundStep({ creation, content, change }: Props) {
  const keep = useKept<Training>();
  const background = content.backgrounds.find((b) => b.name === creation.background);
  const { training } = creation;
  const kind = training === null ? null : training === "quick" ? "quick" : "pick" in training ? "pick" : "roll";
  const set = (training: Training) => change(() => ({ training }));
  const fresh: Record<"quick" | "pick" | "roll", Training> = {
    quick: "quick",
    pick: { pick: { learning: [null, null] } },
    roll: { roll: { rolls: [] } },
  };
  const numbered = (results: string[]) => results.map((text, at) => ({ value: String(at + 1), label: `${at + 1}. ${named(text)}` }));
  const sides: Record<Table, number> = { growth: 6, learning: 8 };
  return (
    <>
      <Choice
        label={t("Background")}
        value={creation.background}
        options={content.backgrounds.map((b) => b.name)}
        onChange={(background) => change(() => ({ background }))}
      />
      {background && (
        <>
          <Prose text={background.text} />
          <p>{t("Free skill: {skill}", { skill: named(background.free_skill) })}</p>
          <Radio
            label={t("Other skills")}
            value={kind}
            options={[
              { value: "quick", label: t("Take the quick skills"), hint: listed(background.quick_skills.map(named)) },
              { value: "pick", label: t("Pick two from the Learning table"), hint: t("All but \"Any Skill\".") },
              { value: "roll", label: t("Roll three times"), hint: t("Each time on the Growth or the Learning table, as you like.") },
            ]}
            onChange={(to) => set(keep(kind, training, to, fresh[to]))}
          />
          {training !== null && training !== "quick" && "pick" in training && (
            <div className="row">
              {training.pick.learning.map((result, at) => (
                <Choice
                  key={at}
                  label={t("Learning pick {n}", { n: at + 1 })}
                  value={result === null ? null : String(result)}
                  options={numbered(background.learning)}
                  onChange={(to) => {
                    const learning: [number | null, number | null] = [...training.pick.learning];
                    learning[at] = to === null ? null : Number(to);
                    set({ pick: { learning } });
                  }}
                />
              ))}
            </div>
          )}
          {training !== null && training !== "quick" && "roll" in training && (
            <>
              <p className="quiet">{t("If you roll real dice, add a roll here and change its result.")}</p>
              {training.roll.rolls.map(({ table, result }, at) => {
                const { rolls } = training.roll;
                return (
                  <div className="row" key={at}>
                    <Choice
                      label={t(table === "growth" ? "Roll {n}, Growth table" : "Roll {n}, Learning table", { n: at + 1 })}
                      value={String(result)}
                      options={numbered(background[table])}
                      empty={t("Remove this roll")}
                      onChange={(to) =>
                        set({
                          roll: { rolls: to === null ? rolls.toSpliced(at, 1) : rolls.with(at, { table, result: Number(to) }) },
                        })
                      }
                    />
                  </div>
                );
              })}
              {training.roll.rolls.length < 3 && (
                <div className="row">
                  {(["growth", "learning"] as const).map((table) => (
                    <button
                      key={table}
                      onClick={() =>
                        set({ roll: { rolls: [...training.roll.rolls, { table, result: roll(1, sides[table])[0] }] } })
                      }
                    >
                      {t(table === "growth" ? "Roll on Growth, {dice}" : "Roll on Learning, {dice}", { dice: `1d${sides[table]}` })}
                    </button>
                  ))}
                </div>
              )}
            </>
          )}
        </>
      )}
    </>
  );
}

function ClassStep({ creation, change }: Props) {
  return (
    <Radio
      label={t("Class")}
      value={creation.class}
      options={(Object.keys(CLASSES) as ClassChoice[]).map((value) => ({
        value,
        label: t(CLASSES[value].name),
        hint: t(CLASSES[value].what),
      }))}
      onChange={(to) => change(() => ({ class: to }))}
    />
  );
}

function FociStep({ creation, content, change }: Props) {
  const { foci } = creation;
  const isExpert = creation.class?.includes("expert") ?? false;
  const isWarrior = creation.class?.includes("warrior") ?? false;
  const of = (kind: string) => content.foci.filter((f) => f.kind === kind).map((f) => f.name);
  const options: Group[] = [
    { group: t("Combat"), options: of("combat") },
    { group: t("Not for combat"), options: of("non_combat") },
    { group: t("Psychic"), options: of("psychic") },
  ];
  const places: { place: keyof Foci; label: string }[] = [
    { place: "free", label: t("Focus") },
    ...(isExpert ? [{ place: "expert" as const, label: t("Expert focus") }] : []),
    ...(isWarrior ? [{ place: "warrior" as const, label: t("Warrior focus") }] : []),
  ];
  return (
    <>
      {places.length > 1 && (
        <p>{t("The focus of a class should be related to the background; the GM decides. Choose the same focus twice for its second level.")}</p>
      )}
      {places.map(({ place, label }, at) => {
        const chosen = foci[place];
        const focus = content.foci.find((f) => f.name === chosen?.name);
        const earlier = places.slice(0, at).some((other) => foci[other.place]?.name === chosen?.name);
        const set = (value: Foci[keyof Foci]) => change(({ foci }) => ({ foci: { ...foci, [place]: value } }));
        return (
          <div key={place} className="slot">
            <Choice
              label={label}
              value={chosen?.name ?? null}
              options={options}
              onChange={(name) => set(name === null ? null : { name, again: false })}
            />
            {chosen && focus?.repeatable && earlier && (
              <label className="tick">
                <input
                  type="checkbox"
                  checked={chosen.again}
                  onChange={(e) => set({ name: chosen.name, again: e.target.checked })}
                />
                {t("Take level 1 again for another skill, instead of level 2")}
              </label>
            )}
            {focus && (
              <>
                <Prose text={focus.text} />
                {focus.level.map((level, n) => (
                  <Prose key={n} text={`Level ${n + 1}: ${level.text}`} />
                ))}
              </>
            )}
          </div>
        );
      })}
    </>
  );
}

const priceOf = (cost: Price) => (cost === "not_listed" ? null : cost.credits);

function EquipmentStep({ creation, content, change }: Props) {
  const keep = useKept<Equipment>();
  const [buying, setBuying] = useState<string | null>(null);
  const { equipment } = creation;
  const kind = equipment === null ? null : "package" in equipment ? "package" : "credits";
  const set = (equipment: Equipment) => change(() => ({ equipment }));
  const fresh: Record<"package" | "credits", Equipment> = {
    package: { package: { name: "" } },
    credits: { credits: { dice: [null, null], bought: [] } },
  };
  const packed = equipment && "package" in equipment ? equipment.package.name : null;
  const pack = content.packages.find((p) => p.name === packed);
  const shop = <Entry extends { name: string; cost: Price }>(list: Entry[], more: (entry: Entry) => string[]) =>
    list.flatMap((entry) => {
      const price = priceOf(entry.cost);
      return price === null ? [] : [{ value: entry.name, label: listed([named(entry.name), ...more(entry), tn(price, "{n} credit", "{n} credits")]) }];
    });
  return (
    <>
      <Radio
        label={t("Start with")}
        value={kind}
        options={[
          { value: "package", label: t("An equipment package") },
          { value: "credits", label: t("2d6 × 100 credits to spend") },
        ]}
        onChange={(to) => set(keep(kind, equipment, to, fresh[to]))}
      />
      {packed !== null && (
        <>
          <Choice
            label={t("Package")}
            value={packed}
            options={content.packages.map((p) => p.name)}
            onChange={(name) => set({ package: { name: name ?? "" } })}
          />
          {pack && (
            <p>
              {listed([
                ...pack.items.map((i) => `${i.count > 1 ? `${i.count} × ` : ""}${named(i.called ?? i.item)}`),
                tn(pack.credits, "{n} credit", "{n} credits"),
              ])}
            </p>
          )}
        </>
      )}
      {equipment && "credits" in equipment && (
        <>
          <div className="row">
            {equipment.credits.dice.map((die, at) => (
              <NumberField
                key={at}
                label={t("Credits die {n}", { n: at + 1 })}
                value={die}
                dice={[1, 6]}
                onChange={(value) => {
                  const dice: [number | null, number | null] = [...equipment.credits.dice];
                  dice[at] = value;
                  set({ credits: { ...equipment.credits, dice } });
                }}
              />
            ))}
          </div>
          {equipment.credits.bought.map(({ item, count }, at) => {
            const { bought } = equipment.credits;
            const buy = (next: typeof bought) => set({ credits: { ...equipment.credits, bought: next } });
            return (
              <div className="row bought" key={item}>
                <NumberField
                  label={named(item)}
                  value={count}
                  min={1}
                  max={9999}
                  onChange={(count) => count !== null && buy(bought.with(at, { item, count }))}
                />
                <button className="small" aria-label={t("Remove {name}", { name: named(item) })} onClick={() => buy(bought.toSpliced(at, 1))}>
                  {t("Remove")}
                </button>
              </div>
            );
          })}
          <div className="row">
            <Choice
              label={t("Buy")}
              value={buying}
              options={[
                { group: t("Armor"), options: shop(content.armor, (a) => [t("AC {n}", { n: a.armor_class })]) },
                { group: t("Weapons"), options: shop(content.weapons, (w) => [w.damage]) },
                { group: t("Gear"), options: shop(content.gear, () => []) },
              ]}
              onChange={setBuying}
            />
            <button
              disabled={buying === null}
              onClick={() => {
                if (buying === null) return;
                const { bought } = equipment.credits;
                const at = bought.findIndex((b) => b.item === buying);
                const next =
                  at === -1
                    ? [...bought, { item: buying, count: 1 }]
                    : bought.with(at, { item: buying, count: bought[at].count + 1 });
                set({ credits: { ...equipment.credits, bought: next } });
                setBuying(null);
              }}
            >
              {t("Add")}
            </button>
          </div>
        </>
      )}
    </>
  );
}

function IdentityStep({ creation, change }: Props) {
  const id = useId();
  return (
    <>
      <div className="field">
        <label htmlFor={`${id}-name`}>{t("Name")}</label>
        <input
          id={`${id}-name`}
          value={creation.name}
          autoComplete="off"
          onChange={(e) => change(() => ({ name: e.target.value }))}
        />
      </div>
      <div className="field wide">
        <label htmlFor={`${id}-goal`}>{t("Goal")}</label>
        <input
          id={`${id}-goal`}
          value={creation.goal}
          autoComplete="off"
          onChange={(e) => change(() => ({ goal: e.target.value }))}
        />
      </div>
    </>
  );
}
