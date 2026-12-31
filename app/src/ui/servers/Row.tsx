// One MCP server in the page's list: how it is doing, and its details below it (V2.6 MCP5, pictures "a-").
import { type ReactNode, useState } from "react";
import type { ToolServerFaultKind } from "../../generated/ToolServerFaultKind";
import type { ToolServerFailure } from "../../generated/ToolServerFailure";
import type { ToolServerView } from "../../generated/ToolServerView";
import { isInChange } from "../../model/servers";
import { hostOf } from "../../model/serverForm";
import {
  SERVER_COPY,
  type ServerKey,
  countText,
  serverText,
} from "../../model/serverCopy";
import { type AppStore, useAppState } from "../../model/store";
import { dateOf, whenCopy } from "../../model/times";
import { hasPlaceholder } from "../../model/toolServerBlock";
import { Escaped, Named } from "../AskCard";
import { Confirm } from "../Confirm";
import { Button } from "../parts/Button";
import { FieldError, Tick } from "../parts/Field";
import { Icon } from "../parts/Icon";
import { CopyButton } from "../Workspace";
import { Say, Theirs } from "./Say";
import { Fact, SetupFacts } from "./Setup";

const NEXT: Partial<Record<ToolServerFaultKind, ServerKey>> = {
  notInstalled: "fix.notInstalled",
  startFailed: "fix.startFailed",
  unsafeArgument: "fix.unsafeArgument",
  endedByItself: "fix.endedByItself",
  wrongKey: "fix.wrongKey",
  movedTo: "fix.movedTo",
  notReached: "fix.notReached",
  connectionBroke: "fix.connectionBroke",
  notProved: "fix.notProved",
  serverError: "fix.serverError",
  notAToolServer: "fix.notAToolServer",
  tooOld: "fix.tooOld",
  tooLarge: "fix.tooLarge",
  listTooLong: "fix.listTooLong",
};

// Problems that may pass by themselves; the others need an edit or another server.
const PASSING: ReadonlySet<ToolServerFaultKind> = new Set([
  "notReached",
  "connectionBroke",
  "busy",
  "serverError",
  "keyUnavailable",
  "notProved",
]);

const FIRST_TOOLS = 5;
const MORE_TOOLS = 50;

const whenOf = (at: string | null | undefined): string => {
  const date = dateOf(at);
  return date === null ? "" : whenCopy(date);
};

export const folderName = (path: string): string =>
  path.split(/[\\/]/).findLast((part) => part !== "") ?? path;

export const placeOf = ({ setup }: ToolServerView): string =>
  setup.kind === "service" ? hostOf(setup.address) : folderName(setup.command);

function needsKey({ setup, connection }: ToolServerView): boolean {
  if (connection?.failure?.kind === "enterKeyAgain") {
    return true;
  }
  const isLost = (kept: { state?: string | null } | null | undefined) =>
    kept?.state === "enterAgain";
  const values =
    setup.kind === "service"
      ? setup.headers.map(({ value }) => value)
      : [...setup.args, ...setup.env.map(({ value }) => value)];
  return (
    values.some((value) => "kept" in value && isLost(value.kept)) ||
    (setup.kind === "service" &&
      (isLost(setup.key) || isLost(setup.addressRest)))
  );
}

// The first field that still holds a placeholder from a server's docs.
function unfilled({ setup }: ToolServerView): string | null {
  const named = (
    values: readonly { name: string; value: { text: string } | object }[],
  ) =>
    values.find(({ value }) => "text" in value && hasPlaceholder(value.text))
      ?.name ?? null;
  if (setup.kind === "service") {
    return hasPlaceholder(setup.address)
      ? SERVER_COPY["more.address"]
      : named(setup.headers);
  }
  if (hasPlaceholder(setup.command)) {
    return SERVER_COPY["more.command"];
  }
  const arg = setup.args.findIndex(
    (value) => "text" in value && hasPlaceholder(value.text),
  );
  return arg === -1 ? named(setup.env) : serverText("form.arg", { n: arg + 1 });
}

