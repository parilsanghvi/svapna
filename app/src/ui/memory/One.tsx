// One memory, or an older version of it, with every field memory keeps (M5 ND).
import { type ReactNode, useId, useRef, useState } from "react";
import type { MemoryGraphResult } from "../../generated/MemoryGraphResult";
import type { MemoryHistoryResult } from "../../generated/MemoryHistoryResult";
import type { MemoryLinkedFrom } from "../../generated/MemoryLinkedFrom";
import type { MemoryNode } from "../../generated/MemoryNode";
import type { MemoryRel } from "../../generated/MemoryRel";
import type { MemoryScope } from "../../generated/MemoryScope";
import type { MemoryVersion } from "../../generated/MemoryVersion";
import { SIDEBAR_COPY, capText } from "../../model/copy";
import { escapedText } from "../../model/escape";
import {
  type FormPage,
  LIST_CUT,
  type MemoryVisit,
  formPage,
  historyWords,
  itemsOf,
  notSettled,
  refLines,
  useOf,
  useRoom,
  usedText,
  sameScope,
  versionOpens,
} from "../../model/memory";
import {
  DETAIL_COPY,
  EVIDENCE_COPY,
  KIND_LABEL,
  LIST_COPY,
  NODE_COPY,
  dayCopy,
  sourceCopy,
  timeCopy,
} from "../../model/memoryCopy";
import { DREAM_COPY } from "../../model/dreamCopy";
import { WRITE_COPY } from "../../model/memoryFormCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { Score, isDreamt } from "../dreams/Score";
import { Button } from "../parts/Button";
import { Fold } from "../parts/Fold";
import { Icon } from "../parts/Icon";
import { Menu } from "../parts/Menu";
import { CopyButton } from "../Workspace";
import {
  CutList,
  type Go,
  MemoryLinkButton,
  ScopeName,
  Sentence,
  StandIn,
  Title,
} from "./Bits";
import { BodySection } from "./Body";
import {
  FormButton,
  refersTo,
  useDraft,
  useOffline,
  useWriteOff,
} from "./Writes";

function None() {
  return <p className="memory-note">{NODE_COPY.none}</p>;
}

function LinkList({
  title,
  node,
  rel,
  graphs,
  go,
}: {
  title: string;
  node: MemoryNode;
  rel: MemoryRel;
  graphs: readonly MemoryGraphResult[];
  go: Go;
}) {
  const links = node.links.filter((l) => l.rel === rel);
  const items = new Map(graphs.flatMap((g) => [...itemsOf(g)]));
  return (
    <>
      <h3>{title}</h3>
      {links.length === 0 ? (
        <None />
      ) : (
        <CutList
          items={links}
          cut={LIST_CUT}
          count={NODE_COPY.more}
          row={({ to }) => {
            const item = items.get(to);
            const from = `${rel}:${to}`;
            return item === undefined ? (
              <StandIn>{NODE_COPY.linkGone}</StandIn>
            ) : (
              <MemoryLinkButton
                from={from}
                onClick={() => {
                  go(item.scope, { kind: "memory", id: to }, from, item.title);
                }}
              >
                <Title text={item.title} />
              </MemoryLinkButton>
            );
          }}
        />
      )}
    </>
  );
}

function LinkedFrom({
  store,
  visit,
  links,
  more,
  go,
}: {
  store: AppStore;
  visit: MemoryVisit;
  links: readonly MemoryLinkedFrom[];
  more: number;
  go: Go;
}) {
  const { scope, page } = visit;
  return (
    <>
      <div className="memory-section-head">
        <h3>{NODE_COPY.linkedFrom}</h3>
        {page.kind === "memory" && (
          <FormButton
            store={store}
            visit={visit}
            page={formPage("move", page.id)}
            kind="ghost"
            className="flush-end"
            go={go}
          >
            {WRITE_COPY.move}
          </FormButton>
        )}
      </div>
      {links.length === 0 && more === 0 ? (
        <None />
      ) : (
        <CutList
          items={links}
          cut={LIST_CUT}
          left={more}
          count={NODE_COPY.more}
          row={({ from, rel }) => {
            const key = `from:${from.scope.kind === "user" ? "" : from.scope.projectId}:${from.id}:${rel}`;
            return (
              <>
                {from.id === "root" ? (
                  <StandIn>{NODE_COPY.topLevel}</StandIn>
                ) : (
                  <MemoryLinkButton
                    from={key}
                    onClick={() => {
                      go(
                        from.scope,
                        { kind: "memory", id: from.id },
                        key,
                        from.title ?? null,
                      );
                    }}
                  >
                    <Title text={from.title ?? from.id} />
                  </MemoryLinkButton>
                )}{" "}
                <span className="memory-note">
                  {rel === "open" ? NODE_COPY.leadsHere : NODE_COPY.mayConflict}
                  {!sameScope(from.scope, scope) && (
                    <>
                      {"\u00a0· "}
                      <ScopeName
                        store={store}
                        scope={from.scope}
                        path={from.projectPath ?? null}
                      />
                    </>
                  )}
                </span>
              </>
            );
          }}
        />
      )}
    </>
  );
}

