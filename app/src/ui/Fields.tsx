// The settings page's fields, each with its error line and an escaped copy of a value that holds hidden characters (O9 E3, S8).
import { useId, useLayoutEffect, useRef } from "react";
import { SETTINGS_COPY } from "../model/copy";
import { escapePieces } from "../model/escape";
import { Escaped } from "./AskCard";

function Hidden({ text, oneLine }: { text: string; oneLine: boolean }) {
  if (!escapePieces(text, oneLine).some((p) => "escape" in p)) {
    return null;
  }
  return (
    <div className="field-hidden">
      {SETTINGS_COPY.hidden}
      <Escaped text={text} oneLine={oneLine} />
    </div>
  );
}

export function FieldError({ id, text }: { id?: string; text: string | null }) {
  return text === null ? null : (
    <div id={id} className="field-error">
      {text}
    </div>
  );
}

// `oneLine` is a one-row textarea, not an input, because an input drops a pasted line break unseen.
export function TextField({
  label,
  hideLabel = false,
  oneLine = true,
  value,
  error,
  focusKey,
  onChange,
  onEnter,
}: {
  label: string;
  hideLabel?: boolean;
  oneLine?: boolean;
  value: string;
  error: string | null;
  focusKey?: string;
  onChange: (value: string) => void;
  onEnter?: () => void;
}) {
  const id = useId();
  return (
    <div className="field">
      {!hideLabel && (
        <label className="field-label" htmlFor={id}>
          {label}
        </label>
      )}
      <textarea
        id={id}
        className={oneLine ? "one-line" : undefined}
        rows={oneLine ? 1 : 5}
        value={value}
        spellCheck={!oneLine}
        aria-label={hideLabel ? label : undefined}
        aria-invalid={error !== null}
        aria-describedby={error === null ? undefined : `${id}-error`}
        data-focus={focusKey}
        onChange={(e) => {
          onChange(e.currentTarget.value);
        }}
        onKeyDown={(e) => {
          if (oneLine && e.key === "Enter" && !e.nativeEvent.isComposing) {
            e.preventDefault();
            onEnter?.();
          }
        }}
      />
      <Hidden text={value} oneLine={oneLine} />
      <FieldError id={`${id}-error`} text={error} />
    </div>
  );
}

// NaN stands for a blank or unfinished number, which S8's range check refuses.
export function NumberField({
  label,
  value,
  min,
  max,
  error,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  error: string | null;
  onChange: (value: number) => void;
}) {
  const id = useId();
  return (
    <div className="field">
      <label className="field-label" htmlFor={id}>
        {label}
      </label>
      <input
        id={id}
        type="number"
        min={min}
        max={max}
        step={1}
        value={Number.isNaN(value) ? "" : value}
        aria-invalid={error !== null}
        aria-describedby={error === null ? undefined : `${id}-error`}
        onChange={(e) => {
          onChange(e.currentTarget.valueAsNumber);
        }}
      />
      <FieldError id={`${id}-error`} text={error} />
    </div>
  );
}

export function Choice<T extends string>({
  label,
  options,
  value,
  error = null,
  onPick,
}: {
  label: string;
  options: { value: T; label: string; disabled?: boolean }[];
  value: T;
  error?: string | null;
  onPick: (value: T) => void;
}) {
  const name = useId();
  return (
    <fieldset className="field choice">
      <legend className="field-label">{label}</legend>
      <div className="choice-options">
        {options.map((o) => (
          <label key={o.value}>
            <input
              type="radio"
              name={name}
              checked={o.value === value}
              disabled={o.disabled ?? false}
              onChange={() => {
                onPick(o.value);
              }}
            />
            {o.label}
          </label>
        ))}
      </div>
      <FieldError text={error} />
    </fieldset>
  );
}

// U5: after a list row is added, moved or removed, focus goes to the first of these keys that is there and enabled.
export function useRowFocus(): [
  React.RefObject<HTMLDivElement | null>,
  (...keys: string[]) => void,
] {
  const list = useRef<HTMLDivElement>(null);
  const wanted = useRef<string[]>([]);
  useLayoutEffect(() => {
    const keys = wanted.current;
    wanted.current = [];
    for (const key of keys) {
      const el = list.current?.querySelector<HTMLElement>(
        `[data-focus="${key}"]:enabled`,
      );
      if (el != null) {
        el.focus();
        return;
      }
    }
  });
  return [
    list,
    (...keys) => {
      wanted.current = keys;
    },
  ];
}
