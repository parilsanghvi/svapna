// The list: the tree from the top, the filter over it, and the projects with no chats (M5 TR, PG6).
import { useMemo } from "react";
import type { MemoryGraphResult } from "../../generated/MemoryGraphResult";
import type { MemoryScopesResult } from "../../generated/MemoryScopesResult";
import { capText } from "../../model/copy";
import { escapedText } from "../../model/escape";
import {
  type Mark,
  type MemoryVisit,
  type TreeRow,
  type UseCounts,
  checkLine,
  filterRows,
  flatRows,
  formPage,
  isProjectId,
  marksOf,
  staleIds,
  treeKey,
  treeRows,
  lineRoom,
  useLine,
} from "../../model/memory";
import { LIST_COPY, LOAD_COPY, PAGE_COPY } from "../../model/memoryCopy";
import { ROOT, hasDraft } from "../../model/memoryDrafts";
import { WRITE_COPY } from "../../model/memoryFormCopy";
import { type AppStore, useAppState } from "../../model/store";
import { folderName } from "../Chrome";
import { announce } from "../Live";
import { StaleList, useRowMarks, useWatchedMarks } from "../dreams/Score";
import { Button } from "../parts/Button";
import { TextField } from "../parts/Field";
import { Icon } from "../parts/Icon";
import { StopList } from "../parts/StopList";
import {
  type Go,
  Marks,
  MemoryLinkButton,
  Path,
  Sentence,
  StandIn,
  Title,
} from "./Bits";
import { FormButton, UnsavedMark, useDraft, useOffline } from "./Writes";

const ADD = formPage("add");
const ARRANGE = formPage("links", ROOT);
const GROUP = formPage("group", ROOT);

export const FILTER_KEY = "memory-filter";

// KB1, ES9: the marks come before the title, so a title can't add one after itself; its use comes last.
function rowName(
  marks: readonly Mark[],
  title: string,
  use: string | null,
): string {
  return [
    ...marks.map((m) => m.text),
    escapedText(capText(title), true),
    ...(use === null ? [] : [use]),
  ].join(", ");
}

function Row({
  row,
  active,
  marks,
  use,
  room,
  onToggle,
  onOpen,
}: {
  row: TreeRow;
  active: string | null;
  marks: (row: TreeRow) => Mark[];
  use: (row: TreeRow) => string | null;
  room: (row: TreeRow) => string | null;
  onToggle: (key: string) => void;
  onOpen: (row: TreeRow) => void;
}) {
  const own = marks(row);
  const used = use(row);
  const due = room(row);
  const branch = row.state === "open" || row.state === "closed";
  return (
    <li
      role="treeitem"
      aria-level={row.level}
      aria-expanded={branch ? row.state === "open" : undefined}
      aria-label={rowName(own, row.item.title, used)}
      tabIndex={row.key === active ? 0 : -1}
      data-row={row.key}
      data-from={`row:${row.key}`}
    >
      <div
        className="tree-row"
        style={{ "--level": row.level } as React.CSSProperties}
        onClick={() => {
          onOpen(row);
        }}
      >
        <span
          className="tree-toggle"
          onClick={
            branch
              ? (e) => {
                  e.stopPropagation();
                  onToggle(row.key);
                }
              : undefined
          }
        >
          {branch && (
            <Icon
              name={row.state === "open" ? "chevron-down" : "chevron-right"}
            />
          )}
        </span>
        <span className="tree-main">
          <Title text={row.item.title} />
          <span className="memory-marks">
            <Marks marks={own} />
            {used !== null && <span className="memory-mark">{used}</span>}
            {due !== null && (
              <span className="memory-mark-room" data-room={due} />
            )}
          </span>
        </span>
      </div>
      {row.state === "open" && (
        <ul role="group">
          {row.children.map((child) => (
            <Row
              key={child.key}
              row={child}
              active={active}
              marks={marks}
              use={use}
              room={room}
              onToggle={onToggle}
              onOpen={onOpen}
            />
          ))}
        </ul>
      )}
    </li>
  );
}

