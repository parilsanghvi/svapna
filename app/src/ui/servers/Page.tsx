// The MCP servers page of a project, its form, and a held change over the form (V2.6 MCP5 5b).
import {
  type ReactNode,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from "react";
import type { ToolServerView } from "../../generated/ToolServerView";
import { hasProblem, needsSignIn } from "../../model/servers";
import {
  SERVER_COPY,
  type ServerKey,
  countText,
  serverText,
} from "../../model/serverCopy";
import { SETTINGS_COPY } from "../../model/copy";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { covered } from "../Cards";
import { folderOf, projectPathOf } from "../Chrome";
import { TYPING, isPlainEsc } from "../memory/keep";
import { Button } from "../parts/Button";
import { FieldError, showWholeOnTab } from "../parts/Field";
import { Notice } from "../parts/Notice";
import { useServerForm } from "./Form";
import {
  HeldBar,
  HeldChange,
  KeysLeft,
  UnreadableList,
  isMissing,
} from "./Held";
import { ServerRow } from "./Row";
import { Say } from "./Say";

const NONE: readonly ToolServerView[] = [];

// How many servers need something of the user.
function needText(list: readonly ToolServerView[]): string[] {
  const bad = list.filter(hasProblem).length;
  const signIns = list.filter(needsSignIn).length;
  return [
    ...(bad === 0 ? [] : [countText("page.bad", bad)]),
    ...(signIns === 0 ? [] : [countText("page.signIn", signIns)]),
  ];
}

function Frame({
  title,
  short,
  path,
  isForm = false,
  isHidden = false,
  focus,
  onBack,
  body,
  bar,
}: {
  title: ReactNode;
  short: ReactNode;
  path: string | null;
  isForm?: boolean;
  isHidden?: boolean;
  // What takes the focus when the page opens; the title without it.
  focus?: string | undefined;
  onBack: () => void;
  body: ReactNode;
  bar?: ReactNode;
}) {
  const page = useRef<HTMLElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const first = useRef(focus);
  useEffect(() => {
    const at =
      first.current === undefined
        ? null
        : page.current?.querySelector<HTMLElement>(first.current);
    (at ?? heading.current)?.focus();
    at?.scrollIntoView({ block: "nearest" });
  }, []);
  const back = useRef({ onBack, isHidden });
  back.current = { onBack, isHidden };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        isPlainEsc(e) &&
        !back.current.isHidden &&
        !covered() &&
        document.activeElement?.matches(TYPING) !== true
      ) {
        back.current.onBack();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, []);
  return (
    <section
      ref={page}
      className={isForm ? "settings ts ts-form" : "settings ts"}
      hidden={isHidden}
    >
      <div className="page-top">
        <div className="page-strip">
          <div className="settings-head-inner">
            <Button kind="ghost" className="back flush" onClick={onBack}>
              {SETTINGS_COPY.back}
            </Button>
            <span className="ts-strip-title" aria-hidden="true">
              {short}
            </span>
          </div>
        </div>
      </div>
      <div className="settings-scroll" onKeyUp={showWholeOnTab}>
        <header className="settings-head">
          <div className="settings-head-inner">
            <h1 ref={heading} tabIndex={-1}>
              {title}
            </h1>
            {path !== null && (
              <div className="mono">
                <Escaped text={path} />
              </div>
            )}
          </div>
        </header>
        <div className="settings-body">
          <div className="settings-inner">{body}</div>
        </div>
      </div>
      {bar}
    </section>
  );
}

function useTitle(store: AppStore, projectId: string) {
  const project = useAppState(store, () => folderOf(store, projectId));
  const path = useAppState(store, () => projectPathOf(store, projectId));
  const fill = { project: <Escaped text={project} oneLine /> };
  return {
    title: <Say k="page.title" fill={fill} />,
    short: <Say k="page.titleShort" fill={fill} />,
    path,
  };
}

