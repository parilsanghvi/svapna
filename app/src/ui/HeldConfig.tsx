// Project settings changed outside svapna or that svapna can't read: the settings page's card, and one line on every other surface that waits on them (O9 H, UI-1 HC).
import type { ConfigChange } from "../generated/ConfigChange";
import type { ConfigProblem } from "../generated/ConfigProblem";
import { type ChangeGroup, changeGroups } from "../model/config";
import {
  CHECK_ATTRIBUTE_LABEL,
  CONFIG_FIELD_LABEL,
  CONFIG_PROBLEM_COPY,
  CONFIG_PROBLEM_UNKNOWN,
  HELD_CONFIG_COPY,
  knobValueCopy,
} from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { folderOf } from "./Chrome";
import { Button } from "./parts/Button";
import { Notice } from "./parts/Notice";
import { Panel } from "./parts/Panel";
import { CopyButton } from "./Workspace";

function Value({
  field,
  text,
}: {
  field: string;
  text: string | null | undefined;
}) {
  if (typeof text !== "string") {
    return null;
  }
  const knob = knobValueCopy(field, text);
  return knob !== null ? (
    <>{knob}</>
  ) : (
    <code>
      <Escaped text={text} />
    </code>
  );
}

function Attribute({ name }: { name: string | null | undefined }) {
  return <>{CHECK_ATTRIBUTE_LABEL[name ?? ""] ?? ""}</>;
}

function Field({ change }: { change: ConfigChange }) {
  const label = CONFIG_FIELD_LABEL[change.field];
  return label === undefined ? null : (
    <>
      {label}
      {": "}
    </>
  );
}

function FromTo({ change: c }: { change: ConfigChange }) {
  return (
    <>
      <Value field={c.field} text={c.before} />
      {" → "}
      <Value field={c.field} text={c.after} />
    </>
  );
}

// H3: a knob, a glob, a check by attribute, or the checks' order, by its label and never its raw name.
function What({ first: c, entries }: ChangeGroup) {
  if (c.attribute === "order") {
    return <>{HELD_CONFIG_COPY.reordered}</>;
  }
  const check = typeof c.check === "string" ? c.check : null;
  if (c.change !== "added" && c.change !== "removed") {
    if (check === null) {
      return (
        <>
          <Field change={c} />
          <FromTo change={c} />
        </>
      );
    }
    return (
      <>
        <code>
          <Escaped text={check} />
        </code>
        {": "}
        {entries.length === 1 && (
          <>
            <Attribute name={c.attribute} /> <FromTo change={c} />
          </>
        )}
      </>
    );
  }
  const whole = check ?? c.after ?? c.before ?? "";
  return (
    <>
      {c.change === "added" ? HELD_CONFIG_COPY.added : HELD_CONFIG_COPY.removed}
      <Field change={c} />
      <code>
        <Escaped text={whole} />
      </code>
    </>
  );
}

