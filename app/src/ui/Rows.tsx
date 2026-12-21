// The chat's rows, virtualised with finished rows memoised, sticking to the bottom while the reader is there (P1.6 S4, A10).
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  type ReactElement,
  memo,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { type Row, isWorking, liveAsk, pendingReview } from "../model/chat";
import { displayRows } from "../model/fold";
import {
  AUTO_COPY,
  CARD_COPY,
  LIVE_COPY,
  gateWorkingCopy,
  pendingToolLabel,
  retryCopy,
  retryDoneCopy,
} from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { AskView, Escaped, useAskKeys } from "./AskCard";
import { GateCard } from "./Gate";
import { ProposalRow } from "./Onboarding";
import { ReviewCard } from "./Review";
import { TaskActions, TaskDiscarded, TaskEnd } from "./Tasks";
import { ToolGroupLine } from "./ToolGroup";
import { readOnlyLine } from "./Workspace";

const WRITE_TOOLS = ["edit_file", "write_file", "run_shell"];
import { MarkdownText } from "./Markdown";

function Countdown({ row }: { row: Extract<Row, { kind: "retry" }> }) {
  const remaining = () =>
    Math.max(
      0,
      Math.ceil(row.waitSeconds - (performance.now() - row.arrivedAt) / 1000),
    );
  const [left, setLeft] = useState(remaining);
  useEffect(() => {
    if (left <= 0) {
      return undefined;
    }
    const timer = window.setInterval(() => {
      setLeft(remaining());
    }, 1000);
    return () => {
      window.clearInterval(timer);
    };
  });
  return <div className="row quiet">{retryCopy(row.reason, left)}</div>;
}

function ToolLine({
  row,
  chatId,
  store,
}: {
  row: Extract<Row, { kind: "tool" }>;
  chatId: string;
  store: AppStore;
}) {
  const [open, setOpen] = useState(false);
  const key =
    row.resultSeq === null ? null : `${chatId}:${String(row.resultSeq)}`;
  const result = useAppState(store, (s) =>
    key === null ? undefined : s.toolResults[key],
  );
  const refused = useAppState(store, (s) => {
    const w = s.workspaces[chatId];
    const state = w?.state ?? s.sidebar[chatId]?.info.workspaceState;
    return row.outcome === "error" && WRITE_TOOLS.includes(row.name)
      ? readOnlyLine(state, w?.reason)
      : null;
  });
  const verdict = row.verdict;
  if (verdict?.outcome === "blocked") {
    return (
      <BlockedLine row={row} label={verdict.label} repeat={verdict.repeat} />
    );
  }
  const toggle = () => {
    setOpen(!open);
    if (!open && row.resultSeq !== null) {
      void store.fetchToolResult(chatId, row.resultSeq);
    }
  };
  const label = refused ?? row.display ?? pendingToolLabel(row.name);
  // O9 G4: its line and result carry check output and the completion judge's reasons.
  const finish = row.name === "finish_task";
  return (
    <div className={`row tool ${row.outcome ?? "pending"}`}>
      <button
        type="button"
        className="tool-line"
        onClick={toggle}
        aria-expanded={open}
      >
        <span className="caret">{open ? "▾" : "▸"}</span>{" "}
        {finish ? <Escaped text={label} oneLine /> : label}
        {verdict !== null && (
          <>
            {" · "}
            <Escaped text={AUTO_COPY.autoAllowed(verdict.label)} />
          </>
        )}
      </button>
      {open && (
        <div className="tool-detail">
          {verdict !== null && (
            <p>
              {verdict.stage === "light"
                ? AUTO_COPY.lightStage
                : AUTO_COPY.strongStage}
            </p>
          )}
          <pre>
            <Escaped text={JSON.stringify(row.args, null, 2)} />
          </pre>
          {row.resultSeq !== null && (
            <pre>
              {finish && result !== undefined ? (
                <Escaped text={result} />
              ) : (
                (result ?? LIVE_COPY.loading)
              )}
            </pre>
          )}
        </div>
      )}
    </div>
  );
}

