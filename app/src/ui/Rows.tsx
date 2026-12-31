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
import {
  type Row,
  firstWaiting,
  isWorking,
  liveAsk,
  pendingReview,
  runStart,
  waitingGate,
} from "../model/chat";
import { displayRows } from "../model/fold";
import { datesAbove } from "../model/times";
import {
  AUTO_COPY,
  CARD_COPY,
  LIVE_COPY,
  START_COPY,
  WAITING_LINE,
  gateWorkingCopy,
  pendingToolLabel,
  retryCopy,
  retryDoneCopy,
} from "../model/copy";
import { MODEL_COPY, WAY_COPY } from "../model/modelCopy";
import { HELIUM, type Way, type Ways, modelName } from "../model/models";
import { type AppStore, useAppState } from "../model/store";
import { AskView, Escaped, inView, useAskKeys } from "./AskCard";
import {
  ChatMoved,
  Checking,
  NotPickedUp,
  OtherBranch,
  PickedUp,
} from "./CatchUp";
import { useFadeArrivedRows, useLiveSpan } from "./arrivals";
import { folderName } from "./Chrome";
import { GateCard } from "./Gate";
import { NotedRow } from "./dreams/Noted";
import { Helped, TaskNotice } from "./memory/Helped";
import { ProposalRow } from "./Onboarding";
import { Button } from "./parts/Button";
import { Fold } from "./parts/Fold";
import { ReviewCard } from "./Review";
import { DateLine, RowTime } from "./RowTime";
import { TaskActions, TaskDiscarded, TaskEnd } from "./Tasks";
import { ToolGroupLine } from "./ToolGroup";
import { CopyButton, readOnlyLine } from "./Workspace";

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
  return (
    <div className="row quiet">{retryCopy(row.reason, left, row.provider)}</div>
  );
}

// pol1 TB4, TB7: off it keeps the focus, and the focus goes to the message box with it.
function TryAgain({
  store,
  chatId,
  stopId,
}: {
  store: AppStore;
  chatId: string;
  stopId: string;
}) {
  const ref = useRef<HTMLButtonElement>(null);
  const off = useAppState(
    store,
    (s) => s.connection !== "connected" || s.tryingAgain[chatId] === stopId,
  );
  useLayoutEffect(() => {
    const button = ref.current;
    return () => {
      if (document.activeElement === button && store.isOnScreen(chatId)) {
        store.focusMessageBox();
      }
    };
  }, [store, chatId]);
  return (
    <Button
      ref={ref}
      data-try-again=""
      data-row={stopId}
      aria-disabled={off || undefined}
      onClick={() => {
        void store.tryAgain(chatId, stopId);
      }}
    >
      {CARD_COPY.tryAgain}
    </Button>
  );
}

function StopRow({
  row,
  ways,
  store,
  chatId,
}: {
  row: Extract<Row, { kind: "stop" }>;
  ways: Ways | undefined;
  store: AppStore;
  chatId: string;
}) {
  const canTry = useAppState(store, () => store.stopToTry(chatId) === row.id);
  const text =
    row.reason === "declined"
      ? WAY_COPY.declined(row.declined?.explanation ?? null)
      : row.message;
  return (
    <>
      {row.isHalf && <div className="row quiet">{WAY_COPY.half}</div>}
      <div
        className={ways?.isSolved === true ? "row stop is-solved" : "row stop"}
      >
        <span className="stop-text">
          <LongText text={ways?.text ?? text} />
        </span>
        {ways !== undefined ? (
          <WayButtons
            store={store}
            chatId={chatId}
            stopId={row.id}
            ways={ways}
          />
        ) : (
          canTry && <TryAgain store={store} chatId={chatId} stopId={row.id} />
        )}
      </div>
    </>
  );
}

// Claude C5 C3: below the last change of model after a stop, what may be done now.
function WaysRow({
  store,
  chatId,
  stopId,
  ways,
}: {
  store: AppStore;
  chatId: string;
  stopId: string;
  ways: Ways;
}) {
  return (
    <div className={ways.isSolved ? "row stop is-solved" : "row stop"}>
      {ways.text !== null && <span className="stop-text">{ways.text}</span>}
      <WayButtons store={store} chatId={chatId} stopId={stopId} ways={ways} />
    </div>
  );
}