function Tree({
  store,
  visit,
  rows,
  label,
  go,
}: {
  store: AppStore;
  visit: MemoryVisit;
  rows: readonly TreeRow[];
  label: string;
  go: Go;
}) {
  const stale = useMemo(() => staleIds(visit.refs), [visit.refs]);
  const drafts = useAppState(store, (s) => s.memory.drafts);
  const saving = useAppState(store, (s) => s.memory.saving);
  const flat = flatRows(rows);
  const active =
    flat.find((r) => r.key === visit.row)?.key ?? flat[0]?.key ?? null;
  const dreamt = useRowMarks(store, visit.scope);
  const marks = (row: TreeRow) => [
    ...dreamt(row.item),
    ...marksOf(row.item, {
      project: visit.scope.kind === "project",
      shared: row.shared,
      stale: stale.has(row.item.id),
      unsaved: hasDraft(drafts, saving, row.item.scope, row.item.id),
      above: row.state === "above",
    }),
  ];
  const open = (row: TreeRow) => {
    store.memory.setRow(row.key);
    go(
      row.item.scope,
      { kind: "memory", id: row.item.id },
      `row:${row.key}`,
      row.item.title,
    );
  };
  return (
    <ul
      role="tree"
      className={visit.filter === "" ? "memory-tree" : "memory-tree flat"}
      aria-label={label}
      onFocus={(e) => {
        const key = e.target.dataset.row;
        if (key !== undefined && key !== visit.row) {
          store.memory.setRow(key);
        }
      }}
      onKeyDown={(e) => {
        const at = (e.target as HTMLElement).dataset.row;
        if (
          at === undefined ||
          e.ctrlKey ||
          e.altKey ||
          e.shiftKey ||
          e.metaKey
        ) {
          return;
        }
        const move = treeKey(rows, at, e.key);
        if (move === null) {
          return;
        }
        e.preventDefault();
        if ("to" in move) {
          for (const el of e.currentTarget.querySelectorAll<HTMLElement>(
            '[role="treeitem"]',
          )) {
            if (el.dataset.row === move.to) {
              el.focus();
            }
          }
        } else if ("toggle" in move) {
          store.memory.toggleRow(move.toggle);
        } else if (!e.repeat) {
          const row = flat.find((r) => r.key === move.enter);
          if (row !== undefined) {
            open(row);
          }
        }
      }}
    >
      {rows.map((row) => (
        <Row
          key={row.key}
          row={row}
          active={active}
          marks={marks}
          use={(r) => useLine(visit, r.item)}
          room={(r) => lineRoom(visit, r.item)}
          onToggle={(key) => {
            store.memory.toggleRow(key);
          }}
          onOpen={open}
        />
      ))}
    </ul>
  );
}

// TR6, TR-11: its place is kept until the numbers come, also after a failed read, so no row moves.
function UseOfAll({ counts: { own } }: { counts: UseCounts }) {
  return own?.tasks === 0 ? null : (
    <p className="memory-note memory-use">
      {own !== null && LIST_COPY.use(own.tasks)}
    </p>
  );
}

// TR8: once for the list, on a project's page only.
function CheckLine({ store, visit }: { store: AppStore; visit: MemoryVisit }) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const line = checkLine(visit.refs);
  if (line === null) {
    return null;
  }
  const { asked } = visit.refs;
  return line === "running" && !asked ? (
    <p className="memory-note">{LIST_COPY.checking}</p>
  ) : (
    <div className="memory-bar memory-check">
      {line === "running" ? (
        <span className="memory-note">{LIST_COPY.checking}</span>
      ) : (
        <span>{LIST_COPY.notChecked}</span>
      )}
      <Button
        kind="link"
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
  );
}

