// The card for project settings changed outside svapna or that svapna can't read, on every surface that waits on them (O9 H).
import type { ConfigChange } from "../generated/ConfigChange";
import type { ConfigProblem } from "../generated/ConfigProblem";
import { type ChangeLine, changeLines } from "../model/config";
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

function Whole({ change, value }: { change: ConfigChange; value: string }) {
  return (
    <>
      {change.change === "added"
        ? HELD_CONFIG_COPY.added
        : HELD_CONFIG_COPY.removed}
      {CONFIG_FIELD_LABEL[change.field] ?? <Escaped text={change.field} />}
      {": "}
      <code>
        <Escaped text={value} />
      </code>
    </>
  );
}

// H3: a knob, a glob, a check by attribute, or the checks' order, by its label and never its raw name.
function Change({ line: { first: c, attributes } }: { line: ChangeLine }) {
  if (c.attribute === "order") {
    return <li>{HELD_CONFIG_COPY.reordered}</li>;
  }
  if (attributes.length > 0) {
    return (
      <li>
        <Whole change={c} value={c.check ?? ""} />
        <ul>
          {attributes.map((a) => (
            <li key={a.attribute}>
              <Attribute name={a.attribute} />
              {": "}
              <Value field={c.field} text={a.after ?? a.before} />
            </li>
          ))}
        </ul>
      </li>
    );
  }
  if (c.change !== "changed") {
    return (
      <li>
        <Whole change={c} value={c.after ?? c.before ?? ""} />
      </li>
    );
  }
  return (
    <li>
      {typeof c.check === "string" ? (
        <>
          <code>
            <Escaped text={c.check} />
          </code>
          {": "}
          <Attribute name={c.attribute} />{" "}
        </>
      ) : (
        <>
          {CONFIG_FIELD_LABEL[c.field] ?? <Escaped text={c.field} />}
          {": "}
        </>
      )}
      <Value field={c.field} text={c.before} />
      {" → "}
      <Value field={c.field} text={c.after} />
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

// H2: under the status line, one line and the way to the card, never the changes or Acknowledge.
export function HeldConfigLine({
  store,
  projectId,
}: {
  store: AppStore;
  projectId: string;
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
  return (
    <div className="notice held-config">
      {unreadable
        ? HELD_CONFIG_COPY.unreadableBefore
        : HELD_CONFIG_COPY.changedBefore}
      <code>
        <Escaped text={project} />
      </code>
      {unreadable ? "." : HELD_CONFIG_COPY.waits}{" "}
      <button
        type="button"
        onClick={() => {
          store.openSettings(projectId);
        }}
      >
        {HELD_CONFIG_COPY.open}
      </button>
    </div>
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
      <div className="notice held-config">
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
      </div>
    );
  }
  const lines = changeLines(status.changes ?? []);
  const stale = ack?.stale?.hash === status.hash;
  return (
    <div className="notice held-config">
      {HELD_CONFIG_COPY.changedBefore}
      {name}
      {HELD_CONFIG_COPY.changedAfter}
      {lines.length === 0 ? (
        <div>{HELD_CONFIG_COPY.nothing}</div>
      ) : (
        <ul className="held-changes">
          {lines.map((line, i) => (
            <Change key={i} line={line} />
          ))}
        </ul>
      )}
      {stale && <div>{HELD_CONFIG_COPY.again}</div>}
      <button
        type="button"
        disabled={!connected || stale || ack?.busy === true}
        onClick={() => {
          void store.acknowledgeConfig(projectId);
        }}
      >
        {HELD_CONFIG_COPY.acknowledge}
      </button>
      {ack?.error != null && <div className="rules-error">{ack.error}</div>}
    </div>
  );
}