function WayButtons({
  store,
  chatId,
  stopId,
  ways,
}: {
  store: AppStore;
  chatId: string;
  stopId: string;
  ways: Ways;
}) {
  const off = useAppState(
    store,
    (s) => s.connection !== "connected" || s.tryingAgain[chatId] === stopId,
  );
  const isPicking = useAppState(
    store,
    (s) => s.models.pending[chatId] !== undefined,
  );
  const isOff = (way: Way) =>
    way !== "write" && (off || (way === "switchGemini" && isPicking));
  const act: Record<Way, () => void> = {
    write: () => {
      store.focusMessageBox();
    },
    switch: () => {
      store.picks.openMenu(chatId);
    },
    switchGemini: () => {
      void store.picks.setModel(chatId, HELIUM);
    },
    addKey: () => {
      store.picks.askKeyForStop(chatId, false);
    },
    replaceKey: () => {
      store.picks.askKeyForStop(chatId, true);
    },
    continue: () => {
      void store.goOn(chatId, stopId);
    },
    tryAgain: () => {
      void store.goOn(chatId, stopId);
    },
  };
  return ways.actions.map((way) => (
    <Button
      key={way}
      data-way={way}
      aria-disabled={isOff(way) || undefined}
      onClick={() => {
        if (!isOff(way)) {
          act[way]();
        }
      }}
    >
      {WAY_COPY[way]}
    </Button>
  ));
}

const LINES_SHOWN = 3;

// Claude C5 C2: a long text shows three lines, and the rest on a click.
function LongText({ text }: { text: string }) {
  const ref = useRef<HTMLSpanElement>(null);
  const [isOpen, setOpen] = useState(false);
  const [isCut, setCut] = useState(false);
  useLayoutEffect(() => {
    const el = ref.current;
    if (el === null || isOpen || typeof ResizeObserver === "undefined") {
      return undefined;
    }
    const look = () => {
      setCut(el.scrollHeight > el.clientHeight + 1);
    };
    look();
    const seen = new ResizeObserver(look);
    seen.observe(el);
    return () => {
      seen.disconnect();
    };
  }, [text, isOpen]);
  return (
    <>
      <span
        ref={ref}
        className={isOpen ? "long-text" : "long-text is-cut"}
        style={isOpen ? undefined : { WebkitLineClamp: LINES_SHOWN }}
      >
        <Escaped text={text} />
      </span>
      {(isCut || isOpen) && (
        <Button
          kind="link"
          aria-expanded={isOpen}
          onClick={() => {
            setOpen(!isOpen);
          }}
        >
          {isOpen ? MODEL_COPY.less : MODEL_COPY.more}
        </Button>
      )}
    </>
  );
}

function AgentNote({ text, at }: { text: string; at: string | undefined }) {
  return (
    <div className="row agent-note">
      <LongText text={text.trim()} />
      <RowTime at={at} onHover />
    </div>
  );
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
  const label =
    refused ?? row.display ?? row.label ?? pendingToolLabel(row.name);
  // O9 G4: its line and result carry check output and the completion judge's reasons.
  const finish = row.name === "finish_task";
  return (
    <div className={`row tool ${row.outcome ?? "pending"}`}>
      <Fold
        open={open}
        onToggle={toggle}
        line={
          <>
            <Escaped text={label} oneLine />
            {verdict !== null && (
              <>
                {" · "}
                <Escaped text={AUTO_COPY.autoAllowed(verdict.label)} />
              </>
            )}
          </>
        }
      >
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
      </Fold>
      <RowTime at={row.at} onHover />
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
      <Fold
        open={open}
        onToggle={() => {
          setOpen(!open);
        }}
        line={<Escaped text={AUTO_COPY.blockedLabel(label)} />}
      >
        <div className="tool-detail">
          {typeof action === "string" && (
            <pre className="ask-block ask-command">
              <Escaped text={action} />
            </pre>
          )}
          <p>{AUTO_COPY.blockedDetail}</p>
          {repeat && <p>{AUTO_COPY.blockedRepeat}</p>}
        </div>
      </Fold>
      <RowTime at={row.at} onHover />
    </div>
  );
}