// PG6: the projects memory holds something for and the sidebar doesn't show.
function OtherProjects({
  store,
  scopes,
  go,
}: {
  store: AppStore;
  scopes: MemoryScopesResult;
  go: Go;
}) {
  const sidebar = useAppState(store, (s) => s.sidebar);
  const known = new Set(Object.values(sidebar).map((e) => e.info.projectId));
  const others = scopes.scopes.flatMap(({ scope, projectPath, ...counts }) =>
    scope.kind === "project" &&
    counts.memories + counts.deleted > 0 &&
    !known.has(scope.projectId)
      ? [{ scope, path: projectPath ?? null }]
      : [],
  );
  if (others.length === 0 && scopes.more === 0) {
    return null;
  }
  return (
    <section>
      <h2>{PAGE_COPY.chatless}</h2>
      <StopList className="memory-plain">
        {others.map(({ scope, path }) => {
          const { projectId } = scope;
          const open = () => {
            go(scope, { kind: "list" }, `project:${projectId}`, null);
          };
          return (
            <li key={projectId}>
              {path !== null ? (
                <>
                  <MemoryLinkButton
                    from={`project:${projectId}`}
                    onClick={open}
                  >
                    <Title text={folderName(path)} />
                  </MemoryLinkButton>{" "}
                  <Path text={path} />
                </>
              ) : (
                <>
                  <StandIn>{PAGE_COPY.noFolder}</StandIn>{" "}
                  {isProjectId(projectId) ? (
                    <MemoryLinkButton
                      from={`project:${projectId}`}
                      onClick={open}
                    >
                      <Path text={projectId} />
                    </MemoryLinkButton>
                  ) : (
                    <Path text={projectId} />
                  )}
                </>
              )}
            </li>
          );
        })}
      </StopList>
      {scopes.more > 0 && (
        <p className="memory-note">{PAGE_COPY.moreProjects(scopes.more)}</p>
      )}
    </section>
  );
}

export function MemoryList({
  store,
  visit,
  graph,
  scopes,
  go,
}: {
  store: AppStore;
  visit: MemoryVisit;
  graph: MemoryGraphResult;
  scopes: MemoryScopesResult | null;
  go: Go;
}) {
  const { filter, opened, scope } = visit;
  const rows = useMemo(
    () => (filter === "" ? treeRows(graph, opened) : filterRows(graph, filter)),
    [graph, opened, filter],
  );
  const adding = useDraft(store, visit, ADD);
  useWatchedMarks(store, scope);
  const flat = graph.root.length === 0;
  const none = graph.items.length + graph.linked.length === 0;
  const user = scope.kind === "user";
  return (
    <>
      {user && <p className="memory-lead">{PAGE_COPY.userLead}</p>}
      {none && <p>{user ? LOAD_COPY.emptyUser : LOAD_COPY.emptyProject}</p>}
      <div className="memory-bar">
        <span className="memory-add-mark">
          <FormButton
            store={store}
            visit={visit}
            page={ADD}
            kind="primary"
            go={go}
          >
            {WRITE_COPY.add}
          </FormButton>
          {adding !== null && <UnsavedMark />}
        </span>
        {!none && (
          <>
            <FormButton
              store={store}
              visit={visit}
              page={ARRANGE}
              disabled={flat}
              go={go}
            >
              {WRITE_COPY.arrange}
            </FormButton>
            <FormButton
              store={store}
              visit={visit}
              page={GROUP}
              disabled={flat}
              go={go}
            >
              {WRITE_COPY.group}
            </FormButton>
          </>
        )}
        <Button
          data-from="deleted"
          onClick={() => {
            go(scope, { kind: "deleted", id: null }, "deleted", null);
          }}
        >
          {LIST_COPY.deleted}
        </Button>
      </div>
      {!none && (
        <TextField
          label={LIST_COPY.filter}
          value={filter}
          error={null}
          focusKey={FILTER_KEY}
          onChange={(text) => {
            store.memory.setFilter(text);
            if (text !== "") {
              announce(LIST_COPY.count(filterRows(graph, text).length));
            }
          }}
        />
      )}
      {!user && <CheckLine store={store} visit={visit} />}
      {(filter === "" || rows.length > 0) && !none && (
        <UseOfAll counts={visit.counts} />
      )}
      {none ? null : rows.length === 0 && filter !== "" ? (
        <p>
          <Sentence words={LIST_COPY.noMatch(filter)} />
        </p>
      ) : (
        <Tree
          store={store}
          visit={visit}
          rows={rows}
          label={PAGE_COPY.memory}
          go={go}
        />
      )}
      {filter === "" && <StaleList store={store} scope={scope} go={go} />}
      {scopes !== null && (
        <OtherProjects store={store} scopes={scopes} go={go} />
      )}
    </>
  );
}