// A4 L2, Q13: a blocked call's collapsed line; expanded, the action as the card shows it and L2's lines only.
function BlockedLine({
  row,
  label,
  repeat,
}: {
  row: Extract<Row, { kind: "tool" }>;
  label: string;
  repeat: boolean;
}) {
  const [open, setOpen] = useState(false);
  const action =
    row.name === "run_shell" ? row.args.command : (row.args.path ?? null);
  return (
    <div className="row tool error blocked">
      <button
        type="button"
        className="tool-line"
        onClick={() => {
          setOpen(!open);
        }}
        aria-expanded={open}
      >
        <span className="caret">{open ? "▾" : "▸"}</span>{" "}
        <Escaped text={AUTO_COPY.blockedLabel(label)} />
      </button>
      {open && (
        <div className="tool-detail">
          {typeof action === "string" && (
            <pre className="ask-block ask-command">
              <Escaped text={action} />
            </pre>
          )}
          <p>{AUTO_COPY.blockedDetail}</p>
          {repeat && <p>{AUTO_COPY.blockedRepeat}</p>}
        </div>
      )}
    </div>
  );
}

const RowView = memo(function RowView({
  row,
  live,
  chatId,
  store,
}: {
  row: Row;
  live: boolean;
  chatId: string;
  store: AppStore;
}) {
  switch (row.kind) {
    case "user":
      return (
        <>
          {row.startsTask && <hr className="task-start" />}
          <div className="row user">
            <div className="bubble">
              {row.spans.map((s) => s.text).join("")}
            </div>
          </div>
        </>
      );
    case "text":
      return (
        <div className="row model">
          <MarkdownText text={row.text} onLink={store.openUrl} />
        </div>
      );
    case "tool":
      return <ToolLine row={row} chatId={chatId} store={store} />;
    case "retry":
      return live ? (
        <Countdown row={row} />
      ) : (
        <div className="row quiet">{retryDoneCopy(row.reason)}</div>
      );
    case "note":
      return <div className="row quiet">{row.text}</div>;
    case "stop":
      return <div className="row stop">{row.message}</div>;
    case "proposal":
      return <ProposalRow row={row} store={store} chatId={chatId} />;
    case "gateCard":
      return <GateCard row={row} store={store} chatId={chatId} />;
    case "reviewCard":
      return <ReviewCard row={row} store={store} chatId={chatId} />;
    case "ask":
      return <AskView store={store} chatId={chatId} row={row} />;
    case "taskEnd":
      return <TaskEnd row={row} store={store} chatId={chatId} />;
    case "taskDiscarded":
      return <TaskDiscarded row={row} />;
  }
});

// TC1: the finish summary as the model's closing message, in the text row's style.
const Closing = memo(function Closing({
  text,
  store,
}: {
  text: string;
  store: AppStore;
}) {
  return (
    <div className="row model">
      <MarkdownText text={text} onLink={store.openUrl} />
    </div>
  );
});

const NO_OPEN_GROUPS: Readonly<Record<string, true>> = {};

// U6: a dot and the seconds since the run started, only when this window saw it start; the seconds stop while the window is hidden.
function WorkingLine({ store, chatId }: { store: AppStore; chatId: string }) {
  const since = useAppState(store, (s) =>
    s.workingSince?.chatId === chatId ? s.workingSince.at : null,
  );
  const gate = useAppState(store, (s) => s.views[chatId]?.gate ?? null);
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (since === null) {
      return undefined;
    }
    let timer: number | undefined;
    const tick = () => {
      window.clearInterval(timer);
      timer = undefined;
      setNow(Date.now());
      if (document.visibilityState === "visible") {
        timer = window.setInterval(() => {
          setNow(Date.now());
        }, 1000);
      }
    };
    tick();
    document.addEventListener("visibilitychange", tick);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", tick);
    };
  }, [since]);
  return (
    <div className="row quiet working">
      <span className="working-dot" aria-hidden="true" />
      <span>
        {gate === null ? (
          LIVE_COPY.working
        ) : (
          <Escaped text={gateWorkingCopy(gate.progress)} oneLine />
        )}
        {since !== null && (
          <span className="elapsed">
            {" "}
            {LIVE_COPY.seconds(Math.max(0, Math.floor((now - since) / 1000)))}
          </span>
        )}
        {" · "}
        {LIVE_COPY.escToStop}
      </span>
    </div>
  );
}

