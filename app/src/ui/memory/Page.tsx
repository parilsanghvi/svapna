// The Memory page: its heading, its way back, and what each state of memory puts on it (M5 PG, LD, KB).
import { useCallback, useEffect, useId, useLayoutEffect, useRef } from "react";
import type { MemoryStatus } from "../../generated/MemoryStatus";
import {
  type MemoryState,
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
import { DREAM_COPY } from "../../model/dreamCopy";
import { type Draft, draftKey, hasDraft } from "../../model/memoryDrafts";
import {
  WRITE_COPY,
  formHeading,
  underWords,
} from "../../model/memoryFormCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { covered } from "../Cards";
import { folderName } from "../Chrome";
import { WaitingList } from "../dreams/Noted";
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
import { DeleteDialog } from "./DeleteDialog";
import { DeletedList } from "./Deleted";
import { FormBar, TextForm } from "./Form";
import { GroupForm, LinksForm, MoveForm } from "./Links";
import { TYPING, isPlainEsc, useFocusKept } from "./keep";
import { FILTER_KEY, MemoryList } from "./List";
import { OneMemory } from "./One";
import { OutsideBar, OutsidePanel, UndoDialog } from "./Outside";
import {
  FailedSaves,
  SIGN_ID,
  UnsavedDrafts,
  WRITING_ID,
  draftHeading,
  isWriting,
  useOffline,
} from "./Writes";

// FM6: the draft of the form that is open.
const draftOf = (m: MemoryState, { page, scope }: MemoryVisit): Draft | null =>
  page.kind === "form" ? (m.drafts.get(draftKey(scope, page)) ?? null) : null;

function Heading({ store, visit }: { store: AppStore; visit: MemoryVisit }) {
  const draft = useAppState(store, (s) => draftOf(s.memory, visit));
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
    case "form":
      return (
        <Sentence
          words={
            draft === null
              ? formHeading(page.form, page.id, visit.title)
              : draftHeading(draft)
          }
        />
      );
  }
}

