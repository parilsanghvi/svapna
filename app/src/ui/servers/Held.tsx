// A change of the server list that svapna didn't make, or a list it can't read (V2.6 MCP5, pictures "a-held", "a-missing", "a-unreadable").
import { type RefObject, useEffect, useState } from "react";
import type { ToolServerChange } from "../../generated/ToolServerChange";
import type { ToolServerEnv } from "../../generated/ToolServerEnv";
import type { ToolServersFault } from "../../generated/ToolServersFault";
import type { ToolServersStatus } from "../../generated/ToolServersStatus";
import type { ToolServerView } from "../../generated/ToolServerView";
import { SERVER_COPY, type ServerKey, countText } from "../../model/serverCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped, Named } from "../AskCard";
import { Button } from "../parts/Button";
import { FieldError } from "../parts/Field";
import { Notice } from "../parts/Notice";
import { Panel } from "../parts/Panel";
import { CopyButton } from "../Workspace";
import { Pair } from "./Pair";
import { folderName, placeOf } from "./Row";
import { Say } from "./Say";
import { SetupFacts, shownValue } from "./Setup";

const FAULT: Record<ToolServersFault, ServerKey> = {
  cannotOpen: "bad.cannotOpen",
  empty: "bad.empty",
  notToml: "bad.notToml",
  otherVersion: "bad.otherVersion",
  badEntry: "bad.badEntry",
  tooLarge: "bad.tooLarge",
};

// The list file is gone, so everything in it counts as removed.
export const isMissing = (status: ToolServersStatus): boolean =>
  status.state === "changedOutside" && status.hash === "missing";

function Place({
  server,
  folder,
}: {
  server: ToolServerView;
  folder: string | null | undefined;
}) {
  if (server.allProjects) {
    return SERVER_COPY["more.all"];
  }
  return folder == null ? (
    SERVER_COPY["held.unknownProject"]
  ) : (
    <Say
      k="more.only"
      fill={{ project: <Escaped text={folderName(folder)} oneLine /> }}
    />
  );
}

const named = (values: readonly ToolServerEnv[]): string =>
  values.map(({ name, value }) => `${name} = ${shownValue(value)}`).join("\n");

const linesOf = (server: ToolServerView): [ServerKey, string][] => {
  const { setup } = server;
  const common: [ServerKey, string][] = [
    ["held.name", server.name],
    ["held.wasOn", SERVER_COPY[server.on ? "held.on" : "held.off"]],
    [
      "held.where",
      server.allProjects
        ? SERVER_COPY["more.all"]
        : (server.projectFolder ?? SERVER_COPY["held.unknownProject"]),
    ],
  ];
  if (setup.kind === "program") {
    return [
      ...common,
      ["more.command", setup.command],
      ["more.args", setup.args.map(shownValue).join("\n")],
      ["more.env", named(setup.env)],
    ];
  }
  const hidden = setup.addressRest
    ? `${setup.addressSecret ? "" : "?"}${SERVER_COPY["more.hidden"]}`
    : "";
  return [
    ...common,
    ["more.address", `${setup.address}${hidden}`],
    ["form.header", setup.header],
    ["more.headers", named(setup.headers)],
  ];
};

// The saved values by their place; which value it is, svapna only knows by an id.
function secretsOf({ setup }: ToolServerView): Map<string, string> {
  const secrets = new Map<string, string>();
  const put = (place: string, kept: { valueId: string } | null | undefined) => {
    if (kept != null) {
      secrets.set(place, kept.valueId);
    }
  };
  const values =
    setup.kind === "service"
      ? setup.headers
      : [
          ...setup.args.map((value, i) => ({
            name: `arg ${String(i)}`,
            value,
          })),
          ...setup.env,
        ];
  if (setup.kind === "service") {
    put("", setup.key);
    put("rest", setup.addressRest);
  }
  for (const { name, value } of values) {
    put(`${name}=`, "kept" in value ? value.kept : null);
  }
  return secrets;
}

