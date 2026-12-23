// The fields (UI-3 SP1), each with its error line and an escaped copy of a value that holds hidden characters (O9 E3, S8).
import { type KeyboardEvent, type ReactNode, type Ref, useId } from "react";
import { SETTINGS_COPY } from "../../model/copy";
import { escapePieces } from "../../model/escape";
import { Escaped } from "../AskCard";

// UI-3 NL4: the browser brings only a field's text cursor into view on Tab, not the whole field.
export function showWholeOnTab(e: KeyboardEvent): void {
  if (e.key === "Tab" && e.target instanceof HTMLElement) {
    e.target.scrollIntoView({ block: "nearest" });
  }
}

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

function Help({ children }: { children: ReactNode }) {
  return children === undefined ? null : <div className="help">{children}</div>;
}

// `oneLine` is a one-row textarea, not an input, because an input drops a pasted line break unseen.
export function TextField({
  label,
  hideLabel = false,
  oneLine = true,
  value,
  error,
  count,
  help,
  focusKey,
  onChange,
  onEnter,
}: {
  label: string;
  hideLabel?: boolean;
  oneLine?: boolean;
  value: string;
  error: string | null;
  count?: string;
  help?: ReactNode;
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
      {count !== undefined && <div className="help count">{count}</div>}
      <Help>{help}</Help>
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
  help,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  error: string | null;
  help?: ReactNode;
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
      <Help>{help}</Help>
    </div>
  );
}

export function Choice<T extends string>({
  label,
  options,
  value,
  error = null,
  help,
  onPick,
}: {
  label: string;
  options: { value: T; label: string; disabled?: boolean }[];
  value: T;
  error?: string | null;
  help?: ReactNode;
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
      <Help>{help}</Help>
    </fieldset>
  );
}

export function Tick({
  checked,
  onChange,
  children,
}: {
  checked: boolean;
  onChange: () => void;
  children: ReactNode;
}) {
  return (
    <label className="tick">
      <input type="checkbox" checked={checked} onChange={onChange} />
      {children}
    </label>
  );
}

// Several fields or entries under one group heading.
export function FieldGroup({
  title,
  help,
  action,
  ref,
  children,
}: {
  title: string;
  help?: string | undefined;
  action?: ReactNode;
  ref?: Ref<HTMLDivElement>;
  children: ReactNode;
}) {
  return (
    <div className="field-group" ref={ref} role="group" aria-label={title}>
      <div className="field-head">
        <h3>{title}</h3>
        {action}
      </div>
      <Help>{help}</Help>
      {children}
    </div>
  );
}