function ListPage({
  store,
  projectId,
  open,
  setOpen,
  focus,
  wanted,
  onForm,
}: {
  store: AppStore;
  projectId: string;
  open: ReadonlySet<string>;
  setOpen: (open: ReadonlySet<string>) => void;
  focus: string | undefined;
  // The server the page was opened for, until its row was there.
  wanted: RefObject<string | undefined>;
  onForm: (server: ToolServerView | null) => void;
}) {
  const head = useTitle(store, projectId);
  const servers = useAppState(store, (s) => s.servers.lists[projectId]);
  const status = useAppState(store, (s) => s.servers.status);
  const loadError = useAppState(store, (s) => s.servers.loadError);
  const accept = useRef<HTMLButtonElement>(null);
  const list = servers ?? NONE;
  useEffect(() => {
    const row = Array.from(
      document.querySelectorAll<HTMLElement>(".ts-row"),
    ).find((el) => el.dataset.server === wanted.current);
    if (row !== undefined) {
      wanted.current = undefined;
      row.querySelector<HTMLElement>(".fold")?.focus();
      row.scrollIntoView({ block: "nearest" });
    }
  }, [servers, wanted]);
  const isHeld = status?.state === "changedOutside";
  const isUnreadable = status?.state === "unreadable";
  const isGone = status !== null && isMissing(status);
  const canAdd = servers !== undefined && !isUnreadable && !isGone;
  const toggle = ({ serverId }: ToolServerView) => {
    const next = new Set(open);
    if (!next.delete(serverId)) {
      next.add(serverId);
      void store.mcp.loadTools(projectId, serverId);
    }
    setOpen(next);
  };
  return (
    <Frame
      {...head}
      focus={focus}
      onBack={() => {
        store.leaveServers();
      }}
      body={
        <>
          {isHeld && (
            <HeldChange store={store} status={status} acceptRef={accept} />
          )}
          {isUnreadable && (
            <UnreadableList
              store={store}
              projectId={projectId}
              status={status}
            />
          )}
          <KeysLeft n={status?.keysLeft ?? 0} />
          <FieldError text={loadError} />
          <p className="ts-lead">{SERVER_COPY["page.lead"]}</p>
          {servers?.length === 0 && <p>{SERVER_COPY["page.none"]}</p>}
          <div className="ts-top">
            <Button
              {...(canAdd ? { kind: "primary" as const } : {})}
              data-focus="add"
              disabled={!canAdd}
              onClick={() => {
                onForm(null);
              }}
            >
              {SERVER_COPY["page.add"]}
            </Button>
            {(isGone || list.length > 0) && (
              <p className="ts-count">
                {isGone
                  ? SERVER_COPY["held.wait"]
                  : [
                      countText("page.count", list.length),
                      ...needText(list),
                    ].join(" ")}
              </p>
            )}
          </div>
          <ul className="ts-list">
            {list.map((server) => (
              <ServerRow
                key={server.serverId}
                store={store}
                projectId={projectId}
                server={server}
                isOpen={open.has(server.serverId)}
                onToggle={() => {
                  toggle(server);
                }}
                onEdit={() => {
                  onForm(server);
                }}
              />
            ))}
          </ul>
        </>
      }
      bar={
        isHeld && <HeldBar store={store} status={status} acceptRef={accept} />
      }
    />
  );
}

