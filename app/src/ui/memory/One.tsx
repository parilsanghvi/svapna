// One memory, or an older version of it, with every field memory keeps (M5 ND).
import { type ReactNode, useState } from "react";
import type { MemoryGraphResult } from "../../generated/MemoryGraphResult";
import type { MemoryHistoryResult } from "../../generated/MemoryHistoryResult";
import type { MemoryLinkedFrom } from "../../generated/MemoryLinkedFrom";
import type { MemoryNode } from "../../generated/MemoryNode";
import type { MemoryRel } from "../../generated/MemoryRel";
import type { MemoryScope } from "../../generated/MemoryScope";
import type { MemoryVersion } from "../../generated/MemoryVersion";
import {
  LIST_CUT,
  type MemoryVisit,
  historyWords,
  itemsOf,
  notSettled,
  refLines,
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
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { Button } from "../parts/Button";
import { Fold } from "../parts/Fold";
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
  scope,
  links,
  more,
  go,
}: {
  store: AppStore;
  scope: MemoryScope;
  links: readonly MemoryLinkedFrom[];
  more: number;
  go: Go;
}) {
  return (
    <>
      <h3>{NODE_COPY.linkedFrom}</h3>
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
        {at !== null && (
          <span className="memory-time">
            <Escaped text={timeCopy(at)} oneLine />
          </span>
        )}{" "}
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
      <section>
        <h2>{NODE_COPY.links}</h2>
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
            scope={visit.scope}
            links={now.linkedFrom}
            more={now.linkedFromMore}
            go={go}
          />
        )}
      </section>
      <CodeRefs store={store} node={node} visit={now === null ? null : visit} />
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
