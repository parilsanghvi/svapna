// The review card: why svapna holds the tasks, what changed with each file's diff, whose words are whose, and the answer (O9 V).
import { memo, useEffect, useMemo, useRef, useState } from "react";
import type { GateChange } from "../generated/GateChange";
import type { ReviewAnswer } from "../generated/ReviewAnswer";
import type { ReviewCardTask } from "../generated/ReviewCardTask";
import type { ReviewReason } from "../generated/ReviewReason";
import {
  type ReviewCardRow,
  type Row,
  isReplayed,
  pendingReview,
  placeOf,
} from "../model/chat";
import {
  CARD_COPY,
  GATE_COPY,
  LIVE_COPY,
  REVIEW_COPY,
  TASK_COPY,
  pathStatusCopy,
  reviewFoldCopy,
  reviewReasonCopy,
  reviewSectionCopy,
} from "../model/copy";
import { CHANGES_COPY, hiddenLine } from "../model/changes";
import {
  type DiffState,
  type ReviewPart,
  WHOLE_CHANGE,
  diffLines,
  inspects,
  isOnlySection,
  isRead,
  leftToOpen,
  notListed,
  reviewParts,
} from "../model/review";
import { type AppStore, reviewFileKey, useAppState } from "../model/store";
import { escapedText } from "../model/escape";
import { Escaped } from "./AskCard";
import { fallbackFocus } from "./Cards";
import { GateStrip } from "./Gate";
import { Button } from "./parts/Button";
import { Fold, useDetail } from "./parts/Fold";
import { Panel } from "./parts/Panel";

type TaskEndRow = Extract<Row, { kind: "taskEnd" }>;

const QUEUED: DiffState = { state: "loading", reveal: null };
const CAN_OBSERVE = "IntersectionObserver" in window;
const PLACEHOLDER_LINES = 30;
// Only a diff's top edge is watched, since drawing it never moves that; above the view it reaches past --pre-max-height.
const REACH = "1200px 0px 100%";
const LINE_STEP = 100;
const LINES_DRAWN = 3 * LINE_STEP;

const Patch = memo(function Patch({ text }: { text: string }) {
  const box = useRef<HTMLDivElement>(null);
  const top = useRef<HTMLDivElement>(null);
  const [near, setNear] = useState(!CAN_OBSERVE);
  const [height, setHeight] = useState<number>();
  // O9 V5: a card can hold 500 diffs, so only those near the view are drawn; the rest keep their height.
  useEffect(() => {
    const el = top.current;
    if (el === null || !CAN_OBSERVE) {
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        const entry = entries.at(-1);
        if (entry !== undefined) {
          setNear(entry.isIntersecting);
          setHeight(box.current?.getBoundingClientRect().height);
        }
      },
      { root: el.closest(".rows"), rootMargin: REACH },
    );
    observer.observe(el);
    return () => {
      observer.disconnect();
    };
  }, []);
  const lines = useMemo(() => {
    const start = text.split("\n", 2 * PLACEHOLDER_LINES).join("\n");
    return Math.min(diffLines(start).length, PLACEHOLDER_LINES);
  }, [text]);
  return (
    <div ref={box}>
      <div ref={top} />
      {near ? (
        <PatchLines text={text} />
      ) : (
        <pre className="ask-block" style={{ overflow: "clip", height }}>
          {"\n".repeat(lines)}
        </pre>
      )}
    </div>
  );
});

// A 256 KiB diff can hold 100,000 lines, so only those around the scroll position are drawn, in the space of all.
const PatchLines = memo(function PatchLines({ text }: { text: string }) {
  const lines = useMemo(() => diffLines(text), [text]);
  const [from, setFrom] = useState(0);
  const below = lines.length - from - LINES_DRAWN;
  return (
    <pre
      className="ask-block ask-diff review-patch"
      onScroll={(e) => {
        const el = e.currentTarget;
        const top = el.scrollTop / parseFloat(getComputedStyle(el).lineHeight);
        const step = Math.floor(top / LINE_STEP) - 1;
        setFrom(Math.max(0, step * LINE_STEP));
      }}
    >
      {from > 0 && <Gap lines={from} />}
      {lines.slice(from, from + LINES_DRAWN).map(({ text: line, op }, i) => (
        <span key={from + i} className={op ?? undefined}>
          <Escaped text={line} />
          {"\n"}
        </span>
      ))}
      {below > 0 && <Gap lines={below} />}
    </pre>
  );
});

