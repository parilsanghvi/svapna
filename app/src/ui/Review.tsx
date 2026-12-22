// The review card: why svapna holds the tasks, what changed with each file's diff, whose words are whose, and the answer (O9 V).
import { memo, useState } from "react";
import type { GateChange } from "../generated/GateChange";
import type { ReviewAnswer } from "../generated/ReviewAnswer";
import type { ReviewCardTask } from "../generated/ReviewCardTask";
import type { ReviewReason } from "../generated/ReviewReason";
import {
  type ReviewCardRow,
  type Row,
  isReplayed,
  pendingReview,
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
import {
  type DiffState,
  type ReviewPart,
  WHOLE_CHANGE,
  diffLines,
  inspects,
  isRead,
  leftToOpen,
  reviewParts,
} from "../model/review";
import { type AppStore, reviewFileKey, useAppState } from "../model/store";
import { escapedText } from "../model/escape";
import { Escaped } from "./AskCard";
import { fallbackFocus } from "./Cards";
import { GateStrip } from "./Gate";

type TaskEndRow = Extract<Row, { kind: "taskEnd" }>;

const Patch = memo(function Patch({ text }: { text: string }) {
  return (
    <pre className="ask-block ask-diff review-patch">
      {diffLines(text).map(({ text: line, op }, i) => (
        <span key={i} className={op ?? undefined}>
          <Escaped text={line} />
          {"\n"}
        </span>
      ))}
    </pre>
  );
});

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
            {REVIEW_COPY.secret}{" "}
            <button
              type="button"
              className="ghost"
              disabled={!connected}
              onClick={onShow}
            >
              {REVIEW_COPY.show}
            </button>
          </div>
          {diff.error !== null && <div className="ask-error">{diff.error}</div>}
        </>
      );
    case "error":
      return <div className="ask-error">{diff.text}</div>;
  }
}

function File({
  store,
  chatId,
  cardId,
  sectionId,
  change,
}: {
  store: AppStore;
  chatId: string;
  cardId: string;
  sectionId: string;
  change: GateChange;
}) {
  const { path, status } = change;
  const connected = useAppState(store, (s) => s.connection === "connected");
  const open = useAppState(
    store,
    (s) =>
      s.reviewUnfolded[cardId]?.has(reviewFileKey(sectionId, path)) === true,
  );
  const diff = useAppState(store, (s) => s.reviewDiffs[cardId]?.get(path));
  return (
    <li>
      <button
        type="button"
        className="tool-line"
        aria-expanded={open}
        onClick={() => {
          store.toggleReviewFile(chatId, cardId, sectionId, path);
        }}
      >
        <span className="caret">{open ? "▾" : "▸"}</span>{" "}
        <code>
          <Escaped text={path} oneLine />
        </code>
        {" · "}
        {pathStatusCopy(status)}
      </button>
      {open && diff !== undefined && (
        <div className="review-diff">
          <Diff
            diff={diff}
            connected={connected}
            onShow={() => {
              void store.loadReviewDiff(chatId, cardId, path, true);
            }}
          />
        </div>
      )}
    </li>
  );
}

function Section({
  store,
  chatId,
  cardId,
  part,
}: {
  store: AppStore;
  chatId: string;
  cardId: string;
  part: ReviewPart;
}) {
  const open = useAppState(
    store,
    (s) => s.reviewUnfolded[cardId]?.has(part.id) === true,
  );
  const read = useAppState(store, (s) =>
    isRead(part, s.reviewOpened[cardId], s.reviewDiffs[cardId]),
  );
  const items = [
    reviewSectionCopy(part.kind),
    REVIEW_COPY.files(part.paths.length),
  ];
  if (part.omitted > 0) {
    items.push(REVIEW_COPY.atLeast(part.omitted));
  }
  return (
    <div className="review-section">
      <button
        type="button"
        className="tool-line"
        aria-expanded={open}
        onClick={() => {
          store.toggleReviewSection(cardId, part.id);
        }}
      >
        <span className="caret">{open ? "▾" : "▸"}</span> {items.join(" · ")}
      </button>
      {part.flagged && part.id !== WHOLE_CHANGE && !read && (
        <div className="review-flagged">{REVIEW_COPY.flagged}</div>
      )}
      {open && (
        <ul>
          {part.paths.map((change) => (
            <File
              key={change.path}
              store={store}
              chatId={chatId}
              cardId={cardId}
              sectionId={part.id}
              change={change}
            />
          ))}
        </ul>
      )}
    </div>
  );
}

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
function Task({ task, end }: { task: ReviewCardTask; end: TaskEndRow | null }) {
  const [open, setOpen] = useState(false);
  const reasons =
    end?.gate?.layers.flatMap((layer) => layer.verdict?.reasons ?? []) ?? [];
  const says = [task.summary, task.agentReview?.reason].filter(
    (text): text is string => typeof text === "string" && text !== "",
  );
  return (
    <div className="review-task">
      {end !== null &&
        (end.checks === "ran" ? (
          <GateStrip gate={end.gate} open={open} setOpen={setOpen} />
        ) : (
          TASK_COPY.noChecks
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
      <div>{label}</div>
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
    const at = view?.index[`f:${taskId}`];
    const end = at === undefined ? undefined : view?.rows[at];
    return end?.kind === "taskEnd" ? end : null;
  };
  const failedRuns = row.taskIds.reduce(
    (n, taskId) => n + (endOf(taskId)?.gate?.failedRuns ?? 0),
    0,
  );
  const parts = reviewParts(row);
  const whole = parts.some((p) => p.id === WHOLE_CHANGE);
  const left = leftToOpen(row, opened, diffs);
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
    <div
      className={
        choice === null
          ? "row gate-card review-card"
          : "row gate-card review-card pending"
      }
      role="group"
      aria-label={escapedText(title)}
    >
      <strong>
        <Escaped text={title} oneLine />
      </strong>
      {row.reasons.length > 0 && (
        <ul className="review-reasons">
          {row.reasons.map((reason, i) => (
            <Reason key={i} reason={reason} failedRuns={failedRuns} />
          ))}
        </ul>
      )}
      {parts.map((part) => (
        <Section
          key={part.id}
          store={store}
          chatId={chatId}
          cardId={row.cardId}
          part={part}
        />
      ))}
      {row.tasks.map((task) => (
        <Task key={task.taskId} task={task} end={endOf(task.taskId)} />
      ))}
      {left.length > 0 && (
        <p>
          {whole
            ? REVIEW_COPY.leftWhole
            : REVIEW_COPY.left(left.map((p) => reviewSectionCopy(p.kind)))}
        </p>
      )}
      {working && <p>{REVIEW_COPY.running}</p>}
      <div className="actions">
        <button
          type="button"
          className="primary"
          disabled={disabled || left.length > 0}
          onClick={() => {
            answer("bringBack");
          }}
        >
          {REVIEW_COPY.bringBack}
        </button>
        <button
          type="button"
          className="ghost"
          disabled={disabled}
          onClick={() => {
            answer("keep");
          }}
        >
          {REVIEW_COPY.keep}
        </button>
      </div>
      <p className="ask-count">{REVIEW_COPY.changes}</p>
      {sent?.error != null && <div className="ask-error">{sent.error}</div>}
    </div>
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