function Failure({
  server,
  failure,
  older,
  again,
}: {
  server: string;
  failure: ToolServerFailure;
  older: string | null;
  again: ReactNode;
}) {
  const next = NEXT[failure.kind];
  return (
    <>
      <span className="bad">
        <Named text={failure.text} />
      </span>{" "}
      {next !== undefined && <span className="next">{SERVER_COPY[next]}</span>}{" "}
      {older} {PASSING.has(failure.kind) && again}
      {failure.serverText != null && (
        <Theirs server={server}>
          <p className="mono">
            <Escaped text={failure.serverText} />
          </p>
        </Theirs>
      )}
    </>
  );
}

function State({
  server,
  isReading,
  again,
}: {
  server: ToolServerView;
  isReading: boolean;
  again: ReactNode;
}) {
  const { connection, setup } = server;
  if (isReading) {
    return SERVER_COPY["state.reading"];
  }
  if (!server.on) {
    return SERVER_COPY[
      setup.kind === "service" && setup.key ? "state.off" : "state.offNoKey"
    ];
  }
  const name = <Named text={server.name} />;
  if (needsKey(server)) {
    return (
      <span className="bad">
        <Say k="state.enterKeyAgain" fill={{ server: name }} />
      </span>
    );
  }
  const field = unfilled(server);
  if (field !== null) {
    return (
      <span className="bad">
        <Say
          k="fix.placeholder"
          fill={{ server: name, field: <Named text={field} /> }}
        />
      </span>
    );
  }
  const readAt = connection?.readAt;
  if (connection?.failure) {
    return (
      <Failure
        server={server.name}
        failure={connection.failure}
        older={
          readAt
            ? countText("state.older", connection.tools, {
                when: whenOf(readAt),
              })
            : null
        }
        again={again}
      />
    );
  }
  if (!connection || !readAt) {
    return setup.kind === "program" ? (
      SERVER_COPY["state.never"]
    ) : (
      <>
        {SERVER_COPY["state.unread"]} {again}
      </>
    );
  }
  return (
    <>
      {countText("state.tools", connection.tools, { when: whenOf(readAt) })}
      {connection.leftOut > 0 &&
        ` ${serverText("state.leftOut", { n: connection.leftOut })}`}
    </>
  );
}

function Tools({ store, server }: { store: AppStore; server: ToolServerView }) {
  const [shown, setShown] = useState(FIRST_TOOLS);
  const tools = useAppState(store, (s) => s.servers.tools[server.serverId]);
  if (tools == null || tools.length === 0) {
    return null;
  }
  const more = tools.length - shown;
  return (
    <Theirs server={server.name}>
      <ul className="ts-tool-list">
        {tools.slice(0, shown).map((tool) => (
          <li key={tool.name}>
            <code>
              <Escaped text={tool.name} oneLine />
            </code>
            {tool.description != null && (
              <span className="what">
                <Escaped text={tool.description} />
                {tool.isCut === true && "…"}
              </span>
            )}
          </li>
        ))}
      </ul>
      {more > 0 && (
        <div className="ts-showmore">
          <Button
            kind="link"
            onClick={() => {
              setShown(shown + MORE_TOOLS);
            }}
          >
            {SERVER_COPY["page.showMore"]}
          </Button>
          <span className="ts-count">
            {serverText("page.andMore", { n: more })}
          </span>
        </div>
      )}
    </Theirs>
  );
}