function Gap({ lines }: { lines: number }) {
  return <span style={{ display: "block", height: `${String(lines)}lh` }} />;
}

function Diff({
  diff,
  connected,
  onShow,
}: {
  diff: DiffState;
  connected: boolean;
  onShow: () => void;
}) {
  switch (diff.state) {
    case "loading":
      return <div className="ask-count">{LIVE_COPY.loading}</div>;
    case "text":
      return (
        <>
          <Patch text={diff.text} />
          {diff.cut && <div className="ask-count">{REVIEW_COPY.cut}</div>}
        </>
      );
    case "binary":
      return <div className="ask-count">{REVIEW_COPY.binary}</div>;
    case "hidden":
      return (
        <>
          <div className="ask-count">
            {diff.why === "secretName"
              ? REVIEW_COPY.secret
              : hiddenLine(diff.why)}{" "}
            <Button kind="ghost" disabled={!connected} onClick={onShow}>
              {REVIEW_COPY.show}
            </Button>
          </div>
          {diff.error !== null && <div className="ask-error">{diff.error}</div>}
        </>
      );
    case "error":
      return <div className="ask-error">{diff.text}</div>;
  }
}

const File = memo(function File({
  store,
  chatId,
  cardId,
  rowId,
  sectionId,
  change,
}: {
  store: AppStore;
  chatId: string;
  cardId: string;
  rowId: string;
  sectionId: string;
  change: GateChange;
}) {
  const { path, status } = change;
  const from = `change:${cardId}:${sectionId}:${path}`;
  const connected = useAppState(store, (s) => s.connection === "connected");
  const open = useAppState(
    store,
    (s) =>
      s.reviewUnfolded[cardId]?.has(reviewFileKey(sectionId, path)) === true,
  );
  const diff = useAppState(store, (s) => s.reviewDiffs[cardId]?.get(path));
  return (
    <li>
      <Fold
        open={open}
        onToggle={() => {
          store.toggleReviewFile(chatId, cardId, sectionId, path);
        }}
        line={
          <>
            <code>
              <Escaped text={path} oneLine />
            </code>
            {" · "}
            {pathStatusCopy(status)}
          </>
        }
        between={
          <Button
            kind="ghost"
            className="file-link"
            aria-label={`${CHANGES_COPY.open}: ${escapedText(path)}`}
            data-from={from}
            onClick={() => {
              store.openChanges(chatId, { kind: "card", cardId }, path, {
                chatId,
                row: rowId,
                key: from,
              });
            }}
          >
            {CHANGES_COPY.open}
          </Button>
        }
      >
        <div className="review-diff">
          <Diff
            diff={diff ?? QUEUED}
            connected={connected}
            onShow={() => {
              void store.loadReviewDiff(chatId, cardId, path, true);
            }}
          />
        </div>
      </Fold>
    </li>
  );
});

