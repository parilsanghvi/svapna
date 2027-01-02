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
  isReplayed,
  isWorking,
  isOutsideTool,
  liveAsk,
  pendingReview,
  runStart,
  waitingGate,
  waitingPlan,
} from "../model/chat";
import type { AnswerFiles } from "../model/fileNames";
import { type DisplayRow, answerFiles, displayRows } from "../model/fold";
import { appKeyOf } from "../model/keys";
import { datesAbove } from "../model/times";
import {
  AUTO_COPY,
  CARD_COPY,
  JUMP_COPY,
  LIVE_COPY,
  START_COPY,
  WAITING_LINE,
  gateWorkingCopy,
  pendingToolLabel,
  retryCopy,
  retryDoneCopy,
  SUMMARY_COPY,
} from "../model/copy";
import { MODEL_COPY, WAY_COPY } from "../model/modelCopy";
import { HELIUM, type Way, type Ways, modelName } from "../model/models";
import { SEARCH_COPY } from "../model/search";
import { type AppStore, useAppState } from "../model/store";
import { AskView, Escaped, inView, useAskKeys } from "./AskCard";
import {
  ChatMoved,
  Checking,
  NotPickedUp,
  OtherBranch,
  PickedUp,
} from "./CatchUp";
import { FindBar } from "./find/FindBar";
import { useFadeArrivedRows, useLiveSpan } from "./arrivals";
import { fallbackFocus } from "./Cards";
import { folderName } from "./Chrome";
import { PlanCard } from "./PlanCard";
import { GateCard } from "./Gate";
import { NotedRow } from "./dreams/Noted";
import { Helped, TaskNotice } from "./memory/Helped";
import { keysStandDown } from "./Keys";
import { ProposalRow } from "./Onboarding";
import { Button } from "./parts/Button";
import { Fold, useDetail } from "./parts/Fold";
import { Icon } from "./parts/Icon";
import { ReviewCard } from "./Review";
import { DateLine, RowTime } from "./RowTime";
import { TaskActions, TaskDiscarded, TaskEnd } from "./Tasks";
import { ToolGroupLine } from "./ToolGroup";
import { OutsideToolLine } from "./OutsideLine";
import { useToolLine } from "./toolLine";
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
  label,
}: {
  store: AppStore;
  chatId: string;
  stopId: string;
  label: string;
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
      {label}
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
          canTry && (
            <TryAgain
              store={store}
              chatId={chatId}
              stopId={row.id}
              label={
                row.reason === "interruptedByRestart"
                  ? CARD_COPY.resume
                  : CARD_COPY.tryAgain
              }
            />
          )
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
  const [open, toggleOpen] = useToolLine(store, chatId, row.id);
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
  const { resultSeq } = row;
  const isBlocked = verdict?.outcome === "blocked";
  useEffect(() => {
    if (open && !isBlocked && resultSeq !== null) {
      void store.fetchToolResult(chatId, resultSeq);
    }
  }, [store, chatId, open, isBlocked, resultSeq]);
  if (verdict?.outcome === "blocked") {
    return (
      <BlockedLine
        row={row}
        label={verdict.label}
        repeat={verdict.repeat}
        open={open}
        onToggle={toggleOpen}
      />
    );
  }
  const label =
    refused ?? row.display ?? row.label ?? pendingToolLabel(row.name);
  return (
    <div className={`row tool ${row.outcome ?? "pending"}`}>
      <Fold
        open={open}
        onToggle={toggleOpen}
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
            <pre data-tool-result="">
              {result === undefined ? (
                LIVE_COPY.loading
              ) : (
                <Escaped text={result} />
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
  open,
  onToggle,
}: {
  row: Extract<Row, { kind: "tool" }>;
  label: string;
  repeat: boolean;
  open: boolean;
  onToggle: () => void;
}) {
  const action =
    row.name === "run_shell" ? row.args.command : (row.args.path ?? null);
  return (
    <div className="row tool error blocked">
      <Fold
        open={open}
        onToggle={onToggle}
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
  files,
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
  files: AnswerFiles | null;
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
    case "summary":
      return <SummaryRow row={row} store={store} />;
    case "text":
      return asNote ? (
        <AgentNote text={row.text} at={row.at} />
      ) : (
        <div className="answer">
          <div className="row model">
            <MarkdownText
              text={row.text}
              done={row.done}
              onLink={store.openUrl}
              files={files}
              onFile={store.openNamed}
            />
          </div>
          {copy && <CopyButton text={row.text} />}
          <RowTime at={row.at} onHover />
        </div>
      );
    case "tool":
      return isOutsideTool(row.name) ? (
        <OutsideToolLine row={row} chatId={chatId} store={store} />
      ) : (
        <ToolLine row={row} chatId={chatId} store={store} />
      );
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
    case "planCard":
      return <PlanCard row={row} store={store} chatId={chatId} />;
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
  files,
  store,
}: {
  text: string;
  at: string | undefined;
  copy: boolean;
  files: AnswerFiles | null;
  store: AppStore;
}) {
  return (
    <div className="answer">
      <div className="row model">
        <MarkdownText
          text={text}
          done
          onLink={store.openUrl}
          files={files}
          onFile={store.openNamed}
        />
      </div>
      {copy && <CopyButton text={text} />}
      <RowTime at={at} onHover />
    </div>
  );
});

// One display row, on the page or drawn for find.
function ShownRow({
  shown,
  live,
  copy,
  files,
  chatId,
  stopId,
  store,
  onToggleGroup,
}: {
  shown: DisplayRow;
  live: boolean;
  copy: boolean;
  files: AnswerFiles | null;
  chatId: string;
  stopId: string;
  store: AppStore;
  onToggleGroup: (groupId: string) => void;
}): ReactElement {
  switch (shown.kind) {
    case "toolGroup":
      return (
        <ToolGroupLine
          group={shown.group}
          open={shown.open}
          onToggle={onToggleGroup}
        />
      );
    case "closing":
      return (
        <Closing
          text={shown.text}
          at={shown.at}
          copy={copy}
          files={files}
          store={store}
        />
      );
    case "helped":
      return (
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
    case "row":
      return (
        <RowView
          row={shown.row}
          live={live}
          afterAnswer={shown.afterAnswer === true}
          copy={copy}
          files={files}
          asNote={shown.asNote === true}
          isLeft={shown.isLeft === true}
          ways={shown.ways}
          chatId={chatId}
          store={store}
        />
      );
    case "ways":
      return (
        <WaysRow
          store={store}
          chatId={chatId}
          stopId={stopId}
          ways={shown.ways}
        />
      );
  }
}

const NEAR_END = 32;

function distanceToEnd(el: HTMLElement): number {
  return el.scrollHeight - el.scrollTop - el.clientHeight;
}

// pol4 JN1: changes when a row is added or the newest text, call or row goes on, not when an older one is answered or undone.
function endOf(rows: readonly Row[]): readonly unknown[] {
  return [
    rows.length,
    rows.at(-1),
    rows.findLast((r) => r.kind === "text"),
    rows.findLast((r) => r.kind === "tool"),
  ];
}

const NO_OPEN_GROUPS: Readonly<Record<string, true>> = {};
const NO_ROWS: Row[] = [];

// B5 SU10: where older messages were summarised for the model; the summary opens in place.
function SummaryRow({
  row,
  store,
}: {
  row: Extract<Row, { kind: "summary" }>;
  store: AppStore;
}) {
  const [open, setOpen] = useDetail();
  return (
    <div className="row quiet" data-row={row.id} tabIndex={-1}>
      <span>{SUMMARY_COPY.line}</span>{" "}
      <Fold
        inline
        open={open}
        onToggle={() => {
          setOpen(!open);
        }}
        line={open ? SUMMARY_COPY.hide : SUMMARY_COPY.show}
      >
        <div className="plan-text">
          <MarkdownText text={row.text} done onLink={store.openUrl} />
        </div>
      </Fold>
    </div>
  );
}

// U6: a dot and the seconds since the run started, only when this window saw it start; the seconds stop while the window is hidden.
function WorkingLine({ store, chatId }: { store: AppStore; chatId: string }) {
  const since = useAppState(store, (s) =>
    s.workingSince?.chatId === chatId ? s.workingSince.at : null,
  );
  const gate = useAppState(store, (s) => s.views[chatId]?.gate ?? null);
  const isSummarising = useAppState(
    store,
    (s) => s.views[chatId]?.isSummarising === true,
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
        {isSummarising ? (
          SUMMARY_COPY.working
        ) : gate === null ? (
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

// pol4 JN4: the focus goes to the message box with it, so it never falls to nothing.
function JumpToNewest({ onJump }: { onJump: () => void }) {
  const ref = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => {
    const button = ref.current;
    return () => {
      if (document.activeElement === button) {
        const box = document.querySelector<HTMLElement>(".composer textarea");
        (box ?? fallbackFocus())?.focus();
      }
    };
  }, []);
  return (
    <div className="waiting-slot">
      <Button
        ref={ref}
        className="jump"
        onMouseDown={(e) => {
          e.preventDefault();
        }}
        onClick={onJump}
      >
        <Icon name="chevron-down" /> {JUMP_COPY}
      </Button>
    </div>
  );
}

function lineFor(row: Row): readonly [string, string] {
  switch (row.kind) {
    case "gateCard":
      return WAITING_LINE.gate;
    case "reviewCard":
      return WAITING_LINE.review;
    case "planCard":
      return WAITING_LINE.plan;
    default:
      return row.kind === "ask" && row.offer === "init"
        ? WAITING_LINE.init
        : WAITING_LINE.permission;
  }
}

// A card that is read from its title takes the focus there.
const startOf = (card: HTMLElement): HTMLElement =>
  card.querySelector<HTMLElement>("[data-card-start]") ?? card;

const isReadFromTop = (row: Row): boolean =>
  row.kind === "reviewCard" || row.kind === "planCard";

function isHeldEnd(row: Row): boolean {
  return (
    row.kind === "taskEnd" &&
    ["held", "clash", "otherBranch"].includes(row.bringBack?.state ?? "")
  );
}

// pol5 KY4: the first line in view and how far it is scrolled past; a call in a group stands for its group's line.
function firstLine(
  el: HTMLElement,
  items: readonly DisplayRow[],
): { key: string; above: number } | null {
  const top = el.getBoundingClientRect().top;
  const slot = [...el.querySelectorAll<HTMLElement>(".row-slot")].find(
    (s) => s.getBoundingClientRect().bottom > top,
  );
  let at = Number(slot?.dataset.index ?? -1);
  const shown = items[at];
  if (slot === undefined || shown === undefined) {
    return null;
  }
  if (shown.kind !== "row" || !shown.inGroup) {
    return { key: shown.key, above: top - slot.getBoundingClientRect().top };
  }
  while (at > 0 && items[at]?.kind !== "toolGroup") {
    at -= 1;
  }
  return { key: items[at]?.key ?? shown.key, above: 0 };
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
  const around = useMemo(
    () => ({ model, stopId, ways }),
    [model, stopId, ways],
  );
  const items = useMemo(
    () =>
      displayRows(rows ?? [], state === "running", openGroups, undos, around),
    [rows, state, openGroups, undos, around],
  );
  const dates = useMemo(() => datesAbove(items), [items]);
  const latestItems = useRef(items);
  latestItems.current = items;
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
    waitingPlan(view, running),
  ].filter((r) => r !== null);
  const [hiddenId, setHiddenId] = useState<string | null>(null);
  // pol4 JN1: what stood at the end when the reader was last there.
  const seenEnd = useRef<{
    chatId: string;
    end: readonly unknown[];
  } | null>(null);
  const [hasNewer, setHasNewer] = useState(false);
  const waitingLine = useRef<HTMLButtonElement>(null);
  const focusCard = useRef<string | null>(null);
  const cardEl = (id: string) =>
    [
      ...(parent.current?.querySelectorAll<HTMLElement>("[data-card]") ?? []),
    ].find((el) => el.dataset.card === id) ?? null;
  // UI-1 PL1, PL4: the first waiting card that P2.6 P3's test calls out of view.
  const look = () => {
    const scroller = parent.current;
    if (scroller !== null) {
      const isAtEnd = atBottom.current || distanceToEnd(scroller) < NEAR_END;
      const end = endOf(rows ?? []);
      if (isAtEnd || seenEnd.current?.chatId !== chatId) {
        seenEnd.current = { chatId, end };
      }
      const seen = seenEnd.current.end;
      setHasNewer(!isAtEnd && end.some((part, i) => part !== seen[i]));
    }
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
        startOf(el).focus({ preventScroll: true });
      }
    }
  };
  // UI-3 NL5a: at its end, a chat with a waiting card taller than the view shows the card's top.
  const stuckTop = useRef<number | null>(null);
  const followAfter = useRef(false);
  const tallCard = (el: HTMLElement) => {
    const card = el.querySelector<HTMLElement>("[data-ask-live]");
    if (card === null) {
      return null;
    }
    // The first line of an MCP tool's card says whose tool it is, so the chat's end never cuts it off (V2.6 MCP5).
    const isCutOff =
      card.classList.contains("out-card") &&
      topOf(el, card) < el.scrollHeight - el.clientHeight;
    return card.offsetHeight > el.clientHeight || isCutOff ? card : null;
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
      align: isReadFromTop(row) ? "start" : "center",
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
  // pol5 KY4: Ctrl+O keeps the line at the top of the view where it is.
  const anchor = useRef<{ key: string; above: number } | null>(null);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (appKeyOf(e) !== "tools" || e.repeat || keysStandDown()) {
        return;
      }
      const el = parent.current;
      if (el !== null && !atBottom.current) {
        anchor.current = firstLine(el, latestItems.current);
      }
      store.toggleToolDetails(chatId);
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [store, chatId]);
  useLayoutEffect(() => {
    const was = anchor.current;
    anchor.current = null;
    const at = was === null ? -1 : items.findIndex((d) => d.key === was.key);
    const start = virtualizer.getOffsetForIndex(at, "start")?.[0];
    if (was !== null && at >= 0 && start !== undefined) {
      virtualizer.scrollToOffset(start + was.above);
    }
  }, [items, virtualizer]);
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
        align: isReadFromTop(waitingCard) ? "start" : "center",
      });
      store.revealed();
    }
  }, [reveal, waitingCard, items, store, virtualizer]);
  // pol3 CE5: a chat that waits without a card shows the task it couldn't bring back, else its end.
  const waitsFor = useAppState(
    store,
    (s) => s.sidebar[chatId]?.info.waitsFor ?? null,
  );
  useEffect(() => {
    const el = parent.current;
    if (
      !reveal ||
      waitingCard !== null ||
      waitsFor === null ||
      el === null ||
      !isReplayed(view)
    ) {
      return;
    }
    const at =
      waitsFor === "bringBack"
        ? items.findLastIndex((d) => d.kind === "row" && isHeldEnd(d.row))
        : -1;
    if (at >= 0) {
      atBottom.current = at === items.length - 1;
      virtualizer.scrollToIndex(at, { align: "center" });
    } else {
      atBottom.current = true;
      latestStick.current(el);
    }
    store.revealed();
  }, [reveal, waitingCard, waitsFor, view, items, store, virtualizer]);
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
        // b4 CV7: the link may be gone meanwhile.
        if (link === undefined && place.key.startsWith("change:")) {
          store.focusMessageBox();
        }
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
      if (el !== undefined) {
        startOf(el).focus();
      }
      store.wentToRow();
    };
    settle();
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [wanted, items, store, virtualizer]);
  const lastSeq = view?.lastSeq ?? 0;
  const links = answerFiles(view?.rows ?? NO_ROWS);
  const drawn = (shown: DisplayRow, live: boolean, copy: boolean) => (
    <ShownRow
      shown={shown}
      live={live}
      copy={copy}
      files={links?.key === shown.key ? links : null}
      chatId={chatId}
      stopId={stopId ?? ""}
      store={store}
      onToggleGroup={toggleGroup}
    />
  );
  const isFinding = useAppState(store, (s) => s.finding !== null);
  const isFromSearch = useAppState(store, (s) => s.search?.backFrom === chatId);
  const boxes = useRef<HTMLDivElement>(null);
  const pane = (
    <div className={isFinding ? "rows-pane is-finding" : "rows-pane"}>
      <div
        ref={parent}
        className={cards.length > 0 || hasNewer ? "rows with-card" : "rows"}
        onScroll={(e) => {
          const el = e.currentTarget;
          // A scroll the resize itself caused can arrive before the observer; only the observer may answer it.
          if (el.clientHeight === height.current || height.current === 0) {
            const card = tallCard(el);
            atBottom.current =
              card === null
                ? distanceToEnd(el) < NEAR_END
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
            const isLive =
              shown.kind === "row" &&
              shown.row.kind === "retry" &&
              shown.row.seq === lastSeq &&
              state === "running";
            const content = drawn(
              shown,
              isLive,
              shown.kind === "closing"
                ? !inRun.has(shown.rowId)
                : shown.kind === "row" && !inRun.has(shown.row.id),
            );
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
      {hidden === undefined && hasNewer && (
        <JumpToNewest
          onJump={() => {
            const el = parent.current;
            if (el !== null) {
              atBottom.current = true;
              stick(el);
              look();
            }
          }}
        />
      )}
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
      {isFinding && <div ref={boxes} className="find-boxes" aria-hidden />}
    </div>
  );
  return (
    <>
      {(isFinding || isFromSearch) && (
        <div className="find-place">
          {isFromSearch && (
            <div className="find-back">
              <Button
                kind="ghost"
                className="back flush"
                onClick={() => {
                  store.backToSearch();
                }}
              >
                {SEARCH_COPY.backToSearch}
              </Button>
            </div>
          )}
          {isFinding && (
            <FindBar
              store={store}
              chatId={chatId}
              rows={rows ?? NO_ROWS}
              running={state === "running"}
              undos={undos}
              isReady={isReplayed(view)}
              list={{
                scroller: parent,
                boxes,
                atBottom,
                items,
                around,
                scrollTo: (at) => {
                  virtualizer.scrollToIndex(at, { align: "center" });
                },
                draw: (shown) => drawn(shown, false, false),
              }}
            />
          )}
        </div>
      )}
      {pane}
    </>
  );
}