function hasOtherSecret(before: ToolServerView, after: ToolServerView) {
  const now = secretsOf(after);
  return [...secretsOf(before)].some(
    ([place, id]) => now.has(place) && now.get(place) !== id,
  );
}

function Differences({
  before,
  after,
}: {
  before: ToolServerView;
  after: ToolServerView;
}) {
  const was = new Map(linesOf(before));
  const now = new Map(linesOf(after));
  const keys = [...new Set([...was.keys(), ...now.keys()])].filter(
    (key) => was.get(key) !== now.get(key),
  );
  const side = (lines: ReadonlyMap<ServerKey, string>, key: ServerKey) => {
    const text = lines.get(key) ?? "";
    return text === "" ? null : text;
  };
  return (
    <>
      {keys.map((key) => (
        <Pair
          key={key}
          what={SERVER_COPY[key]}
          before={side(was, key)}
          now={side(now, key)}
        />
      ))}
      {(keys.length === 0 || hasOtherSecret(before, after)) && (
        <p>{SERVER_COPY["held.hiddenPart"]}</p>
      )}
    </>
  );
}

const KIND = {
  added: "held.added",
  removed: "held.removed",
  changed: "held.changed",
} as const;

function Change({ change }: { change: ToolServerChange }) {
  const { before, after, projectFolder, deletesKeys } = change;
  const server = after ?? before;
  if (server == null) {
    return null;
  }
  return (
    <div className="ts-change">
      <h3>
        <Named text={(before ?? server).name} />{" "}
        <span className="kind">
          · {SERVER_COPY[KIND[change.change]]} ·{" "}
          <Place server={server} folder={projectFolder} />
        </span>
      </h3>
      {before != null && after != null ? (
        <Differences before={before} after={after} />
      ) : (
        <dl className="memory-facts">
          <SetupFacts setup={server.setup} hasKeyFact={false} />
        </dl>
      )}
      {after?.setup.kind === "program" && <p>{SERVER_COPY["held.runs"]}</p>}
      {deletesKeys && <p>{SERVER_COPY["held.keyGoes"]}</p>}
    </div>
  );
}

function AllGone({ changes }: { changes: readonly ToolServerChange[] }) {
  return (
    <div className="ts-change">
      <ul className="ts-gone">
        {changes.map(
          ({ serverId, before, projectFolder }) =>
            before != null && (
              <li key={serverId}>
                <Named text={before.name} />{" "}
                <span className="kind">
                  · <Escaped text={placeOf(before)} oneLine /> ·{" "}
                  <Place server={before} folder={projectFolder} />
                </span>
              </li>
            ),
        )}
      </ul>
      {changes.some((change) => change.deletesKeys) && (
        <p>{SERVER_COPY["held.keysGo"]}</p>
      )}
    </div>
  );
}

export function HeldChange({
  store,
  status,
  acceptRef,
}: {
  store: AppStore;
  status: ToolServersStatus;
  acceptRef: RefObject<HTMLButtonElement | null>;
}) {
  const isAgain = useAppState(store, (s) => s.servers.isChangedAgain);
  const { isBusy, error } = useAppState(store, (s) => s.servers.decision);
  const isConnected = useAppState(store, (s) => s.connection === "connected");
  const changes = status.changes ?? [];
  const isGone = isMissing(status);
  return (
    <Panel kind="needs" className="ts-held">
      <h2 tabIndex={-1} data-held>
        {SERVER_COPY["held.title"]}
      </h2>
      {isGone && <p className="panel-note">{SERVER_COPY["held.missing"]}</p>}
      <p className="panel-note">{SERVER_COPY["held.lead"]}</p>
      {isAgain && (
        <p className="panel-note" role="status">
          <strong>{SERVER_COPY["held.again"]}</strong>
        </p>
      )}
      {changes.length === 0 ? (
        <p>{SERVER_COPY["held.onlyForm"]}</p>
      ) : isGone ? (
        <AllGone changes={changes} />
      ) : (
        changes.map((change) => (
          <Change key={change.serverId} change={change} />
        ))
      )}
      <div className="ts-decide">
        <p>{SERVER_COPY["held.acceptAbove"]}</p>
        <Button
          ref={acceptRef}
          disabled={!isConnected || isBusy}
          onClick={() => {
            void store.mcp.decide(true);
          }}
        >
          {SERVER_COPY["held.accept"]}
        </Button>
      </div>
      <FieldError text={error} />
    </Panel>
  );
}