const Section = memo(function Section({
  store,
  chatId,
  cardId,
  rowId,
  part,
  isOnly,
  toOpen,
}: {
  store: AppStore;
  chatId: string;
  cardId: string;
  rowId: string;
  part: ReviewPart;
  isOnly: boolean;
  toOpen: boolean;
}) {
  const open = useAppState(
    store,
    (s) => s.reviewUnfolded[cardId]?.has(part.id) === true,
  );
  const read = useAppState(store, (s) =>
    isRead(part, s.reviewOpened[cardId], s.reviewDiffs[cardId]),
  );
  const items = [
    reviewSectionCopy(part.kind, isOnly),
    REVIEW_COPY.files(part.paths.length),
  ];
  if (part.omitted > 0 && !toOpen) {
    items.push(REVIEW_COPY.atLeast(part.omitted));
  }
  return (
    <div className="review-section">
      <Fold
        open={open}
        onToggle={() => {
          store.toggleReviewSection(chatId, cardId, part.id);
        }}
        line={items.join(" · ")}
        between={
          <>
            {" "}
            {part.flagged && part.id !== WHOLE_CHANGE && !read && (
              <div className="review-flagged">{REVIEW_COPY.flagged}</div>
            )}
            {part.omitted > 0 && toOpen && (
              <div className="review-flagged">
                {REVIEW_COPY.notListed(part.omitted)}
              </div>
            )}
          </>
        }
      >
        <ul>
          {part.paths.map((change) => (
            <File
              key={change.path}
              store={store}
              chatId={chatId}
              cardId={cardId}
              rowId={rowId}
              sectionId={part.id}
              change={change}
            />
          ))}
        </ul>
      </Fold>
    </div>
  );
});

function Reason({
  reason,
  failedRuns,
}: {
  reason: ReviewReason;
  failedRuns: number;
}) {
  const paths = reason.paths ?? [];
  const omitted = reason.omitted ?? 0;
  return (
    <li>
      {reviewReasonCopy(reason, failedRuns)}
      {(paths.length > 0 || omitted > 0) && (
        <ul className="review-reason-paths">
          {paths.map((path) => (
            <li key={path}>
              <code>
                <Escaped text={path} oneLine />
              </code>
            </li>
          ))}
          {omitted > 0 && <li>{REVIEW_COPY.atLeast(omitted)}</li>}
        </ul>
      )}
    </li>
  );
}

// V3: svapna's strip, then the judge's reasons, then the agent's words.
function Task({
  task,
  end,
  title,
}: {
  task: ReviewCardTask;
  end: TaskEndRow | null;
  title: string | null;
}) {
  const [open, setOpen] = useDetail();
  const reasons =
    end?.gate?.layers.flatMap((layer) => layer.verdict?.reasons ?? []) ?? [];
  const says = [task.summary, task.agentReview?.reason].filter(
    (text): text is string => typeof text === "string" && text !== "",
  );
  return (
    <div className="review-task">
      {title !== null && <h3>{title}</h3>}
      {end !== null &&
        (end.checks === "ran" ? (
          <div>
            <GateStrip gate={end.gate} open={open} setOpen={setOpen} />
          </div>
        ) : (
          <div>{TASK_COPY.noChecks}</div>
        ))}
      {reasons.length > 0 && (
        <Says label={GATE_COPY.judgeSays} texts={reasons} />
      )}
      {says.length > 0 && <Says label={CARD_COPY.agentSays} texts={says} />}
    </div>
  );
}

function Says({ label, texts }: { label: string; texts: string[] }) {
  return (
    <div>
      <div className="says-label">{label}</div>
      {texts.map((text, i) => (
        <div key={i} className="gate-reasons">
          <Escaped text={text} />
        </div>
      ))}
    </div>
  );
}

export function ReviewCard({
  store,
  chatId,
  row,
}: {
  store: AppStore;
  chatId: string;
  row: ReviewCardRow;
}) {
  const replayed = useAppState(store, (s) => isReplayed(s.views[chatId]));
  const sent = useAppState(store, (s) => s.reviewAnswers[row.cardId]);
  if (row.status !== "waiting") {
    return (
      <div className="row quiet">
        {reviewFoldCopy(row.status)}
        {sent?.error != null && <div className="ask-error">{sent.error}</div>}
      </div>
    );
  }
  return replayed ? <Pending store={store} chatId={chatId} row={row} /> : null;
}