export function ChatRows({
  store,
  chatId,
}: {
  store: AppStore;
  chatId: string;
}) {
  const view = useAppState(store, (s) => s.views[chatId]);
  const state = useAppState(
    store,
    (s) => s.sidebar[chatId]?.info.state ?? null,
  );
  const parent = useRef<HTMLDivElement>(null);
  const atBottom = useRef(true);
  const rows = view?.rows;
  const openGroups =
    useAppState(store, (s) => s.toolGroups[chatId]) ?? NO_OPEN_GROUPS;
  const undos = useAppState(store, (s) => s.undos);
  const items = useMemo(
    () => displayRows(rows ?? [], state === "running", openGroups, undos),
    [rows, state, openGroups, undos],
  );
  // TF2: opening or closing a group keeps its line where it is; sticking to the bottom resumes once the reader scrolls back down.
  const toggleGroup = useCallback(
    (groupId: string) => {
      atBottom.current = false;
      store.toggleToolGroup(chatId, groupId);
    },
    [store, chatId],
  );
  const virtualizer = useVirtualizer({
    count: items.length,
    getScrollElement: () => parent.current,
    estimateSize: () => 44,
    overscan: 8,
    getItemKey: (i) => items[i]?.key ?? i,
  });
  const total = virtualizer.getTotalSize();
  const working = view !== undefined && isWorking(view, state === "running");
  const waiting = useAppState(store, (s) => liveAsk(s.views[chatId]) !== null);
  const reveal = useAppState(store, (s) => s.reveal === chatId);
  const revealReview = useAppState(store, (s) => s.revealReview);
  useAskKeys(store, chatId, parent);
  useLayoutEffect(() => {
    const el = parent.current;
    if (el !== null && atBottom.current) {
      el.scrollTop = el.scrollHeight;
    }
  }, [items, total, working, waiting]);
  // P2.6 P7, TR2, O9 V8: Ctrl+J, a notification or Bring back now brings the waiting card into view once it is shown, at its display row.
  useEffect(() => {
    if (!reveal) {
      return;
    }
    const open = store.getSnapshot().views[chatId];
    const review = pendingReview(open);
    const card =
      revealReview === null
        ? (liveAsk(open) ?? review)
        : review?.cardId === revealReview
          ? review
          : null;
    const at =
      card === null
        ? -1
        : items.findIndex((d) => d.kind === "row" && d.row === card);
    if (at >= 0) {
      virtualizer.scrollToIndex(at, {
        align: card?.kind === "reviewCard" ? "start" : "center",
      });
      store.revealed();
    }
  }, [reveal, revealReview, items, store, chatId, virtualizer]);
  const lastSeq = view?.lastSeq ?? 0;
  return (
    <div
      ref={parent}
      className="rows"
      onScroll={(e) => {
        const el = e.currentTarget;
        atBottom.current =
          el.scrollHeight - el.scrollTop - el.clientHeight < 32;
      }}
      onClickCapture={(e) => {
        if (
          e.target instanceof Element &&
          e.target.closest("[aria-expanded]") !== null
        ) {
          atBottom.current = false;
        }
      }}
    >
      <div className="rows-inner" style={{ height: total }}>
        {virtualizer.getVirtualItems().map((item) => {
          const shown = items[item.index];
          if (shown === undefined) {
            return null;
          }
          let content: ReactElement;
          if (shown.kind === "toolGroup") {
            content = (
              <ToolGroupLine
                group={shown.group}
                open={shown.open}
                onToggle={toggleGroup}
              />
            );
          } else if (shown.kind === "closing") {
            content = <Closing text={shown.text} store={store} />;
          } else {
            const row = shown.row;
            const live =
              row.kind === "retry" &&
              row.seq === lastSeq &&
              state === "running";
            content = (
              <RowView row={row} live={live} chatId={chatId} store={store} />
            );
          }
          return (
            <div
              key={item.key}
              data-index={item.index}
              ref={virtualizer.measureElement}
              className={
                shown.kind === "row" && shown.inGroup
                  ? "row-slot in-group"
                  : "row-slot"
              }
              style={{ transform: `translateY(${String(item.start)}px)` }}
            >
              {content}
            </div>
          );
        })}
      </div>
      {waiting ? (
        <div className="row quiet working">{CARD_COPY.waiting}</div>
      ) : (
        working && <WorkingLine store={store} chatId={chatId} />
      )}
      <TaskActions store={store} chatId={chatId} />
    </div>
  );
}
