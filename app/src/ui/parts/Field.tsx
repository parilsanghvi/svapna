// The fields (UI-3 SP1), each with its error line and an escaped copy of a value that holds hidden characters (O9 E3, S8).
import {
  type ComponentProps,
  type KeyboardEvent,
  type ReactNode,
  type Ref,
  useId,
} from "react";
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

export function FieldError({ id, text }: { id?: string; text: ReactNode }) {
  return text === null || text === undefined ? null : (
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
  isNumber = false,
  rows = 5,
  value,
  error,
  count,
  over,
  above,
  saved,
  locked = false,
  help,
  placeholder,
  below,
  action,
  warning,
  focusKey,
  boxRef,
  onChange,
  onEnter,
}: {
  label: string;
  hideLabel?: boolean;
  oneLine?: boolean;
  isNumber?: boolean;
  rows?: number;
  value: string;
  error: ReactNode;
  count?: string;
  over?: boolean;
  above?: ReactNode;
  saved?: ReactNode;
  locked?: boolean;
  help?: ReactNode;
  placeholder?: string;
  // Read with the field: a line right under it, and one after its error (b6 G6, G8).
  below?: ReactNode;
  action?: ReactNode;
  warning?: ReactNode;
  focusKey?: string;
  boxRef?: Ref<HTMLTextAreaElement>;
  onChange: (value: string) => void;
  onEnter?: () => void;
}) {
  const id = useId();
  const about = [
    above === undefined ? "" : `${id}-above`,
    below === undefined ? "" : `${id}-below`,
    error === null ? "" : `${id}-error`,
    count === undefined || over === undefined ? "" : `${id}-count`,
    saved == null ? "" : `${id}-saved`,
    warning === undefined ? "" : `${id}-warning`,
  ].filter((part) => part !== "");
  return (
    <div className="field">
      {!hideLabel && (
        <label className="field-label" htmlFor={id}>
          {label}
        </label>
      )}
      {above !== undefined && (
        <div id={`${id}-above`} className="help above">
          {above}
        </div>
      )}
      <textarea
        ref={boxRef}
        id={id}
        className={
          isNumber ? "one-line is-number" : oneLine ? "one-line" : undefined
        }
        rows={oneLine ? 1 : rows}
        value={value}
        spellCheck={!oneLine}
        autoComplete="off"
        aria-label={hideLabel ? label : undefined}
        aria-invalid={error !== null}
        aria-describedby={about.length === 0 ? undefined : about.join(" ")}
        readOnly={locked}
        placeholder={placeholder}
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
      {below !== undefined && (
        <div id={`${id}-below`} className="help">
          {below}
        </div>
      )}
      <FieldError id={`${id}-error`} text={error} />
      {action}
      {warning !== undefined && (
        <div id={`${id}-warning`} className="help field-warning">
          {warning}
        </div>
      )}
      {count !== undefined && (
        <div
          id={`${id}-count`}
          className={over === true ? "help count over" : "help count"}
        >
          {count}
        </div>
      )}
      {saved != null && (
        <div id={`${id}-saved`} className="field-saved">
          {saved}
        </div>
      )}
      <Help>{help}</Help>
    </div>
  );
}

// A box for a secret: never shown, never filled in by the browser (V2.6 MCP5 B1).
export function SecretField({
  label,
  hideLabel = false,
  value,
  error,
  help,
  focusKey,
  boxRef,
  onChange,
}: {
  label: string;
  hideLabel?: boolean;
  value: string;
  error: ReactNode;
  help?: ReactNode;
  focusKey?: string;
  boxRef?: Ref<HTMLInputElement>;
  onChange: (value: string) => void;
}) {
  const id = useId();
  return (
    <div className="field">
      {!hideLabel && (
        <label className="field-label" htmlFor={id}>
          {label}
        </label>
      )}
      <input
        ref={boxRef}
        id={id}
        className="key-input"
        type="password"
        autoComplete="off"
        spellCheck={false}
        value={value}
        aria-label={hideLabel ? label : undefined}
        aria-invalid={error !== null}
        aria-describedby={error === null ? undefined : `${id}-error`}
        data-focus={focusKey}
        onPaste={(e) => {
          const pasted = e.clipboardData
            .getData("text/plain")
            .replaceAll("\r\n", "\n");
          // The box would join the lines without a word.
          if (pasted.trim().includes("\n")) {
            e.preventDefault();
            const { selectionStart, selectionEnd } = e.currentTarget;
            onChange(
              value.slice(0, selectionStart ?? 0) +
                pasted +
                value.slice(selectionEnd ?? value.length),
            );
          }
        }}
        onChange={(e) => {
          onChange(e.currentTarget.value);
        }}
      />
      <FieldError id={`${id}-error`} text={error} />
      <Help>{help}</Help>
    </div>
  );
}