// The bar below a held change: the safe way out is always in view, and the way down to Accept while Accept isn't.
export function HeldBar({
  store,
  status,
  acceptRef,
}: {
  store: AppStore;
  status: ToolServersStatus;
  acceptRef: RefObject<HTMLButtonElement | null>;
}) {
  const [isAcceptInView, setIsAcceptInView] = useState(false);
  const isBusy = useAppState(store, (s) => s.servers.decision.isBusy);
  const isConnected = useAppState(store, (s) => s.connection === "connected");
  useEffect(() => {
    const accept = acceptRef.current;
    if (accept === null || typeof IntersectionObserver === "undefined") {
      return undefined;
    }
    const watch = new IntersectionObserver(
      ([entry]) => {
        setIsAcceptInView(entry !== undefined && entry.intersectionRatio >= 1);
      },
      { threshold: 1 },
    );
    watch.observe(accept);
    return () => {
      watch.disconnect();
    };
  }, [acceptRef]);
  return (
    <footer className="save-bar">
      <div className="save-bar-inner">
        {status.canPutBack && (
          <p className="help">
            {
              SERVER_COPY[
                isMissing(status) ? "held.backMissing" : "held.backHelp"
              ]
            }
          </p>
        )}
        <div className="actions">
          {status.canPutBack && (
            <Button
              disabled={!isConnected || isBusy}
              onClick={() => {
                void store.mcp.decide(false);
              }}
            >
              {SERVER_COPY["held.back"]}
            </Button>
          )}
          {!isAcceptInView && (
            <Button
              onClick={() => {
                acceptRef.current?.scrollIntoView({ block: "end" });
                acceptRef.current?.focus({ preventScroll: true });
              }}
            >
              {SERVER_COPY["held.end"]}
            </Button>
          )}
        </div>
      </div>
    </footer>
  );
}

export function UnreadableList({
  store,
  projectId,
  status,
}: {
  store: AppStore;
  projectId: string;
  status: ToolServersStatus;
}) {
  const { isBusy, error } = useAppState(store, (s) => s.servers.decision);
  const isConnected = useAppState(store, (s) => s.connection === "connected");
  const canPutBack = status.canPutBack && status.hash != null;
  return (
    <Panel kind="problem" className="ts-held">
      <h2 tabIndex={-1} data-held>
        {SERVER_COPY["bad.title"]}
      </h2>
      <p className="panel-note">
        {SERVER_COPY[FAULT[status.fault ?? "cannotOpen"]]}{" "}
        {SERVER_COPY["bad.text"]}
      </p>
      <p className="panel-note">
        {SERVER_COPY["bad.file"]}{" "}
        <code>
          <Escaped text={status.file} oneLine />
        </code>{" "}
        <CopyButton text={status.file} />
      </p>
      {status.fault !== "cannotOpen" && (
        <p className="help">
          {SERVER_COPY["bad.again"]}{" "}
          {canPutBack && SERVER_COPY["held.backHelp"]}
        </p>
      )}
      <div className="actions">
        {canPutBack && (
          <Button
            disabled={!isConnected || isBusy}
            onClick={() => {
              void store.mcp.decide(false);
            }}
          >
            {SERVER_COPY["held.back"]}
          </Button>
        )}
        <Button
          disabled={!isConnected}
          onClick={() => {
            void store.mcp.load(projectId);
          }}
        >
          {SERVER_COPY["state.tryAgain"]}
        </Button>
      </div>
      <FieldError text={error} />
    </Panel>
  );
}

export function KeysLeft({ n }: { n: number }) {
  return n === 0 ? null : <Notice>{countText("bad.keysLeft", n)}</Notice>;
}
