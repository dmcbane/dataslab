import { Figure, Prose } from "./bits";
import { listed, said, t, tn } from "./lang";
import { LOADS, named, PLACED } from "./names";
import { explain, signed } from "./text";
import type { Carrying } from "./types/Carrying";
import type { Content } from "./types/Content";
import type { Sheet } from "./types/Sheet";

export function SheetView({ sheet, content }: { sheet: Sheet; content: Content }) {
  return (
    <aside className="sheet" aria-label={t("Character sheet")}>
      <h2>{t("Level {level}", { level: sheet.level })}</h2>
      <dl className="attributes">
        {sheet.attributes.map(({ attribute, score, modifier }) => (
          <div key={attribute} title={score ? explain(score) : undefined}>
            <dt>{t(attribute)}</dt>
            <dd>
              <strong>{score?.value ?? "–"}</strong>
              {modifier !== null && <span>{signed(modifier)}</span>}
            </dd>
          </div>
        ))}
      </dl>
      <dl>
        <Figure label={t("Hit points")} total={sheet.hit_points} />
        <Figure label={t("Armor class")} total={sheet.armor_class} />
        <Figure label={t("Attack bonus")} total={sheet.attack_bonus} show={signed} />
        {sheet.effort && <Figure label={t("Effort")} total={sheet.effort} />}
        <Figure label={t("Physical save")} total={sheet.physical} />
        <Figure label={t("Evasion save")} total={sheet.evasion} />
        <Figure label={t("Mental save")} total={sheet.mental} />
      </dl>
      {sheet.skills.length > 0 && (
        <>
          <h3>{t("Skills")}</h3>
          <ul className="chips">
            {sheet.skills.map(({ name, level }) => (
              <li key={name}>
                {named(name)}-{level}
              </li>
            ))}
          </ul>
        </>
      )}
      {sheet.foci.length > 0 && (
        <>
          <h3>{t("Foci")}</h3>
          {sheet.foci.map((line, at) => {
            const focus = content.foci.find((f) => f.name === line.name);
            return (
              <details key={`${at}/${line.name}`}>
                <summary>
                  {named(line.name)} {line.level}
                  {line.detail && ` (${named(line.detail)})`}
                </summary>
                {focus?.level.slice(0, line.level).map((level, n) => <Prose key={n} text={level.text} />)}
              </details>
            );
          })}
        </>
      )}
      {sheet.techniques.length > 0 && (
        <>
          <h3>{t("Techniques")}</h3>
          {sheet.techniques.map((name) => (
            <TechniqueText key={name} name={name} sheet={sheet} content={content} />
          ))}
        </>
      )}
      {sheet.attacks.length > 0 && (
        <>
          <h3>{t("Attacks")}</h3>
          <ul className="attacks">
            {sheet.attacks.map((attack, at) => (
              <li key={`${at}/${attack.name}`}>
                <strong>{named(attack.name)}</strong>{" "}
                {listed(
                  [
                    attack.hit && t("{bonus} to hit", { bonus: signed(attack.hit.value) }),
                    t("{damage} damage", { damage: attack.damage }),
                    attack.shock && t("Shock {shock}", { shock: said(attack.shock) }),
                    attack.range && t("{range} m", { range: attack.range.join("/") }),
                  ].filter((part) => part !== null),
                )}
                {attack.stowed && (
                  <span className="quiet">
                    {t(", ")}
                    {t("stowed")}
                  </span>
                )}
                {attack.hit && <small>{t("To hit: {sum}", { sum: explain(attack.hit) })}</small>}
              </li>
            ))}
          </ul>
        </>
      )}
      {(sheet.items.length > 0 || sheet.credits !== null) && (
        <>
          <h3>{t("Gear")}</h3>
          {sheet.carrying && <Load carrying={sheet.carrying} />}
          <ul className="items">
            {sheet.items.map((item, at) => (
              <li key={`${at}/${item.name}`}>
                {item.count > 1 && `${item.count} × `}
                {named(item.name)}
                {item.of && <span className="quiet"> ({named(item.of)})</span>}
                {item.place !== "stowed" && (
                  <span className="quiet">
                    {t(", ")}
                    {t(PLACED[item.place])}
                  </span>
                )}
              </li>
            ))}
            {sheet.credits !== null && <li>{tn(sheet.credits, "{n} credit", "{n} credits")}</li>}
          </ul>
        </>
      )}
    </aside>
  );
}

/** What's carried, and how far somebody gets with it. */
export function Load({ carrying }: { carrying: Carrying }) {
  const { load, readied, stowed, level } = carrying;
  return (
    <p className={level === "too_much" ? "warning" : undefined}>
      {t("Readied {readied} of {most}, Stowed {stowed} of {mostStowed}.", {
        readied: load.readied,
        most: readied.unencumbered,
        stowed: load.stowed,
        mostStowed: stowed.unencumbered,
      })}{" "}
      {t(LOADS[level])}
    </p>
  );
}

function TechniqueText({ name, sheet, content }: { name: string; sheet: Sheet; content: Content }) {
  const technique = content.techniques.find((t) => t.name === name);
  const known = sheet.skills.find((skill) => skill.name === technique?.discipline)?.level ?? 0;
  return (
    <details>
      <summary>{named(name)}</summary>
      {technique && <Prose text={technique.text} />}
      {technique?.by_level.slice(0, known + 1).map((text, level) => (
        <Prose key={level} text={`Level-${level}: ${text}`} />
      ))}
    </details>
  );
}