// Only the change, over a form that stays as it is.
function ChangePage({
  store,
  projectId,
  onBack,
}: {
  store: AppStore;
  projectId: string;
  onBack: () => void;
}) {
  const head = useTitle(store, projectId);
  const status = useAppState(store, (s) => s.servers.status);
  const accept = useRef<HTMLButtonElement>(null);
  const isHeld = status?.state === "changedOutside";
  // Once it is decided there is nothing left to see here.
  const back = useRef(onBack);
  back.current = onBack;
  const isSettled = status?.state === "ok";
  useEffect(() => {
    if (isSettled) {
      back.current();
    }
  }, [isSettled]);
  return (
    <Frame
      {...head}
      focus="[data-held]"
      onBack={onBack}
      body={
        <>
          <Notice>{SERVER_COPY["held.formOpen"]}</Notice>
          {isHeld && (
            <HeldChange store={store} status={status} acceptRef={accept} />
          )}
          {status?.state === "unreadable" && (
            <UnreadableList
              store={store}
              projectId={projectId}
              status={status}
            />
          )}
        </>
      }
      bar={
        isHeld && <HeldBar store={store} status={status} acceptRef={accept} />
      }
    />
  );
}

function FormPage({
  store,
  projectId,
  server,
  onDone,
}: {
  store: AppStore;
  projectId: string;
  server: ToolServerView | null;
  onDone: (serverId: string | null) => void;
}) {
  const showsChange = useAppState(
    store,
    (s) => s.mainView.kind === "servers" && s.mainView.showsChange,
  );
  const { title, body, bar, leave } = useServerForm({
    store,
    projectId,
    opened: server,
    isShown: !showsChange,
    onDone,
    onSeeChange: () => {
      store.showServerChange(true);
    },
  });
  return (
    <>
      <Frame
        title={title}
        short={title}
        path={null}
        isForm
        isHidden={showsChange}
        onBack={leave}
        body={body}
        bar={bar}
      />
      {showsChange && (
        <ChangePage
          store={store}
          projectId={projectId}
          onBack={() => {
            store.showServerChange(false);
          }}
        />
      )}
    </>
  );
}

export function ServersPage({
  store,
  projectId,
}: {
  store: AppStore;
  projectId: string;
}) {
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const [form, setForm] = useState<{ server: ToolServerView | null } | null>(
    null,
  );
  const [focus, setFocus] = useState<string | undefined>(() =>
    store.wantsServerChange() ? "[data-held]" : undefined,
  );
  const wanted = useRef(
    useAppState(store, ({ mainView }) =>
      mainView.kind === "servers" ? mainView.at : undefined,
    ),
  );
  return form === null ? (
    <ListPage
      store={store}
      projectId={projectId}
      open={open}
      setOpen={setOpen}
      focus={focus}
      wanted={wanted}
      onForm={(server) => {
        setForm({ server });
        store.noteServerForm(true);
      }}
    />
  ) : (
    <FormPage
      store={store}
      projectId={projectId}
      server={form.server}
      onDone={(id) => {
        setFocus(`[data-focus="${id === null ? "add" : `edit-${id}`}"]`);
        setForm(null);
        store.noteServerForm(false);
      }}
    />
  );
}

// The way in, on the project's settings page.
export function ServersSection({
  store,
  projectId,
}: {
  store: AppStore;
  projectId: string;
}) {
  const servers = useAppState(store, (s) => s.servers.lists[projectId]);
  const state = useAppState(store, (s) => s.servers.status?.state);
  const list = servers ?? NONE;
  const line: ServerKey | null =
    state === "changedOutside"
      ? "held.lineShort"
      : state === "unreadable"
        ? "bad.line"
        : null;
  return (
    <section>
      <h2 data-section="servers" tabIndex={-1}>
        {SERVER_COPY["in.title"]}
      </h2>
      <p className="help">{SERVER_COPY["in.help"]}</p>
      <div className="ts-top">
        <Button
          onClick={() => {
            store.openServers(projectId);
          }}
        >
          {SERVER_COPY["in.open"]}
        </Button>
        {(line !== null || list.length > 0) && (
          <p className="ts-count">
            {[
              ...(list.length === 0
                ? []
                : [serverText("in.count", { n: list.length })]),
              ...needText(list),
              ...(line === null ? [] : [SERVER_COPY[line]]),
            ].join(" ")}
          </p>
        )}
      </div>
    </section>
  );
}
