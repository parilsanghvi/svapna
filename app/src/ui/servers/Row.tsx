// One MCP server in the page's list: how it is doing, and its details below it (V2.6 MCP5, pictures "a-").
import { type ReactNode, useRef, useState } from "react";
import type { ToolServerFaultKind } from "../../generated/ToolServerFaultKind";
import type { ToolServerFailure } from "../../generated/ToolServerFailure";
import type { ToolServerView } from "../../generated/ToolServerView";
import {
  type RowWork,
  hasSignIn,
  isBusy,
  isInChange,
  needsKey,
  shownFailure,
  showsReading,
  signStage,
  unfilled,
} from "../../model/servers";
import { hostOf } from "../../model/serverForm";
import {
  SERVER_COPY,
  type ServerKey,
  countText,
  serverText,
} from "../../model/serverCopy";
import { type AppStore, useAppState } from "../../model/store";
import { dateOf, whenCopy } from "../../model/times";
import { Escaped, Named } from "../AskCard";
import { Confirm } from "../Confirm";
import { Button } from "../parts/Button";
import { FieldError, Tick } from "../parts/Field";
import { Icon } from "../parts/Icon";
import { CopyButton } from "../Workspace";
import { Say, Theirs } from "./Say";
import { Fact, SetupFacts } from "./Setup";
import { SignInFact, SignState, useSaidStage, useStageFocus } from "./SignIn";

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
  "signInNotReached",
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
            <Named text={failure.serverText} lines />
          </p>
        </Theirs>
      )}
    </>
  );
}

function offText(server: ToolServerView): ServerKey {
  const { setup, signIn } = server;
  if (setup.kind === "service" && setup.key) {
    return "state.off";
  }
  return hasSignIn(server) && signIn?.state !== "again"
    ? "sign.off"
    : "state.offNoKey";
}

function State({
  server,
  work,
  again,
  sign,
}: {
  server: ToolServerView;
  work: RowWork | null;
  again: ReactNode;
  // What the row says of its sign-in, when there is something to say.
  sign: ReactNode;
}) {
  const { connection, setup } = server;
  const stage = signStage(server, work);
  if (sign !== null && !showsReading(server, stage)) {
    return sign;
  }
  if (work === "read") {
    return SERVER_COPY["state.reading"];
  }
  if (!server.on) {
    return SERVER_COPY[offText(server)];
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
  const failure = shownFailure(server, stage);
  if (connection && failure !== null) {
    return (
      <>
        <Failure
          server={server.name}
          failure={failure}
          older={
            readAt
              ? countText("state.older", connection.tools, {
                  when: whenOf(readAt),
                })
              : null
          }
          again={again}
        />{" "}
        {sign}
      </>
    );
  }
  if (!connection || !readAt) {
    return setup.kind === "program" ? (
      SERVER_COPY["state.never"]
    ) : (
      <>
        {SERVER_COPY["state.unread"]} {again} {sign}
      </>
    );
  }
  return (
    <>
      {countText("state.tools", connection.tools, { when: whenOf(readAt) })}
      {connection.leftOut > 0 &&
        ` ${serverText("state.leftOut", { n: connection.leftOut })}`}{" "}
      {sign}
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
              <Named text={tool.name} />
            </code>
            {tool.description != null && (
              <span className="what">
                <Named text={tool.description} lines />
                {tool.isCut && "…"}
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
  onSignedOut,
}: {
  store: AppStore;
  projectId: string;
  server: ToolServerView;
  isLocked: boolean;
  onSignedOut: () => void;
}) {
  const [isAsking, setIsAsking] = useState(false);
  const { serverId, setup } = server;
  const added = dateOf(server.createdAt);
  const folder = server.projectFolder;
  return (
    <div className="ts-more">
      <dl className="memory-facts">
        <SetupFacts
          setup={setup}
          hasKeyFact={
            !hasSignIn(server) ||
            (setup.kind === "service" && setup.key != null)
          }
        />
        <SignInFact
          store={store}
          projectId={projectId}
          server={server}
          isLocked={isLocked}
          onSignedOut={onSignedOut}
        />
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
  // Then the change is about every row, and the page says so once.
  const isGoneList = useAppState(
    store,
    (s) =>
      s.servers.status?.state === "changedOutside" &&
      s.servers.status.hash === "missing",
  );
  const isLocked = !isConnected || isUnreadable || isBusy(work);
  const stage = signStage(server, work);
  const line = useRef<HTMLLIElement>(null);
  const focus = useStageFocus(line, stage);
  useSaidStage(server, stage);
  const again = setup.kind === "service" && (
    <Button
      kind="link"
      disabled={isLocked}
      onClick={() => {
        void store.mcp.refresh(projectId, serverId);
      }}
    >
      {SERVER_COPY["state.tryAgain"]}
    </Button>
  );
  return (
    <li ref={line} className="ts-row" data-server={serverId}>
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
      <div className="ts-state" {...focus}>
        <State
          server={server}
          work={work}
          again={again}
          sign={
            stage === null || stage === "done" ? null : (
              <SignState
                store={store}
                projectId={projectId}
                server={server}
                stage={stage}
                canPress={!isLocked && !isHeld}
                canCancel={isConnected}
              />
            )
          }
        />
        {isHeld &&
          !isGoneList &&
          ` ${SERVER_COPY[server.on ? "state.held" : "state.heldOff"]}`}
        <FieldError text={error} />
      </div>
      {isOpen && (
        <Details
          store={store}
          projectId={projectId}
          server={server}
          isLocked={isLocked}
          onSignedOut={() => {
            const at = document.activeElement;
            if (at === document.body || line.current?.contains(at) === true) {
              line.current?.querySelector<HTMLElement>(".fold")?.focus();
            }
          }}
        />
      )}
    </li>
  );
}
