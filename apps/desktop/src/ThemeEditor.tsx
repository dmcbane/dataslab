import { useEffect, useState } from "react";
import * as api from "./api";
import { Choice, Trouble } from "./bits";
import { FONTS } from "./preferences";
import { COLOURS, isHex, familyOf, isInstalled, nameOfFont, type OwnTheme, problemsOf } from "./themes";

/** Changes the theme that's shown, so everything around it is the preview. */
export function ThemeEditor(props: {
  theme: OwnTheme;
  before: OwnTheme;
  /** Whether the editor has other colours, as it couldn't be read in these. */
  rescued: boolean;
  onChange: (theme: OwnTheme) => void;
  onBack: () => void;
}) {
  const { theme, before, onChange } = props;
  const problems = problemsOf(theme.colours);
  const changed = JSON.stringify(theme) !== JSON.stringify(before);
  return (
    <>
      <div className="field wide">
        <label htmlFor="theme-name">Name of the theme</label>
        <input
          id="theme-name"
          autoFocus
          autoComplete="off"
          value={theme.name}
          onChange={(e) => onChange({ ...theme, name: e.target.value })}
        />
      </div>
      <FontField font={theme.font} onChange={(font) => onChange({ ...theme, font })} />
      {isInstalled(theme.font) && (
        <p>
          In this window, only this is in it: <span className="sample" style={{ fontFamily: familyOf(theme.font) }}>Level 3, 14 of 20 hit points</span>
        </p>
      )}
      <div className="colours">
        {COLOURS.map(({ value, label }) => (
          <ColourField
            key={value}
            label={label}
            value={theme.colours[value]}
            onChange={(colour) => onChange({ ...theme, colours: { ...theme.colours, [value]: colour } })}
          />
        ))}
      </div>
      <label className="tick">
        <input type="checkbox" checked={theme.picture} onChange={(e) => onChange({ ...theme, picture: e.target.checked })} />
        With the picture behind it
      </label>
      {theme.picture && (
        <p className="quiet">The picture is dark. So with light panels, what's directly on the picture stays light.</p>
      )}
      <div role="status" aria-label="What's hard to read">
        {problems.length > 0 && (
          <>
            <p className="warning">This may be hard to read:</p>
            <ul className="plain">
              {problems.map((problem) => (
                <li key={problem}>{problem}</li>
              ))}
            </ul>
            {props.rescued && <p>So that you can change it back, this window has the colors of the dark theme.</p>}
          </>
        )}
      </div>
      <div className="row">
        <button onClick={props.onBack}>Back to the preferences</button>
        <button disabled={!changed} onClick={() => onChange(before)}>
          Undo changes
        </button>
      </div>
    </>
  );
}

function FontField({ font, onChange }: { font: OwnTheme["font"]; onChange: (font: OwnTheme["font"]) => void }) {
  const [names, setNames] = useState<string[] | null>(null);
  const [trouble, setTrouble] = useState<unknown>(null);
  useEffect(() => {
    api.fonts().then(setNames, setTrouble);
  }, []);
  const options = (names ?? []).map((name) => ({ value: `family:${name}`, label: name }));
  // It may have been uninstalled since. Until the list is there, nobody knows.
  if (isInstalled(font) && !options.some(({ value }) => value === font)) {
    options.unshift({ value: font, label: names === null ? nameOfFont(font) : `${nameOfFont(font)} (not installed)` });
  }
  return (
    <>
      <Choice
        label="Font"
        value={font}
        empty="The one in the preferences"
        options={[...FONTS, { group: "On this computer", options }]}
        onChange={(font) => onChange(font as OwnTheme["font"])}
      />
      {trouble !== null && <Trouble error={trouble} />}
    </>
  );
}

/** With a picker, and its code to type or paste. */
function ColourField({ label, value, onChange }: { label: string; value: string; onChange: (colour: string) => void }) {
  const [code, setCode] = useState(value);
  useEffect(() => setCode(value), [value]);
  return (
    <div className="colour">
      <input id={`colour-${label}`} type="color" value={value} onChange={(e) => onChange(e.target.value)} />
      <label htmlFor={`colour-${label}`}>{label}</label>
      <input
        aria-label={`Code of ${label}`}
        aria-invalid={!isHex(code)}
        autoComplete="off"
        spellCheck={false}
        maxLength={7}
        value={code}
        onChange={(e) => {
          setCode(e.target.value);
          if (isHex(e.target.value)) onChange(e.target.value.toLowerCase());
        }}
        // What isn't a colour was never taken.
        onBlur={() => setCode(value)}
      />
    </div>
  );
}