function Change({ group }: { group: ChangeGroup }) {
  const { first, entries, loosens, runs } = group;
  const changed = first.change !== "added" && first.change !== "removed";
  const listed =
    typeof first.check === "string" &&
    first.attribute !== "order" &&
    (!changed || entries.length > 1);
  return (
    <li>
      <What {...group} />
      {loosens && (
        <>
          {" "}
          <span className="mark">{HELD_CONFIG_COPY.loosens}</span>
        </>
      )}
      {runs && (
        <>
          {" "}
          <span className="mark">{HELD_CONFIG_COPY.runs}</span>
        </>
      )}
      {listed && (
        <ul>
          {entries.map((c, i) => (
            <li key={i}>
              <Attribute name={c.attribute} />
              {changed ? " " : ": "}
              {changed ? (
                <FromTo change={c} />
              ) : (
                <Value field={c.field} text={c.after ?? c.before} />
              )}
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

function Problem({ problem }: { problem: ConfigProblem | null | undefined }) {
  const kind = problem?.kind ?? "io";
  const field = problem?.field;
  return (
    <>
      {typeof field === "string" &&
        (kind === "wrongType" || kind === "invalidValue") && (
          <>
            <code>
              <Escaped text={field} />
            </code>{" "}
          </>
        )}
      {CONFIG_PROBLEM_COPY[kind] ?? CONFIG_PROBLEM_UNKNOWN}
    </>
  );
}

function OpenSettings({
  store,
  projectId,
}: {
  store: AppStore;
  projectId: string;
}) {
  return (
    <Button
      onClick={() => {
        store.openSettings(projectId);
      }}
    >
      {HELD_CONFIG_COPY.open}
    </Button>
  );
}

// H2 under the status line, or HC1 above a composer and at the draft form's top: the way to the card, never the changes or Acknowledge.
export function HeldConfigLine({
  store,
  projectId,
  place,
}: {
  store: AppStore;
  projectId: string;
  place: "status" | "pane";
}) {
  const state = useAppState(
    store,
    (s) => s.projectConfigs[projectId]?.status.state,
  );
  const project = useAppState(store, () => folderOf(store, projectId));
  if (state === undefined || state === "ok") {
    return null;
  }
  const unreadable = state === "unreadable";
  const pane = place === "pane";
  const after = unreadable
    ? pane
      ? HELD_CONFIG_COPY.chatUnreadable
      : "."
    : pane
      ? HELD_CONFIG_COPY.chatChanged
      : HELD_CONFIG_COPY.waits;
  return (
    <Notice
      kind={unreadable ? "problem" : "needs"}
      className="held-line"
      actions={<OpenSettings store={store} projectId={projectId} />}
    >
      {unreadable
        ? HELD_CONFIG_COPY.unreadableBefore
        : HELD_CONFIG_COPY.changedBefore}
      <code>
        <Escaped text={project} />
      </code>
      {after}
    </Notice>
  );
}

export function HeldConfig({
  store,
  projectId,
}: {
  store: AppStore;
  projectId: string;
}) {
  const status = useAppState(store, (s) => s.projectConfigs[projectId]?.status);
  const ack = useAppState(store, (s) => s.configAcks[projectId]);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const project = useAppState(store, () => folderOf(store, projectId));
  if (status === undefined || status.state === "ok") {
    return null;
  }
  const name = (
    <code>
      <Escaped text={project} />
    </code>
  );
  if (status.state === "unreadable") {
    return (
      <Panel kind="problem" className="held-config">
        {HELD_CONFIG_COPY.unreadableBefore}
        {name}
        {HELD_CONFIG_COPY.unreadableIn}
        <code>
          <Escaped text={status.file} />
        </code>
        {": "}
        <Problem problem={status.problem} />
        {HELD_CONFIG_COPY.unreadableAfter}
        <CopyButton text={status.file} />
      </Panel>
    );
  }
  const groups = changeGroups(status.changes ?? []);
  const marked = groups.filter((g) => g.loosens || g.runs).length;
  const stale = ack?.stale?.hash === status.hash;
  return (
    <Panel kind="needs" className="held-config">
      <div className="held-text">
        {HELD_CONFIG_COPY.changedBefore}
        {name}
        {HELD_CONFIG_COPY.changedAfter}
      </div>
      {groups.length > 1 && (
        <div className="held-count">
          {HELD_CONFIG_COPY.count(groups.length, marked)}
        </div>
      )}
      {groups.length === 0 ? (
        <div>{HELD_CONFIG_COPY.nothing}</div>
      ) : (
        <ul className="held-changes">
          {groups.map((group, i) => (
            <Change key={i} group={group} />
          ))}
        </ul>
      )}
      {stale && <div>{HELD_CONFIG_COPY.again}</div>}
      <div className="actions">
        <Button
          disabled={!connected || stale || ack?.busy === true}
          onClick={() => {
            void store.acknowledgeConfig(projectId);
          }}
        >
          {HELD_CONFIG_COPY.acknowledge}
        </Button>
      </div>
      {ack?.error != null && <div className="rules-error">{ack.error}</div>}
    </Panel>
  );
}
