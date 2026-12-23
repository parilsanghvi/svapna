// The Memory page: its heading, its way back, and what each state of memory puts on it (M5 PG, LD, KB).
import { useCallback, useEffect, useId, useLayoutEffect, useRef } from "react";
import type { MemoryStatus } from "../../generated/MemoryStatus";
import {
  type MemoryVisit,
  canRead,
  marksOf,
  onUserList,
  staleIds,
  visitOf,
} from "../../model/memory";
import {
  DELETED_COPY,
  LOAD_COPY,
  NODE_COPY,
  PAGE_COPY,
  SIGN_COPY,
  timeCopy,
} from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { covered } from "../Cards";
import { folderName } from "../Chrome";
import { Button } from "../parts/Button";
import { showWholeOnTab } from "../parts/Field";
import { Notice } from "../parts/Notice";
import {
  type Go,
  Marks,
  MemoryLinkButton,
  Path,
  ScopeName,
  Sentence,
  useScopePath,
} from "./Bits";
import { BrokenBar, BrokenPanel, FreshDialog } from "./Broken";
import { DeletedList } from "./Deleted";
import { FILTER_KEY, MemoryList } from "./List";
import { OneMemory } from "./One";
import { OutsideBar, OutsidePanel, UndoDialog } from "./Outside";

const TYPING = 'textarea, input:not([type="checkbox"], [type="radio"])';

function Heading({ store, visit }: { store: AppStore; visit: MemoryVisit }) {
  const path = useScopePath(store, visit.scope);
  const { page, scope, data } = visit;
  switch (page.kind) {
    case "list":
      return scope.kind === "user" ? (
        PAGE_COPY.allProjects
      ) : path === null ? (
        PAGE_COPY.noFolderHeading
      ) : (
        <>
          {PAGE_COPY.memoryFor}
          <Escaped text={folderName(path)} oneLine />
        </>
      );
    case "deleted":
      return DELETED_COPY.title;
    case "memory":
    case "version": {
      const title =
        (data?.node ?? data?.version)?.node.title ??
        (visit.error?.gone === true ? null : visit.title);
      return title === null ? (
        PAGE_COPY.memory
      ) : (
        <Escaped text={title} oneLine />
      );
    }
  }
}

// ND1, LO3: the project's name, then the marks.
function HeadFacts({ store, visit }: { store: AppStore; visit: MemoryVisit }) {
  const { page, scope, data } = visit;
  const path = useScopePath(store, scope);
  if (page.kind === "list") {
    return scope.kind === "project" && path === null ? (
      <div className="memory-marks">
        <Path text={scope.projectId} />
      </div>
    ) : null;
  }
  const node = (data?.node ?? data?.version)?.node;
  const parents = data?.node?.linkedFrom.filter((l) => l.rel === "open") ?? [];
  return (
    <div className="memory-marks">
      {(scope.kind === "project" || page.kind === "deleted") && (
        <span className="memory-mark">
          <ScopeName store={store} scope={scope} />
        </span>
      )}
      {node !== undefined && (
        <Marks
          marks={marksOf(node, {
            project: false,
            shared: parents.length > 1,
            stale: staleIds(visit.refs).size > 0,
            above: false,
          })}
        />
      )}
    </div>
  );
}

// SN3: on every page but the user's list, which has the card or the reason itself.
function SignLine({
  status,
  onOpen,
}: {
  status: MemoryStatus;
  onOpen: () => void;
}) {
  const held = status.state === "held";
  return (
    <Notice
      kind="needs"
      actions={
        <Button data-from="sign" onClick={onOpen}>
          {held ? SIGN_COPY.seeChange : SIGN_COPY.seeWhy}
        </Button>
      }
    >
      {held ? SIGN_COPY.pageHeld : SIGN_COPY.pageUnavailable}
    </Notice>
  );
}

