// The settings page's Rules section: the project's rules with Remove, Add for deny and ask rules only, and what is built in (O9 R).
import { useState } from "react";
import type { OutsideRuleView } from "../generated/OutsideRuleView";
import type { RuleClass } from "../generated/RuleClass";
import type { RuleVerdict } from "../generated/RuleVerdict";
import type { RuleView } from "../generated/RuleView";
import { AUTO_COPY, RULES_LIST_COPY } from "../model/copy";
import { SERVER_COPY } from "../model/serverCopy";
import { type AppStore, useAppState } from "../model/store";
import { Escaped, Named } from "./AskCard";
import { RulesLine } from "./Chrome";
import { Confirm } from "./Confirm";
import { Button } from "./parts/Button";
import { Say } from "./servers/Say";
import { Choice, FieldError, FieldGroup, TextField } from "./parts/Field";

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
  outside,
}: {
  store: AppStore;
  projectId: string;
  rule: RuleView;
  disabled: boolean;
  outside?: OutsideRuleView;
}) {
  const [confirming, setConfirming] = useState(false);
  const evidence = useAppState(store, (s) => s.autoAvailability !== "off");
  const allow = rule.verdict === "allow";
  return (
    <>
      <tr>
        {outside !== undefined ? (
          <OutsideCells rule={outside} verdict={rule.verdict} />
        ) : (
          <>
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
          </>
        )}
        <td className={outside === undefined ? undefined : "fact"}>
          {madeOn(rule.createdAt)}
        </td>
        <td>
          <Button
            kind="ghost"
            className={outside === undefined ? "" : "flush-end"}
            disabled={disabled || confirming}
            onClick={() => {
              setConfirming(true);
            }}
          >
            {RULES_LIST_COPY.remove}
          </Button>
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

const RESTS = {
  changed: "rules.restsChanged",
  noRecord: "rules.restsRecord",
} as const;

function OutsideCells({
  rule,
  verdict,
}: {
  rule: OutsideRuleView;
  verdict: RuleVerdict;
}) {
  const note =
    rule.rests != null ? (
      SERVER_COPY[RESTS[rule.rests]]
    ) : rule.isUnknown ? (
      <Say
        k="rules.unknown"
        fill={{ server: <Named text={rule.server ?? ""} /> }}
      />
    ) : null;
  return (
    <>
      <td>
        {rule.tool == null ? (
          SERVER_COPY["rules.every"]
        ) : (
          <code>
            <Named text={rule.tool} />
          </code>
        )}
        {note !== null && <div className="help">{note}</div>}
      </td>
      <td className="fact">{SERVER_COPY[`rules.${verdict}`]}</td>
    </>
  );
}

interface ServerRules {
  id: string;
  first: OutsideRuleView;
  rules: { rule: RuleView; outside: OutsideRuleView }[];
}

// By server, in the order of the file.
function byServer(rules: readonly RuleView[]): ServerRules[] {
  const groups = new Map<string, ServerRules>();
  for (const rule of rules) {
    const { outside } = rule;
    if (outside != null) {
      const id = outside.serverId;
      const group = groups.get(id) ?? { id, first: outside, rules: [] };
      group.rules.push({ rule, outside });
      groups.set(id, group);
    }
  }
  return [...groups.values()];
}

// V2.6 MCP5 D7: what the user said of MCP tools.
function OutsideRules({
  store,
  projectId,
  rules,
  disabled,
}: {
  store: AppStore;
  projectId: string;
  rules: readonly RuleView[];
  disabled: boolean;
}) {
  return (
    <>
      <h3 className="out-group">{SERVER_COPY["rules.title"]}</h3>
      <p className="help">{SERVER_COPY["rules.help"]}</p>
      <table className="rules-table out-rules">
        <thead>
          <tr>
            <th scope="col">{SERVER_COPY["rules.tool"]}</th>
            <th scope="col">{SERVER_COPY["rules.rule"]}</th>
            <th scope="col">{RULES_LIST_COPY.added}</th>
            <td />
          </tr>
        </thead>
        {byServer(rules).map(({ id, first, rules: own }) => (
          <tbody key={id}>
            <tr>
              <th colSpan={4} scope="rowgroup">
                {first.serverState === "gone" || first.server == null ? (
                  <>
                    {SERVER_COPY["rules.gone"]}{" "}
                    <code>
                      <Named text={id} />
                    </code>
                    <div className="help">{SERVER_COPY["rules.goneHelp"]}</div>
                  </>
                ) : (
                  <>
                    <Named text={first.server} />
                    {first.serverState === "off" && (
                      <div className="help">{SERVER_COPY["rules.off"]}</div>
                    )}
                  </>
                )}
              </th>
            </tr>
            {own.map(({ rule, outside }) => (
              <RuleRow
                key={rule.ruleId}
                store={store}
                projectId={projectId}
                rule={rule}
                outside={outside}
                disabled={disabled}
              />
            ))}
          </tbody>
        ))}
      </table>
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
    <FieldGroup title={RULES_LIST_COPY.addTitle}>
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
      <Button disabled={disabled} onClick={add}>
        {RULES_LIST_COPY.add}
      </Button>
      {error?.at === "add" && <FieldError text={error.text} />}
      <p className="help">{RULES_LIST_COPY.addHelp}</p>
    </FieldGroup>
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
  const plain = (list?.rules ?? []).filter((rule) => rule.outside == null);
  const outside = (list?.rules ?? []).filter((rule) => rule.outside != null);
  return (
    <section>
      <h2 data-section="rules" tabIndex={-1}>
        {RULES_LIST_COPY.title}
      </h2>
      {status !== undefined && <RulesLine store={store} status={status} />}
      {plain.length > 0 && (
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
            {plain.map((rule) => (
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
      {outside.length > 0 && (
        <OutsideRules
          store={store}
          projectId={projectId}
          rules={outside}
          disabled={disabled}
        />
      )}
      {(error?.at === "list" || error?.at === "load") && (
        <FieldError text={error.text} />
      )}
      <AddRule store={store} projectId={projectId} disabled={disabled} />
      <div className="field-group">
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