function Pending({
  store,
  chatId,
  row,
}: {
  store: AppStore;
  chatId: string;
  row: ReviewCardRow;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const working = useAppState(store, (s) => {
    const state = s.sidebar[chatId]?.info.state;
    return state === "running" || state === "interrupted";
  });
  const deleted = useAppState(store, (s) => s.views[chatId]?.deleted === true);
  const folder = useAppState(
    store,
    (s) => s.sidebar[chatId]?.info.folder ?? "",
  );
  const sent = useAppState(store, (s) => s.reviewAnswers[row.cardId]);
  const opened = useAppState(store, (s) => s.reviewOpened[row.cardId]);
  const diffs = useAppState(store, (s) => s.reviewDiffs[row.cardId]);
  const view = useAppState(store, (s) => s.views[chatId]);
  const endOf = (taskId: string): TaskEndRow | null => {
    const at = view && placeOf(view, `f:${taskId}`);
    const end = at === undefined ? undefined : view?.rows[at];
    return end?.kind === "taskEnd" ? end : null;
  };
  const failedRuns = row.taskIds.reduce(
    (n, taskId) => n + (endOf(taskId)?.gate?.failedRuns ?? 0),
    0,
  );
  const parts = useMemo(() => reviewParts(row), [row]);
  const whole = parts.some((p) => p.id === WHOLE_CHANGE);
  const isOnly = isOnlySection(parts);
  const left = leftToOpen(row, opened, diffs);
  const unlisted = notListed(row);
  const title = !inspects(row)
    ? REVIEW_COPY.approve(row.taskIds.length, folder)
    : whole
      ? REVIEW_COPY.inspectWhole
      : REVIEW_COPY.inspect;
  const choice = sent?.choice ?? null;
  const disabled = !connected || working || deleted || choice !== null;
  const answer = (value: ReviewAnswer) => {
    void store.answerReview(chatId, row.cardId, value).then((taken) => {
      if (taken && store.getSnapshot().openChatId === chatId) {
        fallbackFocus()?.focus();
      }
    });
  };
  return (
    <Panel
      kind="needs"
      className={
        choice === null ? "row review-card" : "row review-card pending"
      }
      role="group"
      aria-label={escapedText(title)}
      data-card={row.id}
      tabIndex={-1}
    >
      <h2 className="panel-title">
        <Escaped text={title} oneLine />
      </h2>
      {row.reasons.length > 0 && (
        <ul className="review-reasons">
          {row.reasons.map((reason, i) => (
            <Reason key={i} reason={reason} failedRuns={failedRuns} />
          ))}
        </ul>
      )}
      {parts.length > 0 && (
        <div>
          {parts.map((part) => (
            <Section
              key={part.id}
              store={store}
              chatId={chatId}
              cardId={row.cardId}
              rowId={row.id}
              part={part}
              isOnly={isOnly}
              toOpen={part.flagged && inspects(row)}
            />
          ))}
        </div>
      )}
      {row.tasks.map((task, i) => (
        <Task
          key={task.taskId}
          task={task}
          end={endOf(task.taskId)}
          title={
            row.tasks.length > 1
              ? REVIEW_COPY.task(i + 1, row.tasks.length)
              : null
          }
        />
      ))}
      {left.length > 0 && (
        <p>
          {whole
            ? REVIEW_COPY.leftWhole
            : REVIEW_COPY.left(
                left.map((p) => reviewSectionCopy(p.kind, isOnly)),
              )}
        </p>
      )}
      {unlisted > 0 && <p>{REVIEW_COPY.notListed(unlisted)}</p>}
      {working && <p>{REVIEW_COPY.running}</p>}
      <div className="actions">
        <Button
          kind="primary"
          disabled={disabled || left.length > 0}
          onClick={() => {
            answer("bringBack");
          }}
        >
          {REVIEW_COPY.bringBack}
        </Button>
        <Button
          kind="ghost"
          disabled={disabled}
          onClick={() => {
            answer("keep");
          }}
        >
          {REVIEW_COPY.keep}
        </Button>
      </div>
      <p className="ask-count">{REVIEW_COPY.changes}</p>
      {sent?.error != null && <div className="ask-error">{sent.error}</div>}
    </Panel>
  );
}

// V8: the pending card covers the task, so its divider points there.
export function useCovered(
  store: AppStore,
  chatId: string,
  taskId: string,
): boolean {
  return useAppState(
    store,
    (s) => pendingReview(s.views[chatId])?.taskIds.includes(taskId) === true,
  );
}