function Details({
  store,
  projectId,
  server,
  isLocked,
}: {
  store: AppStore;
  projectId: string;
  server: ToolServerView;
  isLocked: boolean;
}) {
  const [isAsking, setIsAsking] = useState(false);
  const { serverId, setup } = server;
  const added = dateOf(server.createdAt);
  const folder = server.projectFolder;
  return (
    <div className="ts-more">
      <dl className="memory-facts">
        <SetupFacts setup={setup} />
        <Fact k="more.where">
          {server.allProjects ? (
            SERVER_COPY["more.all"]
          ) : (
            <Say
              k="more.only"
              fill={{
                project:
                  folder == null ? null : <Escaped text={folderName(folder)} />,
              }}
            />
          )}
        </Fact>
        {added !== null && (
          <Fact k="more.added">
            {added.toLocaleDateString(undefined, { dateStyle: "medium" })}
          </Fact>
        )}
        <Fact k="more.id">
          <code>{serverId}</code> <CopyButton text={serverId} />
          <div className="ts-count">{SERVER_COPY["more.idHelp"]}</div>
        </Fact>
      </dl>
      <div className="memory-section-head ts-tools-head">
        <h3>{SERVER_COPY["more.tools"]}</h3>
        {setup.kind === "service" && (
          <Button
            kind="ghost"
            className="flush-end"
            disabled={isLocked || !server.on}
            onClick={() => {
              void store.mcp.refresh(projectId, serverId);
            }}
          >
            {SERVER_COPY["more.refresh"]}
          </Button>
        )}
      </div>
      {setup.kind === "program" && (
        <p className="ts-count">{SERVER_COPY["more.programTools"]}</p>
      )}
      <Tools store={store} server={server} />
      <div className="ts-del">
        <Button
          disabled={isLocked || isAsking}
          onClick={() => {
            setIsAsking(true);
          }}
        >
          {SERVER_COPY["more.delete"]}
        </Button>
        {isAsking && (
          <Confirm
            label={SERVER_COPY["more.delete"]}
            text={
              <Say
                k="del.text"
                fill={{ server: <Named text={server.name} /> }}
              />
            }
            confirm={SERVER_COPY["del.yes"]}
            cancel={SERVER_COPY["del.cancel"]}
            disabled={isLocked}
            onConfirm={() => {
              setIsAsking(false);
              void store.mcp.remove(serverId);
            }}
            onClose={() => {
              setIsAsking(false);
            }}
          />
        )}
      </div>
    </div>
  );
}

export function ServerRow({
  store,
  projectId,
  server,
  isOpen,
  onToggle,
  onEdit,
}: {
  store: AppStore;
  projectId: string;
  server: ToolServerView;
  isOpen: boolean;
  onToggle: () => void;
  onEdit: () => void;
}) {
  const { serverId, setup } = server;
  const { work, error } = useAppState(store, () => store.mcp.row(serverId));
  const isConnected = useAppState(store, (s) => s.connection === "connected");
  const isUnreadable = useAppState(
    store,
    (s) => s.servers.status?.state === "unreadable",
  );
  const isHeld = useAppState(store, (s) =>
    isInChange(s.servers.status, serverId),
  );
  const isLocked = !isConnected || isUnreadable || work !== null;
  return (
    <li className="ts-row" data-server={serverId}>
      <div className="ts-line">
        <Button
          kind="ghost"
          className="fold"
          aria-expanded={isOpen}
          onClick={onToggle}
        >
          <Icon name={isOpen ? "chevron-down" : "chevron-right"} />
          <span className="ts-name">
            <Named text={server.name} />
          </span>
        </Button>
        <span className="ts-acts">
          <Tick
            checked={server.on}
            disabled={isLocked || (isHeld && !server.on)}
            onChange={() => {
              void store.mcp.setOn(serverId, !server.on);
            }}
          >
            {SERVER_COPY["page.on"]}
            <span className="sr-only">
              {": "}
              <Named text={server.name} />
            </span>
          </Tick>
          <Button
            kind="ghost"
            className="flush-end"
            data-focus={`edit-${serverId}`}
            disabled={isUnreadable || isHeld}
            onClick={onEdit}
          >
            {SERVER_COPY["page.edit"]}
            <span className="sr-only">
              {" "}
              <Named text={server.name} />
            </span>
          </Button>
        </span>
      </div>
      <div className="ts-facts">
        {
          SERVER_COPY[
            setup.kind === "service" ? "page.service" : "page.program"
          ]
        }
        {" · "}
        <span className="ts-host">
          <Escaped text={placeOf(server)} oneLine />
        </span>
        {server.allProjects && ` · ${SERVER_COPY["page.allProjects"]}`}
      </div>
      <div className="ts-state">
        <State
          server={server}
          isReading={work === "read"}
          again={
            setup.kind === "service" && (
              <Button
                kind="link"
                disabled={isLocked}
                onClick={() => {
                  void store.mcp.refresh(projectId, serverId);
                }}
              >
                {SERVER_COPY["state.tryAgain"]}
              </Button>
            )
          }
        />
        {isHeld &&
          ` ${SERVER_COPY[server.on ? "state.held" : "state.heldOff"]}`}
        <FieldError text={error} />
      </div>
      {isOpen && (
        <Details
          store={store}
          projectId={projectId}
          server={server}
          isLocked={isLocked}
        />
      )}
    </li>
  );
}