function CodeRefs({
  store,
  node,
  visit,
}: {
  store: AppStore;
  node: MemoryNode;
  visit: MemoryVisit | null;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  if (node.codeRefs.length === 0) {
    return null;
  }
  const states = node.codeRefs.map((ref, i) =>
    visit === null ? [] : refLines(ref, visit.refs, i),
  );
  const asked = visit?.refs.asked === true;
  return (
    <section>
      <h2>{NODE_COPY.codeRefs}</h2>
      <ul className="memory-plain">
        {node.codeRefs.map((ref, i) => (
          <li key={i}>
            <div className="memory-ref">
              <span>
                <span className="sr-only">{NODE_COPY.file}: </span>
                <code className="memory-path">
                  <Escaped text={ref.path} oneLine />
                </code>
              </span>
              <CopyButton text={ref.path} />
            </div>
            <div className="memory-note">
              {ref.symbol != null && (
                <>
                  {NODE_COPY.name}:{" "}
                  <code className="memory-path">
                    <Escaped text={ref.symbol} oneLine />
                  </code>
                  {"\u00a0· "}
                </>
              )}
              {ref.branch != null && (
                <>
                  {NODE_COPY.branch}:{" "}
                  <code className="memory-path">
                    <Escaped text={ref.branch} oneLine />
                  </code>
                  {"\u00a0· "}
                </>
              )}
              {NODE_COPY.commit}:{" "}
              <code className="memory-path">
                <Escaped text={ref.commit.slice(0, 7)} oneLine />
              </code>
            </div>
            {states[i]?.map((words, n) => (
              <div key={n} className="memory-state">
                <Sentence words={words} />
              </div>
            ))}
          </li>
        ))}
      </ul>
      {(asked || states.some(notSettled)) && (
        <div className="memory-bar">
          <Button
            disabled={!connected}
            aria-describedby={offline}
            aria-disabled={asked}
            onClick={() => {
              store.memory.recheckRefs();
            }}
          >
            {LIST_COPY.checkAgain}
          </Button>
        </div>
      )}
    </section>
  );
}

function Facts({ rows }: { rows: readonly [string, ReactNode][] }) {
  return (
    <dl className="memory-facts">
      {rows.map(([label, value]) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

// ND5, ND-13: its place is kept while the numbers are read, so History doesn't move when they come.
function Used({ visit, id }: { visit: MemoryVisit; id: string }) {
  const use = useOf(visit, { id, scope: visit.scope });
  const room = useRoom(visit);
  if (use === null) {
    return room === null ? null : (
      <div
        className="memory-use-room"
        data-head={NODE_COPY.use}
        data-room={room}
      />
    );
  }
  return (
    <section>
      <h2>{NODE_COPY.use}</h2>
      <p className="memory-use">{usedText(visit, use)}</p>
    </section>
  );
}

function Evidence({ store, node }: { store: AppStore; node: MemoryNode }) {
  if (node.evidence.length === 0) {
    return null;
  }
  return (
    <section>
      <h2>{NODE_COPY.evidence}</h2>
      {node.evidence.map((e, i) => (
        <Facts
          key={i}
          rows={[
            [
              EVIDENCE_COPY.date,
              <Escaped key="date" text={dayCopy(e.date)} oneLine />,
            ],
            [EVIDENCE_COPY.source, sourceCopy(e.source)],
            [
              EVIDENCE_COPY.project,
              <ScopeName
                key="project"
                store={store}
                scope={{ kind: "project", projectId: e.projectId }}
              />,
            ],
            [EVIDENCE_COPY.snippet, <Escaped key="snippet" text={e.snippet} />],
            [
              EVIDENCE_COPY.hash,
              <code key="hash" className="memory-path">
                <Escaped text={e.hash} oneLine />
              </code>,
            ],
          ]}
        />
      ))}
    </section>
  );
}

// ND6: newest first; only a version that can be read opens.
export function HistoryList({
  scope,
  id,
  title,
  history,
  go,
}: {
  scope: MemoryScope;
  id: string;
  title: string;
  history: MemoryHistoryResult;
  go: Go;
}) {
  const row = (v: MemoryVersion) => {
    const at = v.at ?? null;
    const words = historyWords(v);
    const from = `version:${id}:${v.commit}`;
    return (
      <>
        <span className="memory-time">
          {at !== null && <Escaped text={timeCopy(at)} oneLine />}
        </span>{" "}
        {versionOpens(v) ? (
          <MemoryLinkButton
            from={from}
            onClick={() => {
              go(
                scope,
                {
                  kind: "version",
                  id,
                  commit: v.commit,
                  at,
                  outside: v.outside,
                },
                from,
                title,
              );
            }}
          >
            {words}
          </MemoryLinkButton>
        ) : (
          <span>{words}</span>
        )}
      </>
    );
  };
  return (
    <CutList
      items={history.versions}
      cut={LIST_CUT}
      left={history.more ? 1 : 0}
      count={NODE_COPY.more}
      leftOut={() => NODE_COPY.historyCut}
      className="memory-history"
      row={row}
    />
  );
}

function Details({ node }: { node: MemoryNode }) {
  const [open, setOpen] = useState(false);
  const words = (text: string) => <Escaped text={text} oneLine />;
  return (
    <section>
      <Fold
        line={<span className="memory-fold-title">{NODE_COPY.details}</span>}
        open={open}
        onToggle={() => {
          setOpen(!open);
        }}
      >
        <Facts
          rows={[
            [
              DETAIL_COPY.id,
              <code key="id" className="memory-path">
                {words(node.id)}
              </code>,
            ],
            [
              DETAIL_COPY.where,
              node.scope.kind === "user"
                ? DETAIL_COPY.allProjects
                : DETAIL_COPY.thisProject,
            ],
            [DETAIL_COPY.kind, KIND_LABEL[node.kind]],
            [
              DETAIL_COPY.writtenBy,
              node.author === "user" ? DETAIL_COPY.you : DETAIL_COPY.svapna,
            ],
            ...(node.model == null
              ? []
              : [
                  [DETAIL_COPY.model, words(node.model)] as [string, ReactNode],
                ]),
            ...(node.dreamLogic == null
              ? []
              : [
                  [DETAIL_COPY.dreamVersion, words(node.dreamLogic)] as [
                    string,
                    ReactNode,
                  ],
                ]),
            [DETAIL_COPY.created, words(timeCopy(node.created))],
            [DETAIL_COPY.changed, words(timeCopy(node.updated))],
            [
              DETAIL_COPY.protected,
              node.protected
                ? DETAIL_COPY.isProtected
                : DETAIL_COPY.notProtected,
            ],
          ]}
        />
      </Fold>
    </section>
  );
}

// ND7: the version on the page, as a form (DR5).
function RestoreButton({
  store,
  visit,
  id,
  go,
}: {
  store: AppStore;
  visit: MemoryVisit;
  id: string;
  go: Go;
}) {
  const { page } = visit;
  return page.kind !== "version" ? null : (
    <div className="memory-bar">
      <FormButton
        store={store}
        visit={visit}
        page={formPage("restore", id, { commit: page.commit, at: page.at })}
        kind="primary"
        go={go}
      >
        {WRITE_COPY.restoreVersion}
      </FormButton>
    </div>
  );
}

// ND10: Edit, Pin, and what is rarer in a menu, with Delete last.
function TopButtons({
  store,
  visit,
  node,
  go,
}: {
  store: AppStore;
  visit: MemoryVisit;
  node: MemoryNode;
  go: Go;
}) {
  const [open, setOpen] = useState(false);
  const opener = useRef<HTMLButtonElement>(null);
  const press = useAppState(store, (s) => s.memory.press);
  const refused = useAppState(store, ({ memory: { refused: r, dialog } }) =>
    r !== null &&
    (r.press === "pin" || (r.press === "delete" && dialog === null))
      ? r.words
      : null,
  );
  const { off, about } = useWriteOff(store);
  const add = formPage("add", null, { under: node.id });
  const group = formPage("group", node.id);
  const adding = useDraft(store, visit, add) !== null;
  const grouping = useDraft(store, visit, group) !== null;
  const id = useId();
  const meansId = useId();
  const base = visit.data?.commit ?? null;
  const canReject = base !== null && isDreamt(node);
  if (visit.page.kind !== "memory") {
    return <RestoreButton store={store} visit={visit} id={node.id} go={go} />;
  }
  const form = (page: FormPage) => () => {
    go(visit.scope, page, "more", null);
  };
  const pinning = press === "pin";
  const name = escapedText(capText(node.title), true);
  return (
    <>
      <div className="memory-bar memory-buttons">
        <FormButton
          store={store}
          visit={visit}
          page={formPage("edit", node.id)}
          kind="primary"
          go={go}
        >
          {WRITE_COPY.edit}
        </FormButton>
        <Button
          aria-disabled={off || pinning}
          aria-describedby={refersTo(about, refused !== null && id)}
          onClick={() => {
            void store.memory.edits.pin();
          }}
        >
          {node.pinned ? WRITE_COPY.unpin : WRITE_COPY.pin}
        </Button>
        {canReject && (
          <Button
            aria-disabled={off}
            aria-describedby={refersTo(about, meansId)}
            onClick={() => {
              if (!off) {
                store.dreaming.openWrong({
                  id: node.id,
                  scope: node.scope,
                  title: node.title,
                  base,
                  inUse: true,
                  onMemoryPage: true,
                });
              }
            }}
          >
            {DREAM_COPY["NT5.button"]}
          </Button>
        )}
        <span className="memory-more">
          <Button
            ref={opener}
            kind="ghost"
            data-from="more"
            aria-label={SIDEBAR_COPY.more(name)}
            aria-haspopup="menu"
            aria-expanded={open}
            onClick={() => {
              setOpen(!open);
            }}
          >
            <Icon name="ellipsis" />
          </Button>
          {open && (
            <Menu
              label={SIDEBAR_COPY.more(name)}
              opener={() => opener.current}
              onClose={() => {
                setOpen(false);
              }}
              items={[
                {
                  id: "add",
                  label: WRITE_COPY.addUnder,
                  disabled: off && !adding,
                  about: off && !adding ? about : undefined,
                  onChoose: form(add),
                },
                ...(node.links.some((l) => l.rel === "open")
                  ? [
                      {
                        id: "group",
                        label: WRITE_COPY.group,
                        disabled: off && !grouping,
                        about: off && !grouping ? about : undefined,
                        onChoose: form(group),
                      },
                    ]
                  : []),
                {
                  id: "delete",
                  label: WRITE_COPY.delete,
                  disabled: off,
                  about,
                  apart: true,
                  onChoose: () => {
                    store.memory.edits.askDelete();
                  },
                },
              ]}
            />
          )}
        </span>
      </div>
      {canReject && (
        <p id={meansId} className="memory-note">
          {DREAM_COPY["MP2.onPage"]}
        </p>
      )}
      {refused !== null && (
        <p id={id} className="memory-danger memory-refused-line">
          <Sentence words={refused} />
        </p>
      )}
    </>
  );
}

// ND1 for the memory as it is; ND7 for a version, which has no history, check or "Linked from".
export function OneMemory({
  store,
  visit,
  node,
  graphs,
  go,
}: {
  store: AppStore;
  visit: MemoryVisit;
  node: MemoryNode;
  graphs: readonly MemoryGraphResult[];
  go: Go;
}) {
  const now = visit.data?.node ?? null;
  const history = visit.data?.history ?? null;
  const outside = visit.page.kind === "version" && visit.page.outside;
  return (
    <>
      <TopButtons store={store} visit={visit} node={node} go={go} />
      <section>
        <h2>{NODE_COPY.summary}</h2>
        <p>
          <Escaped text={node.summary} oneLine />
        </p>
      </section>
      <section>
        <h2>{NODE_COPY.openWhen}</h2>
        <p>
          <Escaped text={node.openWhen} oneLine />
        </p>
      </section>
      <BodySection text={node.body} outside={outside} />
      {now !== null && isDreamt(node) && <Score store={store} node={node} />}
      <section>
        <div className="memory-section-head">
          <h2>{NODE_COPY.links}</h2>
          {now !== null && (
            <FormButton
              store={store}
              visit={visit}
              page={formPage("links", node.id)}
              kind="ghost"
              className="flush-end"
              go={go}
            >
              {WRITE_COPY.changeLinks}
            </FormButton>
          )}
        </div>
        <LinkList
          title={NODE_COPY.leadsTo}
          node={node}
          rel="open"
          graphs={graphs}
          go={go}
        />
        <LinkList
          title={NODE_COPY.conflicts}
          node={node}
          rel="conflicts"
          graphs={graphs}
          go={go}
        />
        {now !== null && (
          <LinkedFrom
            store={store}
            visit={visit}
            links={now.linkedFrom}
            more={now.linkedFromMore}
            go={go}
          />
        )}
      </section>
      <CodeRefs store={store} node={node} visit={now === null ? null : visit} />
      {now !== null && <Used visit={visit} id={node.id} />}
      <Evidence store={store} node={node} />
      {history !== null && (
        <section>
          <h2>{NODE_COPY.history}</h2>
          <HistoryList
            scope={visit.scope}
            id={node.id}
            title={node.title}
            history={history}
            go={go}
          />
        </section>
      )}
      <Details node={node} />
    </>
  );
}