// ND1, LO3: the project's name, then the marks.
function HeadFacts({ store, visit }: { store: AppStore; visit: MemoryVisit }) {
  const { page, scope, data } = visit;
  const path = useScopePath(store, scope);
  const draft = useAppState(store, (s) => draftOf(s.memory, visit));
  const unsaved = useAppState(
    store,
    ({ memory: { drafts, saving } }) =>
      page.kind === "memory" && hasDraft(drafts, saving, scope, page.id),
  );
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
      {(scope.kind === "project" ||
        page.kind === "deleted" ||
        page.kind === "form") && (
        <span className="memory-mark">
          <ScopeName store={store} scope={scope} />
        </span>
      )}
      {node !== undefined && page.kind !== "form" && (
        <Marks
          marks={marksOf(node, {
            project: false,
            shared: parents.length > 1,
            stale: staleIds(visit.refs).size > 0,
            unsaved,
            above: false,
          })}
        />
      )}
      {page.kind === "form" && page.form === "group" && draft !== null && (
        <span className="memory-mark">
          <Sentence words={underWords(draft.fresh.title)} />
        </span>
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
      <span id={SIGN_ID}>
        {held ? SIGN_COPY.pageHeld : SIGN_COPY.pageUnavailable}
      </span>
    </Notice>
  );
}

function ErrorLine({ store, visit }: { store: AppStore; visit: MemoryVisit }) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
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
          aria-describedby={offline}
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

// FM8: a form is drawn from its draft alone, in every state of memory.
function FormContent({
  store,
  draft,
  go,
}: {
  store: AppStore;
  draft: Draft;
  go: Go;
}) {
  const locked = useAppState(store, (s) => s.memory.saving === draft.key);
  const top = useRef<HTMLDivElement>(null);
  const { toProblem } = draft;
  const seen = useRef(toProblem);
  // PB1, FM7: after the user's own press, to what is wrong.
  useLayoutEffect(() => {
    if (toProblem === seen.current) {
      return;
    }
    seen.current = toProblem;
    const el =
      top.current?.querySelector<HTMLElement>(
        '[data-problem], [aria-invalid="true"]',
      ) ?? top.current?.querySelector<HTMLElement>("[data-notice]");
    const tall = (el?.offsetHeight ?? 0) > window.innerHeight / 2;
    el?.focus({ preventScroll: true });
    el?.scrollIntoView({ block: tall ? "start" : "center" });
  }, [toProblem]);
  const props = { store, d: draft, locked, go };
  const { form } = draft.page;
  return (
    <div ref={top} className="memory-form">
      {form === "links" ? (
        <LinksForm {...props} />
      ) : form === "move" ? (
        <MoveForm {...props} />
      ) : form === "group" ? (
        <GroupForm {...props} />
      ) : (
        <TextForm {...props} />
      )}
    </div>
  );
}

function Page({ store, visit }: { store: AppStore; visit: MemoryVisit }) {
  const status = useAppState(store, (s) => s.memory.status);
  const card = useAppState(store, (s) => s.memory.card);
  const dialog = useAppState(store, (s) => s.memory.dialog);
  const lost = useAppState(store, (s) => s.memory.lost);
  const draft = useAppState(store, (s) => draftOf(s.memory, visit));
  const writing = useAppState(store, (s) => isWriting(s.memory));
  const connected = useAppState(store, (s) => s.connection === "connected");
  const page = useRef<HTMLElement>(null);
  const outer = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const { scope, reads, refs, counts, page: at } = visit;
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

  // V2.5 D10b NT2: the field a note's line was about, once its form is there.
  const isForm = draft !== null;
  useLayoutEffect(() => {
    if (isForm) {
      const field = store.memory.takeField();
      const all =
        page.current?.querySelectorAll<HTMLElement>("[data-focus]") ?? [];
      [...all].find((el) => el.dataset.focus === field)?.focus();
    }
  }, [store, isForm]);

  // V2.5 D10b NT5: after the dialog has given the focus back to its opener.
  const { isChanged } = visit;
  useEffect(() => {
    if (isChanged) {
      queueMicrotask(() => {
        heading.current?.focus();
      });
    }
  }, [isChanged]);

  const scrolled = useCallback(
    () => Math.max(outer.current?.scrollTop ?? 0, body.current?.scrollTop ?? 0),
    [],
  );
  useLayoutEffect(() => store.memory.onScreen(scrolled), [store, scrolled]);

  // LD2: the code check and the use counts wait for the page to be on screen.
  const due = refs.phase === "due" || counts.phase === "due";
  useEffect(() => {
    if (connected && due) {
      store.memory.shown();
    }
  }, [store, connected, reads, due]);

  const shownTitle =
    (visit.data?.node ?? visit.data?.version)?.node.title ?? null;
  const go = useCallback<Go>(
    (to, next, from, title) => {
      const left = { from, scroll: scrolled(), title };
      if (next.kind === "form") {
        store.memory.edits.openForm(to, next, {
          ...left,
          title: title ?? shownTitle,
        });
      } else {
        store.memory.open(to, next, left);
      }
    },
    [store, scrolled, shownTitle],
  );

  // KB4: Esc goes back, but first clears a filter and never leaves a box that takes text.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!isPlainEsc(e) || covered()) {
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
      <div className="page-top">
        <div className="page-strip">
          <div className="settings-head-inner">
            <div className="memory-back-row">
              <Button
                kind="ghost"
                className="back flush"
                onClick={() => {
                  store.memory.back();
                }}
              >
                {PAGE_COPY.back}
              </Button>
              {writing && (
                <p id={WRITING_ID} className="memory-note memory-writing">
                  {WRITE_COPY.running}
                </p>
              )}
            </div>
          </div>
        </div>
        {at.kind === "version" && at.at !== null && (
          <div className="page-strip memory-when">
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
            <FailedSaves store={store} visit={visit} go={go} />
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
            {isChanged && <Notice>{DREAM_COPY["NT5.changed"]}</Notice>}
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
            {at.kind === "list" && scope.kind === "project" && (
              <>
                {canRead(status) && (
                  <p className="memory-lead">{PAGE_COPY.projectLead}</p>
                )}
                <WaitingList store={store} projectId={scope.projectId} />
              </>
            )}
            {at.kind === "list" && (
              <UnsavedDrafts store={store} visit={visit} go={go} />
            )}
            {draft !== null ? (
              <>
                <ErrorLine store={store} visit={visit} />
                <FormContent store={store} draft={draft} go={go} />
              </>
            ) : status?.state === "starting" ? (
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
      {draft !== null && <FormBar store={store} d={draft} />}
      {dialog?.kind === "delete" && (
        <DeleteDialog store={store} dialog={dialog} scrolled={scrolled} />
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
