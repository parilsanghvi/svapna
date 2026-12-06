// The chat's rows, virtualised with finished rows memoised, sticking to the bottom while the reader is there (P1.6 S4, A10).
import { useVirtualizer } from "@tanstack/react-virtual";
import { memo, useEffect, useLayoutEffect, useRef, useState } from "react";
import { type Row, isWorking, liveAsk } from "../model/chat";
import {
  CARD_COPY,
  LIVE_COPY,
  pendingToolLabel,
  retryCopy,
  retryDoneCopy,
} from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { AskView, useAskKeys } from "./AskCard";
import { TaskActions, TaskDiscarded, TaskEnd } from "./Tasks";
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
  const toggle = () => {
    setOpen(!open);
    if (!open && row.resultSeq !== null) {
      void store.fetchToolResult(chatId, row.resultSeq);
    }
  };
  const label = refused ?? row.display ?? pendingToolLabel(row.name);
  return (
    <div className={`row tool ${row.outcome ?? "pending"}`}>
      <button
        type="button"
        className="tool-line"
        onClick={toggle}
        aria-expanded={open}
      >
        <span className="caret">{open ? "▾" : "▸"}</span> {label}
      </button>
      {open && (
        <div className="tool-detail">
          <pre>{JSON.stringify(row.args, null, 2)}</pre>
          {row.resultSeq !== null && <pre>{result ?? "Loading…"}</pre>}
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
    case "ask":
      return <AskView store={store} chatId={chatId} row={row} />;
    case "taskEnd":
      return <TaskEnd row={row} store={store} chatId={chatId} />;
    case "taskDiscarded":
      return <TaskDiscarded row={row} />;
  }
});

// U6: a dot and the seconds since the run started, only when this window saw it start; the seconds stop while the window is hidden.
function WorkingLine({ store, chatId }: { store: AppStore; chatId: string }) {
  const since = useAppState(store, (s) =>
    s.workingSince?.chatId === chatId ? s.workingSince.at : null,
  );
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
        {LIVE_COPY.working}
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
  const rows = view?.rows ?? [];
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => parent.current,
    estimateSize: () => 44,
    overscan: 8,
    getItemKey: (i) => rows[i]?.id ?? i,
  });
  const total = virtualizer.getTotalSize();
  const working = view !== undefined && isWorking(view, state === "running");
  const waiting = useAppState(store, (s) => liveAsk(s.views[chatId]) !== null);
  const reveal = useAppState(store, (s) => s.reveal === chatId);
  useAskKeys(store, chatId, parent);
  useLayoutEffect(() => {
    const el = parent.current;
    if (el !== null && atBottom.current) {
      el.scrollTop = el.scrollHeight;
    }
  }, [rows, total, working, waiting]);
  // P2.6 P7: Ctrl+J brings the waiting card into view once it is shown.
  useEffect(() => {
    if (!reveal) {
      return;
    }
    const ask = liveAsk(store.getSnapshot().views[chatId]);
    const at = ask === null ? -1 : rows.indexOf(ask);
    if (at >= 0) {
      virtualizer.scrollToIndex(at, { align: "center" });
      store.revealed();
    }
  }, [reveal, rows, store, chatId, virtualizer]);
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
    >
      <div className="rows-inner" style={{ height: total }}>
        {virtualizer.getVirtualItems().map((item) => {
          const row = rows[item.index];
          if (row === undefined) {
            return null;
          }
          const live =
            row.kind === "retry" && row.seq === lastSeq && state === "running";
          return (
            <div
              key={item.key}
              data-index={item.index}
              ref={virtualizer.measureElement}
              className="row-slot"
              style={{ transform: `translateY(${String(item.start)}px)` }}
            >
              <RowView row={row} live={live} chatId={chatId} store={store} />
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
