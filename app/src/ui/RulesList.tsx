// The settings page's Rules section: the project's rules with Remove, Add for deny and ask rules only, and what is built in (O9 R).
import { useState } from "react";
import type { RuleClass } from "../generated/RuleClass";
import type { RuleView } from "../generated/RuleView";
import { AUTO_COPY, RULES_LIST_COPY } from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { RulesLine } from "./Chrome";
import { Confirm } from "./Confirm";
import { Choice, FieldError, TextField } from "./Fields";

function madeOn(createdAt: string | null | undefined): string {
  const at = new Date(createdAt ?? "");
  return Number.isNaN(at.getTime())
    ? ""
    : at.toLocaleDateString(undefined, { dateStyle: "medium" });
}

function RuleRow({
  store,
  projectId,
  rule,
  disabled,
}: {
  store: AppStore;
  projectId: string;
  rule: RuleView;
  disabled: boolean;
}) {
  const [confirming, setConfirming] = useState(false);
  const evidence = useAppState(store, (s) => s.autoAvailability !== "off");
  const allow = rule.verdict === "allow";
  return (
    <>
      <tr>
        <td>
          <code>
            <Escaped text={rule.display} />
          </code>
          {allow && evidence && <> {AUTO_COPY.evidence}</>}
          {rule.interpreter !== null && (
            <div className="help">
              {RULES_LIST_COPY.interpreter[0]}
              <code>
                <Escaped text={rule.interpreter} />
              </code>
              {RULES_LIST_COPY.interpreter[1]}
            </div>
          )}
        </td>
        <td>
          {typeof rule.exact === "boolean" &&
            (rule.exact ? RULES_LIST_COPY.exact : RULES_LIST_COPY.prefix)}
        </td>
        <td>{madeOn(rule.createdAt)}</td>
        <td>
          <button
            type="button"
            className="ghost"
            disabled={disabled || confirming}
            onClick={() => {
              setConfirming(true);
            }}
          >
            {RULES_LIST_COPY.remove}
          </button>
        </td>
      </tr>
      {confirming && (
        <tr>
          <td colSpan={4}>
            <Confirm
              label={RULES_LIST_COPY.remove}
              text={
                allow
                  ? RULES_LIST_COPY.confirmAllow
                  : RULES_LIST_COPY.confirmOther
              }
              confirm={RULES_LIST_COPY.remove}
              cancel={RULES_LIST_COPY.cancel}
              disabled={disabled}
              onConfirm={() => {
                setConfirming(false);
                void store.removeRule(projectId, rule.ruleId);
              }}
              onClose={() => {
                setConfirming(false);
              }}
            />
          </td>
        </tr>
      )}
    </>
  );
}

// R5, N5: Allow is never offered, and the command goes as typed.
function AddRule({
  store,
  projectId,
  disabled,
}: {
  store: AppStore;
  projectId: string;
  disabled: boolean;
}) {
  const [verdict, setVerdict] = useState<"deny" | "ask">("deny");
  const [ruleClass, setRuleClass] = useState<RuleClass>("shell");
  const [pattern, setPattern] = useState("");
  const error = useAppState(store, () => store.rulesForm(projectId).error);
  const add = () => {
    if (disabled) {
      return;
    }
    void store
      .addRule(projectId, {
        verdict,
        class: ruleClass,
        ...(ruleClass === "shell" ? { command: pattern } : { glob: pattern }),
      })
      .then((added) => {
        if (added) {
          setPattern("");
        }
      });
  };
  return (
    <div className="field" role="group" aria-label={RULES_LIST_COPY.addTitle}>
      <h3>{RULES_LIST_COPY.addTitle}</h3>
      <div className="rule-choices">
        <Choice
          label={RULES_LIST_COPY.rule}
          options={[
            { value: "deny", label: RULES_LIST_COPY.deny },
            { value: "ask", label: RULES_LIST_COPY.ask },
          ]}
          value={verdict}
          onPick={setVerdict}
        />
        <Choice
          label={RULES_LIST_COPY.class}
          options={[
            { value: "read", label: RULES_LIST_COPY.read },
            { value: "write", label: RULES_LIST_COPY.write },
            { value: "shell", label: RULES_LIST_COPY.shell },
          ]}
          value={ruleClass}
          onPick={setRuleClass}
        />
      </div>
      <TextField
        label={
          ruleClass === "shell" ? RULES_LIST_COPY.command : RULES_LIST_COPY.glob
        }
        value={pattern}
        error={error?.at === "pattern" ? error.text : null}
        onChange={setPattern}
        onEnter={add}
      />
      <button type="button" disabled={disabled} onClick={add}>
        {RULES_LIST_COPY.add}
      </button>
      {error?.at === "add" && <FieldError text={error.text} />}
      <p className="help">{RULES_LIST_COPY.addHelp}</p>
    </div>
  );
}

export function RulesSection({
  store,
  projectId,
}: {
  store: AppStore;
  projectId: string;
}) {
  const list = useAppState(store, (s) => s.rulesLists[projectId]);
  const status = useAppState(store, (s) => s.rules[projectId]);
  const error = useAppState(store, () => store.rulesForm(projectId).error);
  const busy = useAppState(store, () => store.rulesForm(projectId).busy);
  const held = useAppState(store, () => store.rulesHeld(projectId));
  const connected = useAppState(store, (s) => s.connection === "connected");
  const disabled = !connected || busy || held || list === undefined;
  return (
    <section>
      <h2 data-section="rules" tabIndex={-1}>
        {RULES_LIST_COPY.title}
      </h2>
      {status !== undefined && <RulesLine store={store} status={status} />}
      {list !== undefined && list.rules.length > 0 && (
        <table className="rules-table">
          <thead>
            <tr>
              <th scope="col">{RULES_LIST_COPY.rule}</th>
              <th scope="col">{RULES_LIST_COPY.match}</th>
              <th scope="col">{RULES_LIST_COPY.added}</th>
              <td />
            </tr>
          </thead>
          <tbody>
            {list.rules.map((rule) => (
              <RuleRow
                key={rule.ruleId}
                store={store}
                projectId={projectId}
                rule={rule}
                disabled={disabled}
              />
            ))}
          </tbody>
        </table>
      )}
      {list?.rules.length === 0 && list.state !== "unreadable" && (
        <p className="help">{RULES_LIST_COPY.none}</p>
      )}
      {(error?.at === "list" || error?.at === "load") && (
        <FieldError text={error.text} />
      )}
      <AddRule store={store} projectId={projectId} disabled={disabled} />
      <div className="field">
        <h3>{RULES_LIST_COPY.builtIn}</h3>
        <ul className="help">
          {RULES_LIST_COPY.builtInLines.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      </div>
    </section>
  );
}