function ErrorLine({ store, visit }: { store: AppStore; visit: MemoryVisit }) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const { error } = visit;
  if (error === null) {
    return null;
  }
  return (
    <div className="memory-bar">
      <Sentence words={error.words} />
      {error.again && (
        <Button
          disabled={!connected}
          onClick={() => {
            store.memory.reload();
          }}
        >
          {LOAD_COPY.again}
        </Button>
      )}
      {error.entry && (
        <MemoryLinkButton
          from="entry"
          onClick={() => {
            store.memory.openDeletedHere();
          }}
        >
          {LOAD_COPY.seeDeleted}
        </MemoryLinkButton>
      )}
    </div>
  );
}

function Content({
  store,
  visit,
  go,
}: {
  store: AppStore;
  visit: MemoryVisit;
  go: Go;
}) {
  const { data, scope } = visit;
  if (data === null) {
    return visit.error === null ? (
      <p className="memory-note">{LOAD_COPY.loading}</p>
    ) : null;
  }
  const { graph, userGraph, node, version, deleted } = data;
  const shown = node?.node ?? version?.node;
  if (shown !== undefined) {
    return (
      <OneMemory
        store={store}
        visit={visit}
        node={shown}
        graphs={[userGraph, graph].filter((g) => g !== null)}
        go={go}
      />
    );
  }
  if (deleted !== null) {
    return (
      <DeletedList store={store} visit={visit} deleted={deleted} go={go} />
    );
  }
  return graph === null ? null : (
    <MemoryList
      store={store}
      visit={visit}
      graph={graph}
      scopes={scope.kind === "user" ? data.scopes : null}
      go={go}
    />
  );
}

const isOut = (el: Element) => !el.isConnected || el.matches(":disabled");

// KB2: what a re-read or a dropped connection took the focus from, unless the user had already left it.
function useFocusKept(heading: React.RefObject<HTMLElement | null>) {
  const last = useRef<Element | null>(null);
  useLayoutEffect(() => {
    const el = last.current;
    const at = document.activeElement;
    if (el !== null && isOut(el) && (at === document.body || at === el)) {
      last.current = null;
      heading.current?.focus({ preventScroll: true });
    }
  });
  return {
    onFocus: (e: React.FocusEvent) => {
      last.current = e.target;
    },
    onBlur: (e: React.FocusEvent) => {
      const el = e.target;
      queueMicrotask(() => {
        if (last.current === el && !isOut(el)) {
          last.current = null;
        }
      });
    },
  };
}

