// The form's rows of arguments, variables and headers, and its box for a secret (V2.6 MCP5, pictures "b-").
import type { ReactNode } from "react";
import {
  type Fault,
  type Faults,
  type RowList,
  type ValueRow,
  keepsValue,
  nameField,
  newRow,
  valueField,
} from "../../model/serverForm";
import {
  SERVER_COPY,
  type ServerKey,
  serverText,
} from "../../model/serverCopy";
import { Button } from "../parts/Button";
import {
  FieldError,
  FieldGroup,
  SecretField,
  TextField,
  Tick,
} from "../parts/Field";
import { useRowFocus } from "../parts/Entry";
import { Say } from "./Say";

export function faultText(fault: Fault | undefined): ReactNode {
  return fault === undefined ? null : (
    <Say k={fault.key} fill={fault.filling ?? {}} />
  );
}

// A value svapna has: only that it is there, and the ways to change it.
export function SavedValue({
  label,
  text = SERVER_COPY["edit.saved"],
  children,
}: {
  label?: string;
  text?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="field">
      {label !== undefined && <span className="field-label">{label}</span>}
      <div className="ts-saved">
        <span>{text}</span>
        {children}
      </div>
    </div>
  );
}

const WORDS: Record<
  RowList,
  { title: ServerKey; help: ServerKey[]; add: ServerKey }
> = {
  args: { title: "form.args", help: ["form.argsHelp"], add: "form.addArg" },
  env: { title: "form.env", help: ["form.envHelp"], add: "form.addEnv" },
  headers: {
    title: "form.headers",
    help: ["form.headersHelp", "form.envHelp"],
    add: "form.addHeader",
  },
};

export function Values({
  list,
  rows,
  isMoved,
  faults,
  onChange,
}: {
  list: RowList;
  rows: readonly ValueRow[];
  isMoved: boolean;
  faults: Faults;
  onChange: (rows: readonly ValueRow[]) => void;
}) {
  const [ref, focusRow] = useRowFocus();
  const words = WORDS[list];
  const isNamed = list !== "args";
  const labelOf = (i: number) =>
    isNamed
      ? SERVER_COPY["form.envValue"]
      : serverText("form.arg", { n: i + 1 });
  const patch = (id: number, change: Partial<ValueRow>) => {
    onChange(rows.map((row) => (row.id === id ? { ...row, ...change } : row)));
  };
  const valueBox = (row: ValueRow, i: number) => {
    const props = {
      label: labelOf(i),
      hideLabel: !isNamed,
      value: row.value,
      error: faultText(faults.get(valueField(list, row.id))),
      focusKey: `value-${String(row.id)}`,
      onChange: (value: string) => {
        patch(row.id, { value });
      },
    };
    if (keepsValue(row, list, isMoved)) {
      return (
        <SavedValue {...(isNamed ? { label: labelOf(i) } : {})}>
          <Button
            aria-label={`${SERVER_COPY["edit.newValue"]}: ${isNamed ? row.name : labelOf(i)}`}
            onClick={() => {
              focusRow(`value-${String(row.id)}`);
              patch(row.id, { kept: null, value: "" });
            }}
          >
            {SERVER_COPY["edit.newValue"]}
          </Button>
        </SavedValue>
      );
    }
    return row.isSecret ? <SecretField {...props} /> : <TextField {...props} />;
  };
  return (
    <FieldGroup
      title={SERVER_COPY[words.title]}
      help={words.help.map((key) => SERVER_COPY[key]).join(" ")}
      ref={ref}
    >
      <div className="ts-vals">
        {rows.map((row, i) => (
          <div key={row.id} className={isNamed ? "ts-val labels" : "ts-val"}>
            {isNamed ? (
              <div className="ts-val-name">
                <TextField
                  label={SERVER_COPY["form.envName"]}
                  value={row.name}
                  error={faultText(faults.get(nameField(list, row.id)))}
                  focusKey={`name-${String(row.id)}`}
                  onChange={(name) => {
                    patch(row.id, { name });
                  }}
                />
              </div>
            ) : (
              <span className="no" aria-hidden="true">
                {i + 1}
              </span>
            )}
            {valueBox(row, i)}
            <div className="end">
              <Tick
                checked={row.isSecret}
                onChange={() => {
                  // A saved secret never turns into plain text, so its box starts empty.
                  patch(row.id, {
                    isSecret: !row.isSecret,
                    ...(row.kept === null ? {} : { value: "" }),
                  });
                }}
              >
                {SERVER_COPY["form.secret"]}
              </Tick>
              <Button
                kind="ghost"
                className="flush-end"
                data-focus={`remove-${String(row.id)}`}
                aria-label={`${SERVER_COPY["form.remove"]}: ${isNamed && row.name !== "" ? row.name : labelOf(i)}`}
                onClick={() => {
                  const next = rows[i + 1] ?? rows[i - 1];
                  focusRow(
                    ...(next === undefined
                      ? []
                      : [`remove-${String(next.id)}`]),
                    "add",
                  );
                  onChange(rows.filter((one) => one.id !== row.id));
                }}
              >
                {SERVER_COPY["form.remove"]}
              </Button>
            </div>
          </div>
        ))}
      </div>
      <FieldError text={faultText(faults.get(list))} />
      <Button
        data-focus="add"
        onClick={() => {
          const row = newRow({ isSecret: isNamed });
          focusRow(`${isNamed ? "name" : "value"}-${String(row.id)}`);
          onChange([...rows, row]);
        }}
      >
        {SERVER_COPY[words.add]}
      </Button>
    </FieldGroup>
  );
}
