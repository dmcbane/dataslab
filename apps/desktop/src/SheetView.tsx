import { Figure, Prose } from "./bits";
import { LOADS, PLACES } from "./names";
import { explain, signed } from "./text";
import type { Carrying } from "./types/Carrying";
import type { Content } from "./types/Content";
import type { Sheet } from "./types/Sheet";

export function SheetView({ sheet, content }: { sheet: Sheet; content: Content }) {
  return (
    <aside className="sheet" aria-label="Character sheet">
      <h2>Level {sheet.level}</h2>
      <dl className="attributes">
        {sheet.attributes.map(({ attribute, score, modifier }) => (
          <div key={attribute} title={score ? explain(score) : undefined}>
            <dt>{attribute}</dt>
            <dd>
              <strong>{score?.value ?? "–"}</strong>
              {modifier !== null && <span>{signed(modifier)}</span>}
            </dd>
          </div>
        ))}
      </dl>
      <dl>
        <Figure label="Hit points" total={sheet.hit_points} />
        <Figure label="Armor class" total={sheet.armor_class} />
        <Figure label="Attack bonus" total={sheet.attack_bonus} show={signed} />
        {sheet.effort && <Figure label="Effort" total={sheet.effort} />}
        <Figure label="Physical save" total={sheet.physical} />
        <Figure label="Evasion save" total={sheet.evasion} />
        <Figure label="Mental save" total={sheet.mental} />
      </dl>
      {sheet.skills.length > 0 && (
        <>
          <h3>Skills</h3>
          <ul className="chips">
            {sheet.skills.map(({ name, level }) => (
              <li key={name}>
                {name}-{level}
              </li>
            ))}
          </ul>
        </>
      )}
      {sheet.foci.length > 0 && (
        <>
          <h3>Foci</h3>
          {sheet.foci.map((line, at) => {
            const focus = content.foci.find((f) => f.name === line.name);
            return (
              <details key={`${at}/${line.name}`}>
                <summary>
                  {line.name} {line.level}
                  {line.detail && ` (${line.detail})`}
                </summary>
                {focus?.level.slice(0, line.level).map((level, n) => <Prose key={n} text={level.text} />)}
              </details>
            );
          })}
        </>
      )}
      {sheet.techniques.length > 0 && (
        <>
          <h3>Techniques</h3>
          {sheet.techniques.map((name) => (
            <TechniqueText key={name} name={name} sheet={sheet} content={content} />
          ))}
        </>
      )}
      {sheet.attacks.length > 0 && (
        <>
          <h3>Attacks</h3>
          <ul className="attacks">
            {sheet.attacks.map((attack, at) => (
              <li key={`${at}/${attack.name}`}>
                <strong>{attack.name}</strong> {attack.hit && `${signed(attack.hit.value)} to hit, `}
                {attack.damage} damage{attack.shock && `, Shock ${attack.shock}`}
                {attack.range && `, ${attack.range.join("/")} m`}
                {attack.stowed && <span className="quiet">, stowed</span>}
                {attack.hit && <small>To hit: {explain(attack.hit)}</small>}
              </li>
            ))}
          </ul>
        </>
      )}
      {(sheet.items.length > 0 || sheet.credits !== null) && (
        <>
          <h3>Gear</h3>
          {sheet.carrying && <Load carrying={sheet.carrying} />}
          <ul className="items">
            {sheet.items.map((item, at) => (
              <li key={`${at}/${item.name}`}>
                {item.count > 1 && `${item.count} × `}
                {item.name}
                {item.of && <span className="quiet"> ({item.of})</span>}
                {item.place !== "stowed" && <span className="quiet">, {PLACES[item.place].toLowerCase()}</span>}
              </li>
            ))}
            {sheet.credits !== null && <li>{sheet.credits} credits</li>}
          </ul>
        </>
      )}
    </aside>
  );
}

/** What's carried, and how far somebody gets with it. */
export function Load({ carrying }: { carrying: Carrying }) {
  const { load, readied, stowed, level } = carrying;
  const metres = { unencumbered: 10, light: 7, heavy: 5, too_much: null }[level];
  return (
    <p className={level === "too_much" ? "warning" : undefined}>
      Readied {load.readied} of {readied.unencumbered}, Stowed {load.stowed} of {stowed.unencumbered}. {LOADS[level]}
      {metres !== null && `, ${metres} m with a Move action`}.
    </p>
  );
}

function TechniqueText({ name, sheet, content }: { name: string; sheet: Sheet; content: Content }) {
  const technique = content.techniques.find((t) => t.name === name);
  const known = sheet.skills.find((skill) => skill.name === technique?.discipline)?.level ?? 0;
  return (
    <details>
      <summary>{name}</summary>
      {technique && <Prose text={technique.text} />}
      {technique?.by_level.slice(0, known + 1).map((text, level) => (
        <Prose key={level} text={`Level-${level}: ${text}`} />
      ))}
    </details>
  );
}