function Page({ store, visit }: { store: AppStore; visit: MemoryVisit }) {
  const status = useAppState(store, (s) => s.memory.status);
  const card = useAppState(store, (s) => s.memory.card);
  const dialog = useAppState(store, (s) => s.memory.dialog);
  const lost = useAppState(store, (s) => s.memory.lost);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const page = useRef<HTMLElement>(null);
  const outer = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const { scope, reads, refs, page: at } = visit;
  const path = useScopePath(store, scope);
  const when = useId();

  // KB2, PG3: Back puts the scroll and the focus where they were.
  const arrival = useRef(visit);
  useLayoutEffect(() => {
    const { from, scroll } = arrival.current;
    for (const el of [outer.current, body.current]) {
      if (el !== null && scroll > 0) {
        el.scrollTop = scroll;
      }
    }
    const opener =
      from === null
        ? undefined
        : [
            ...(page.current?.querySelectorAll<HTMLElement>("[data-from]") ??
              []),
          ].find((el) => el.dataset.from === from);
    (opener ?? heading.current)?.focus({
      preventScroll: opener !== undefined || (from === null && scroll > 0),
    });
  }, []);

  const scrolled = useCallback(
    () => Math.max(outer.current?.scrollTop ?? 0, body.current?.scrollTop ?? 0),
    [],
  );
  useLayoutEffect(() => store.memory.onScreen(scrolled), [store, scrolled]);

  // LD2: the code check waits for the page to be on screen.
  useEffect(() => {
    if (connected && refs.phase === "due") {
      store.memory.shown();
    }
  }, [store, connected, reads, refs.phase]);

  const go = useCallback<Go>(
    (to, next, from, title) => {
      store.memory.open(to, next, { from, scroll: scrolled(), title });
    },
    [store, scrolled],
  );

  // KB4: Esc goes back, but first clears a filter and never leaves a box that takes text.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        e.key !== "Escape" ||
        e.repeat ||
        e.isComposing ||
        e.ctrlKey ||
        e.altKey ||
        e.shiftKey ||
        e.metaKey ||
        covered()
      ) {
        return;
      }
      const el = document.activeElement;
      if (el instanceof HTMLElement && el.matches(TYPING)) {
        if (el.dataset.focus === FILTER_KEY) {
          store.memory.setFilter("");
        }
        return;
      }
      e.preventDefault();
      e.stopImmediatePropagation();
      store.memory.back();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [store]);

  const kept = useFocusKept(heading);
  const userList = onUserList(visit);
  const sign =
    status !== null &&
    !userList &&
    (status.state === "held" || status.state === "unavailable")
      ? status
      : null;
  return (
    <section className="settings memory" ref={page} {...kept}>
      <div className="memory-top">
        <div className="memory-strip">
          <div className="settings-head-inner">
            <Button
              kind="ghost"
              className="back flush"
              onClick={() => {
                store.memory.back();
              }}
            >
              {PAGE_COPY.back}
            </Button>
          </div>
        </div>
        {at.kind === "version" && at.at !== null && (
          <div className="memory-strip memory-when">
            <div className="settings-head-inner">
              <p id={when} className="memory-version-line">
                {NODE_COPY.versionBefore}
                <Escaped text={timeCopy(at.at)} oneLine />
                {NODE_COPY.versionAfter}
              </p>
            </div>
          </div>
        )}
      </div>
      <div ref={outer} className="settings-scroll" onKeyUp={showWholeOnTab}>
        <header className="settings-head">
          <div className="settings-head-inner">
            <div className="memory-title">
              <h1
                ref={heading}
                tabIndex={-1}
                aria-describedby={
                  at.kind === "version" && at.at !== null ? when : undefined
                }
              >
                <Heading store={store} visit={visit} />
              </h1>
              <HeadFacts store={store} visit={visit} />
            </div>
          </div>
        </header>
        <div ref={body} className="settings-body">
          <div className="settings-inner">
            {sign !== null && (
              <SignLine
                status={sign}
                onOpen={() => {
                  go({ kind: "user" }, { kind: "list" }, "sign", null);
                }}
              />
            )}
            {lost && <p className="memory-danger">{LOAD_COPY.lost}</p>}
            {at.kind === "list" && path !== null && (
              <p className="memory-note">
                <code className="memory-path">
                  <Escaped text={path} oneLine />
                </code>
              </p>
            )}
            {status?.state === "held" && userList && card !== null && (
              <OutsidePanel
                key={card.key}
                store={store}
                card={card}
                status={status}
                end={end}
              />
            )}
            {status?.state === "unavailable" && userList && (
              <BrokenPanel store={store} status={status} />
            )}
            {status?.state === "starting" ? (
              <p className="memory-note">{LOAD_COPY.starting}</p>
            ) : (
              <>
                <ErrorLine store={store} visit={visit} />
                {(status === null || canRead(status)) && (
                  <Content store={store} visit={visit} go={go} />
                )}
              </>
            )}
          </div>
        </div>
      </div>
      {status?.state === "held" && userList && (
        <OutsideBar store={store} status={status} end={end} scroller={page} />
      )}
      {status?.state === "unavailable" && userList && (
        <BrokenBar store={store} status={status} />
      )}
      {dialog?.kind === "undo" && <UndoDialog store={store} />}
      {dialog?.kind === "fresh" && <FreshDialog store={store} />}
    </section>
  );
}

export function MemoryPage({ store }: { store: AppStore }) {
  const visit = useAppState(store, (s) => visitOf(s.memory));
  return visit === null ? null : (
    <Page key={visit.key} store={store} visit={visit} />
  );
}
