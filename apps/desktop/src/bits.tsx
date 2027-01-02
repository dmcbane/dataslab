import { type ReactNode, useId, useState } from "react";
import { roll } from "./dice";
import { t } from "./lang";
import { messageOf } from "./saver";
import { named } from "./names";
import { emphasis, explain } from "./text";
import type { Status } from "./types/Status";
import type { Total } from "./types/Total";

/** Text of the book, which is English in every language. */
export function Prose({ text }: { text: string }) {
  return text.split(/\n\s*\n/).map((paragraph, at) => (
    <p className="prose" key={at} lang="en">
      {emphasis(paragraph).map((part, i) => (part.strong ? <em key={i}>{part.text}</em> : part.text))}
    </p>
  ));
}

const SHAPES: Record<Status, ReactNode> = {
  to_do: <circle cx="8" cy="8" r="6" />,
  unfinished: (
    <>
      <circle cx="8" cy="8" r="6" />
      <path d="M8 2a6 6 0 0 1 0 12z" className="filled" />
    </>
  ),
  breaks_rule: <path d="M8 1.8 15 14H1zM8 6.2v3.6M8 11.6v.6" />,
  allowed: <path d="M8 1.5 14 4v4c0 3.4-2.5 5.6-6 6.8C4.5 13.6 2 11.4 2 8V4zM5.3 8l2 2 3.5-3.8" />,
  done: <path d="m2.5 8.5 3.8 3.8 7.2-8.3" />,
  optional: <path d="M3 8h10" />,
};

export function StatusIcon({ status }: { status: Status }) {
  return (
    <svg className={`icon ${status}`} viewBox="0 0 16 16" aria-hidden="true">
      {SHAPES[status]}
    </svg>
  );
}

export function Trouble({ error, children }: { error: unknown; children?: ReactNode }) {
  return (
    <div className="trouble" role="alert">
      <span>{messageOf(error)}</span>
      {children}
    </div>
  );
}

/** The names of things in the book can be given as they are. */
export type Option = string | { value: string; label: string };
export type Group = { group: string; options: Option[] };

const isGroup = (entry: Option | Group): entry is Group => typeof entry === "object" && "group" in entry;
const valueOf = (option: Option) => (typeof option === "string" ? option : option.value);

export function Choice(props: {
  label: string;
  value: string | null;
  options: (Option | Group)[];
  onChange: (value: string | null) => void;
  empty?: string;
  /** There's always something chosen. */
  needed?: boolean;
  hideLabel?: boolean;
}) {
  const id = useId();
  const value = props.value ?? "";
  const known = props.options.flatMap((entry) => (isGroup(entry) ? entry.options : [entry])).map(valueOf);
  const show = (option: Option) => (
    <option key={valueOf(option)} value={valueOf(option)}>
      {typeof option === "string" ? named(option) : option.label}
    </option>
  );
  return (
    <div className="field">
      <label htmlFor={id} className={props.hideLabel ? "unseen" : undefined}>
        {props.label}
      </label>
      <select id={id} value={value} onChange={(e) => props.onChange(e.target.value || null)}>
        {!props.needed && <option value="">{props.empty ?? t("Choose…")}</option>}
        {value !== "" && !known.includes(value) && (
          <option value={value} disabled>
            {t("{name} (not possible)", { name: named(value) })}
          </option>
        )}
        {props.options.map((entry) =>
          isGroup(entry) ? (
            <optgroup key={entry.group} label={entry.group}>
              {entry.options.map(show)}
            </optgroup>
          ) : (
            show(entry)
          ),
        )}
      </select>
    </div>
  );
}

/** A number, with a die to roll for it. What's typed is checked by the rules, not here. */
export function NumberField(props: {
  label: string;
  value: number | null;
  onChange: (value: number | null) => void;
  max?: number;
  min?: number;
  dice?: [count: number, sides: number];
  hideLabel?: boolean;
}) {
  const id = useId();
  const { min = 0, max = 255, dice } = props;
  // Half-typed numbers stay in the field until the cursor leaves it.
  const [typed, setTyped] = useState<string | null>(null);
  // Cleared from outside, as the number was used. What's typed always gives a number, unless it's nothing.
  const shown = props.value === null ? "" : (typed ?? props.value);
  return (
    <div className="field number">
      <label htmlFor={id} className={props.hideLabel ? "unseen" : undefined}>
        {props.label}
      </label>
      <input
        id={id}
        inputMode="numeric"
        autoComplete="off"
        value={shown}
        onBlur={() => setTyped(null)}
        onChange={(e) => {
          const text = e.target.value.trim();
          if (!/^\d*$/.test(text)) return;
          setTyped(text);
          if (text === "") props.onChange(null);
          else if (Number(text) >= min && Number(text) <= max) props.onChange(Number(text));
        }}
      />
      {dice && (
        <button
          type="button"
          className="small"
          aria-label={t("Roll {what}", { what: props.label })}
          onClick={() => props.onChange(roll(...dice).reduce((a, b) => a + b, 0))}
        >
          {t("Roll")}
        </button>
      )}
    </div>
  );
}

export function Radio<Key extends string>(props: {
  label: string;
  value: Key | null;
  options: { value: Key; label: string; hint?: string }[];
  onChange: (value: Key) => void;
}) {
  const name = useId();
  return (
    <fieldset className="radio">
      <legend>{props.label}</legend>
      {props.options.map((option) => (
        <label key={option.value}>
          <input
            type="radio"
            name={name}
            checked={props.value === option.value}
            onChange={() => props.onChange(option.value)}
          />
          <span>
            {option.label}
            {option.hint && <small>{option.hint}</small>}
          </span>
        </label>
      ))}
    </fieldset>
  );
}

/** A number of the sheet with what it's made of. */
export function Figure({ label, total, show }: { label: string; total: Total | null; show?: (value: number) => string }) {
  return (
    <div className="figure">
      <dt>{label}</dt>
      <dd>
        <strong>{total ? (show ?? String)(total.value) : "–"}</strong>
        {total && <small>{explain(total)}</small>}
      </dd>
    </div>
  );
}