// A box for text that is read by a machine, such as pasted JSON; `isPaste` tells a paste from typing (V2.6 MCP5).
export function CodeField({
  label,
  value,
  error,
  about,
  focusKey,
  onChange,
}: {
  label: string;
  value: string;
  error: string | null;
  about: string;
  focusKey: string;
  onChange: (value: string, isPaste: boolean) => void;
}) {
  const id = useId();
  return (
    <div className="field">
      <label className="field-label" htmlFor={id}>
        {label}
      </label>
      <textarea
        id={id}
        data-focus={focusKey}
        rows={value === "" ? 3 : 7}
        spellCheck={false}
        autoComplete="off"
        value={value}
        aria-invalid={error !== null}
        aria-describedby={error === null ? about : `${id}-error`}
        onChange={(e) => {
          const { inputType } = e.nativeEvent as InputEvent;
          onChange(e.currentTarget.value, inputType === "insertFromPaste");
        }}
      />
      <FieldError id={`${id}-error`} text={error} />
    </div>
  );
}

// V2.5 D10b PB1: a text whose lines are numbered and marked one by one; `lines` draws them behind it.
export function LinedText({
  lines,
  ...rest
}: ComponentProps<"textarea"> & { lines?: ReactNode }) {
  const field = <textarea rows={1} {...rest} />;
  return lines === undefined ? (
    field
  ) : (
    <div className="dream-lined">
      {lines}
      {field}
    </div>
  );
}

// V2.5 D10b CS3: a number as the user types it, with a button beside it.
export function TypedNumber({
  onEnter,
  ...rest
}: Omit<ComponentProps<"input">, "type"> & { onEnter: () => void }) {
  return (
    <input
      type="text"
      inputMode="numeric"
      {...rest}
      onKeyDown={(e) => {
        if (e.key === "Enter" && !e.nativeEvent.isComposing) {
          e.preventDefault();
          onEnter();
        }
      }}
    />
  );
}

// B2: words to look for, in the palette, the find bar and the search page.
export function TextBox({
  className,
  ...rest
}: Omit<ComponentProps<"input">, "type">) {
  return (
    <input
      type="text"
      className={className === undefined ? "text-box" : `text-box ${className}`}
      {...rest}
    />
  );
}

// pol6 RN2: a name typed in the place where it is shown.
export function NameBox(props: Omit<ComponentProps<"input">, "type">) {
  return (
    <input type="text" className="name-box" spellCheck={false} {...props} />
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
  hideLabel = false,
  options,
  value,
  error = null,
  help,
  locked = false,
  className = "",
  onPick,
}: {
  label: string;
  hideLabel?: boolean;
  options: { value: T; label: ReactNode; disabled?: boolean }[];
  value: T;
  error?: string | null;
  help?: ReactNode;
  locked?: boolean;
  className?: string;
  onPick: (value: T) => void;
}) {
  const name = useId();
  return (
    <fieldset className={`field choice ${className}`.trim()}>
      <legend className={hideLabel ? "sr-only" : "field-label"}>{label}</legend>
      <div className="choice-options">
        {options.map((o) => (
          <label key={o.value}>
            <input
              type="radio"
              name={name}
              checked={o.value === value}
              disabled={locked || (o.disabled ?? false)}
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
  disabled = false,
  about,
  onChange,
  children,
}: {
  checked: boolean;
  disabled?: boolean;
  about?: string;
  onChange: () => void;
  children: ReactNode;
}) {
  return (
    <label className="tick">
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        aria-describedby={about}
        onChange={onChange}
      />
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