const RowView = memo(function RowView({
  row,
  live,
  afterAnswer,
  copy,
  asNote,
  isLeft,
  ways,
  chatId,
  store,
}: {
  row: Row;
  live: boolean;
  afterAnswer: boolean;
  asNote: boolean;
  isLeft: boolean;
  ways: Ways | undefined;
  copy: boolean;
  chatId: string;
  store: AppStore;
}) {
  switch (row.kind) {
    case "user":
      return (
        <>
          {row.startsTask && !afterAnswer && <hr className="task-start" />}
          <div className="row user">
            <RowTime at={row.at} />
            <div className="bubble">
              {row.spans.map((s) => s.text).join("")}
            </div>
          </div>
          {row.taskId !== null && (
            <TaskNotice
              store={store}
              chatId={chatId}
              row={row.id}
              taskId={row.taskId}
            />
          )}
        </>
      );
    case "agentNote":
      return <AgentNote text={row.text} at={row.at} />;
    case "model":
      return (
        <div className="row quiet">
          <Escaped text={MODEL_COPY.now(modelName(row.model))} oneLine />
        </div>
      );
    case "text":
      return asNote ? (
        <AgentNote text={row.text} at={row.at} />
      ) : (
        <div className="answer">
          <div className="row model">
            <MarkdownText text={row.text} onLink={store.openUrl} />
          </div>
          {copy && <CopyButton text={row.text} />}
          <RowTime at={row.at} onHover />
        </div>
      );
    case "tool":
      return <ToolLine row={row} chatId={chatId} store={store} />;
    case "retry":
      return live ? (
        <Countdown row={row} />
      ) : (
        <div className="row quiet">
          {retryDoneCopy(row.reason, row.provider, isLeft)}
        </div>
      );
    case "note":
      return <div className="row quiet">{row.text}</div>;
    case "noted":
      return <NotedRow store={store} chatId={chatId} row={row} />;
    case "pickedUp":
      return <PickedUp row={row} store={store} chatId={chatId} />;
    case "notPickedUp":
      return <NotPickedUp row={row} store={store} chatId={chatId} />;
    case "otherBranch":
      return <OtherBranch row={row} store={store} chatId={chatId} />;
    case "chatMoved":
      return <ChatMoved row={row} />;
    case "stop":
      return <StopRow row={row} ways={ways} store={store} chatId={chatId} />;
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
  at,
  copy,
  store,
}: {
  text: string;
  at: string | undefined;
  copy: boolean;
  store: AppStore;
}) {
  return (
    <div className="answer">
      <div className="row model">
        <MarkdownText text={text} onLink={store.openUrl} />
      </div>
      {copy && <CopyButton text={text} />}
      <RowTime at={at} onHover />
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

// UI-1 NC2: what a new chat shows until its first message; the copy's line only while there is or will be a copy.
function NewChatText({ store, chatId }: { store: AppStore; chatId: string }) {
  const folder = useAppState(
    store,
    (s) => s.sidebar[chatId]?.info.folder ?? "",
  );
  const copied = useAppState(store, () => store.hasCopy(chatId));
  return (
    <div className="start new-chat-text">
      <h2>{START_COPY.chatTitle}</h2>
      {copied && (
        <p>
          {START_COPY.chatBefore}
          <code>
            <Escaped text={folderName(folder)} oneLine />
          </code>
          {START_COPY.chatAfter}
        </p>
      )}
    </div>
  );
}

function lineFor(row: Row): readonly [string, string] {
  switch (row.kind) {
    case "gateCard":
      return WAITING_LINE.gate;
    case "reviewCard":
      return WAITING_LINE.review;
    default:
      return row.kind === "ask" && row.offer === "init"
        ? WAITING_LINE.init
        : WAITING_LINE.permission;
  }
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
  const height = useRef(0);
  const rows = view?.rows;
  const openGroups =
    useAppState(store, (s) => s.toolGroups[chatId]) ?? NO_OPEN_GROUPS;
  const undos = useAppState(store, (s) => s.undos);
  const model = useAppState(store, () => store.picks.modelOf(chatId));
  const ways = useAppState(store, () => store.picks.waysOf(chatId));
  const stopId = view?.stopId ?? null;
  const items = useMemo(
    () =>
      displayRows(rows ?? [], state === "running", openGroups, undos, {
        model,
        stopId,
        ways,
      }),
    [rows, state, openGroups, undos, model, stopId, ways],
  );
  const dates = useMemo(() => datesAbove(items), [items]);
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
  useFadeArrivedRows(useLiveSpan(store, chatId), view, items, parent);
  const total = virtualizer.getTotalSize();
  const working = view !== undefined && isWorking(view, state === "running");
  const checking = useAppState(
    store,
    (s) => s.workspaces[chatId]?.catchingUp === true,
  );
  // Its slot is placed by `top`: a pinned part inside a moved slot sticks as if the slot had not moved.
  const liveCard = liveAsk(view);
  const waiting = liveCard !== null;
  const reveal = useAppState(store, (s) => s.reveal === chatId);
  const revealReview = useAppState(store, (s) => s.revealReview);
  const review = pendingReview(view);
  const waitingCard =
    revealReview === null
      ? firstWaiting(view)
      : review?.cardId === revealReview
        ? review
        : null;
  useAskKeys(store, chatId, parent);
  const running = state === "running" || state === "interrupted";
  const isNew = useAppState(store, () => store.isNewChat(chatId));
  const inRun = useMemo(
    () =>
      new Set(
        running && rows !== undefined
          ? rows.slice(runStart(rows)).map((r) => r.id)
          : [],
      ),
    [rows, running],
  );
  const cards: Row[] = [
    liveAsk(view),
    waitingGate(view),
    running ? null : review,
  ].filter((r) => r !== null);
  const [hiddenId, setHiddenId] = useState<string | null>(null);
  const waitingLine = useRef<HTMLButtonElement>(null);
  const focusCard = useRef<string | null>(null);
  const cardEl = (id: string) =>
    [
      ...(parent.current?.querySelectorAll<HTMLElement>("[data-card]") ?? []),
    ].find((el) => el.dataset.card === id) ?? null;
  // UI-1 PL1, PL4: the first waiting card that P2.6 P3's test calls out of view.
  const look = () => {
    const out = cards.find((c) => !inView(cardEl(c.id), parent.current));
    // AC3: the line stays while it has the focus, so that never falls to nothing.
    if (out !== undefined || document.activeElement !== waitingLine.current) {
      setHiddenId(out?.id ?? null);
    }
    const wanted = showTop.current === null ? null : cardEl(showTop.current);
    if (wanted !== null && parent.current !== null) {
      showTop.current = null;
      if (tallCard(parent.current) === wanted) {
        virtualizer.scrollToOffset(topOf(parent.current, wanted));
        stuckTop.current = parent.current.scrollTop;
        followAfter.current = true;
      }
    }
    if (focusCard.current !== null) {
      const el = cardEl(focusCard.current);
      if (el !== null) {
        focusCard.current = null;
        el.focus({ preventScroll: true });
      }
    }
  };
  // UI-3 NL5a: at its end, a chat with a waiting card taller than the view shows the card's top.
  const stuckTop = useRef<number | null>(null);
  const followAfter = useRef(false);
  const tallCard = (el: HTMLElement) => {
    const card = el.querySelector<HTMLElement>("[data-ask-live]");
    return card !== null && card.offsetHeight > el.clientHeight ? card : null;
  };
  const topOf = (el: HTMLElement, card: HTMLElement) =>
    el.scrollTop +
    card.getBoundingClientRect().top -
    el.getBoundingClientRect().top;
  const stick = (el: HTMLElement) => {
    const card = tallCard(el);
    el.scrollTop = card === null ? el.scrollHeight : topOf(el, card);
    stuckTop.current = el.scrollTop;
    followAfter.current = card !== null;
  };
  const latestStick = useRef(stick);
  latestStick.current = stick;
  const showTop = useRef<string | null>(null);
  const latestLook = useRef(look);
  latestLook.current = look;
  const hidden = cards.find((c) => c.id === hiddenId);
  const show = (row: Row, byKey: boolean) => {
    const at = items.findIndex((d) => d.kind === "row" && d.row === row);
    if (at < 0) {
      return;
    }
    focusCard.current = byKey ? row.id : null;
    showTop.current = row.id;
    virtualizer.scrollToIndex(at, {
      align: row.kind === "reviewCard" ? "start" : "center",
    });
    look();
  };
  // UI-4 SP: a chat opens at its end, whatever was done in the one before it.
  useLayoutEffect(() => {
    atBottom.current = true;
    followAfter.current = false;
  }, [chatId]);
  useLayoutEffect(() => {
    const el = parent.current;
    if (el === null) {
      return;
    }
    if (!waiting && followAfter.current) {
      followAfter.current = false;
      atBottom.current = true;
    }
    if (atBottom.current) {
      latestStick.current(el);
    }
  }, [items, total, working, checking, waiting, view?.pending]);
  useLayoutEffect(() => {
    latestLook.current();
  });
  // UI-1 MO2: the composer growing or shrinking keeps a chat at its end there; any other keeps its place.
  useEffect(() => {
    const el = parent.current;
    if (el === null || typeof ResizeObserver === "undefined") {
      return undefined;
    }
    const watch = new ResizeObserver(() => {
      height.current = el.clientHeight;
      if (atBottom.current) {
        latestStick.current(el);
      }
      latestLook.current();
    });
    watch.observe(el);
    return () => {
      watch.disconnect();
    };
  }, []);
  // P2.6 P7, TR2, O9 V8: Ctrl+J, a notification or Bring back now brings the waiting card into view once it is shown, at its display row.
  useEffect(() => {
    if (!reveal || waitingCard === null) {
      return;
    }
    const at = items.findIndex(
      (d) => d.kind === "row" && d.row === waitingCard,
    );
    if (at >= 0) {
      showTop.current = waitingCard.id;
      virtualizer.scrollToIndex(at, {
        align: waitingCard.kind === "reviewCard" ? "start" : "center",
      });
      store.revealed();
    }
  }, [reveal, waitingCard, items, store, virtualizer]);
  // M5 TL3: back from a memory, the link that opened it is in view with the focus, once the rows above it have their real heights.
  const place = useAppState(store, (s) =>
    s.chatPlace?.chatId === chatId ? s.chatPlace : null,
  );
  useEffect(() => {
    if (place === null) {
      return undefined;
    }
    const at = items.findIndex(
      (d) =>
        (d.kind === "row" || d.kind === "helped") && d.row.id === place.row,
    );
    if (at < 0) {
      store.placed();
      return undefined;
    }
    atBottom.current = false;
    virtualizer.scrollToIndex(at, { align: "center" });
    let frame = 0;
    let left = 60;
    let last: number | null = null;
    const settle = () => {
      const link = [
        ...(parent.current?.querySelectorAll<HTMLElement>("[data-from]") ?? []),
      ].find((el) => el.dataset.from === place.key);
      const top = link?.getBoundingClientRect().top ?? null;
      left -= 1;
      if ((top !== null && top === last) || left === 0) {
        link?.focus();
        store.placed();
        return;
      }
      last = top;
      frame = requestAnimationFrame(settle);
    };
    frame = requestAnimationFrame(settle);
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [place, items, store, virtualizer]);
  // Catch-up A4b, A5: the line of a move and the card a line names come into view with the focus.
  const wanted = useAppState(store, (s) => s.rowWanted[chatId] ?? null);
  useEffect(() => {
    if (wanted === null) {
      return undefined;
    }
    const at = items.findIndex((d) => d.kind === "row" && d.row.id === wanted);
    if (at < 0) {
      store.wentToRow();
      return undefined;
    }
    atBottom.current = at === items.length - 1;
    virtualizer.scrollToIndex(at, { align: "center" });
    let left = 60;
    let frame = 0;
    const settle = () => {
      const el = [
        ...(parent.current?.querySelectorAll<HTMLElement>(
          "[data-row], [data-card]",
        ) ?? []),
      ].find((e) => (e.dataset.row ?? e.dataset.card) === wanted);
      left -= 1;
      if (el === undefined && left > 0) {
        frame = requestAnimationFrame(settle);
        return;
      }
      el?.focus();
      store.wentToRow();
    };
    settle();
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [wanted, items, store, virtualizer]);
  const lastSeq = view?.lastSeq ?? 0;
  return (
    <div className="rows-pane">
      <div
        ref={parent}
        className={cards.length > 0 ? "rows with-card" : "rows"}
        onScroll={(e) => {
          const el = e.currentTarget;
          // A scroll the resize itself caused can arrive before the observer; only the observer may answer it.
          if (el.clientHeight === height.current || height.current === 0) {
            const card = tallCard(el);
            atBottom.current =
              card === null
                ? el.scrollHeight - el.scrollTop - el.clientHeight < 32
                : Math.abs(el.scrollTop - (stuckTop.current ?? -1)) <= 1;
            followAfter.current &&= card !== null && inView(card, el);
          }
          look();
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
        {isNew && <NewChatText store={store} chatId={chatId} />}
        <div className="rows-inner" style={{ height: total }}>
          {virtualizer.getVirtualItems().map((item) => {
            const shown = items[item.index];
            if (shown === undefined) {
              return null;
            }
            const date = dates.get(shown.key);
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
              content = (
                <Closing
                  text={shown.text}
                  at={shown.at}
                  copy={!inRun.has(shown.rowId)}
                  store={store}
                />
              );
            } else if (shown.kind === "helped") {
              content = (
                <div className="row task-divider quiet-end">
                  <Helped
                    store={store}
                    chatId={chatId}
                    row={shown.row.id}
                    memories={shown.row.memories}
                    more={shown.row.memoriesMore}
                  />
                </div>
              );
            } else if (shown.kind === "ways") {
              content = (
                <WaysRow
                  store={store}
                  chatId={chatId}
                  stopId={stopId ?? ""}
                  ways={shown.ways}
                />
              );
            } else {
              const row = shown.row;
              const live =
                row.kind === "retry" &&
                row.seq === lastSeq &&
                state === "running";
              content = (
                <RowView
                  row={row}
                  live={live}
                  afterAnswer={shown.afterAnswer === true}
                  copy={!inRun.has(row.id)}
                  asNote={shown.asNote === true}
                  isLeft={shown.isLeft === true}
                  ways={shown.ways}
                  chatId={chatId}
                  store={store}
                />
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
                style={
                  shown.kind === "row" && shown.row === liveCard
                    ? { top: item.start }
                    : { transform: `translateY(${String(item.start)}px)` }
                }
              >
                {date !== undefined && <DateLine date={date} />}
                {shown.kind === "row" && shown.taskAbove === true && (
                  <hr className="task-start" />
                )}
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
        {checking && !waiting && !working && (
          <Checking store={store} chatId={chatId} />
        )}
        <TaskActions store={store} chatId={chatId} />
        <div className="rows-spare" />
      </div>
      {hidden !== undefined && (
        <div className="waiting-slot">
          <Button
            ref={waitingLine}
            className="waiting-line"
            onBlur={() => {
              queueMicrotask(() => {
                latestLook.current();
              });
            }}
            onMouseDown={(e) => {
              e.preventDefault();
            }}
            onClick={(e) => {
              show(hidden, e.detail === 0);
            }}
          >
            <span className="waiting-what">{lineFor(hidden)[0]}</span>{" "}
            <span className="waiting-show">{lineFor(hidden)[1]}</span>
          </Button>
        </div>
      )}
    </div>
  );
}
