// Task dividers and the open task's Mark done, Close task and Discard, with Discard's confirmation (P2.6 T1 to T5).
import {
  Fragment,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useRef,
} from "react";
import type { TaskUsage } from "../generated/TaskUsage";
import { type BringBackLine, type Row, hasEdits } from "../model/chat";
import {
  BRING_BACK_COPY,
  GATE_COPY,
  REVIEW_COPY,
  TASK_COPY,
  USAGE_COPY,
  filesCopy,
  finishedLine,
  flagsCopy,
  gateLayerTone,
  heldReasonCopy,
  manualHidden,
  moreFilesCopy,
  nestedCopy,
  pathConflictCopy,
  pathStatusCopy,
  refusedCopy,
  taskTitle,
} from "../model/copy";
import { heldAwayParts, plainText } from "../model/catchUpCopy";
import { Escaped } from "./AskCard";
import { MoveChat, MoveSaid, Words, useAwaySpot } from "./CatchUp";
import { folderName } from "./Chrome";
import { Clash } from "./Clash";
import { Confirm } from "./Confirm";
import { GateReasons, GateStrip } from "./Gate";
import { Helped } from "./memory/Helped";
import { Button } from "./parts/Button";
import { Fold, useDetail } from "./parts/Fold";
import { Icon } from "./parts/Icon";
import { StopList } from "./parts/StopList";
import { fadeIn } from "./parts/motion";
import { announce } from "./Live";
import { useCovered } from "./Review";
import { RowTime } from "./RowTime";
import { sentCalls } from "../model/fold";
import { sentCallsText } from "../model/serverCopy";
import { type AppStore, useAppState } from "../model/store";
import { dateOf, dayCopy } from "../model/times";

// Each judge's line only when it was called (O9 G13).
function UsageLines({ usage }: { usage: TaskUsage }) {
  return (
    <>
      <div>{USAGE_COPY.agent(usage.agent)}</div>
      {usage.judge.calls > 0 && <div>{USAGE_COPY.judge(usage.judge)}</div>}
      {usage.completionJudge.calls > 0 && (
        <div>{USAGE_COPY.completionJudge(usage.completionJudge)}</div>
      )}
    </>
  );
}

// A4 U1, Q20: a collapsed Usage toggle.
function Usage({ usage }: { usage: TaskUsage | null }) {
  const [open, setOpen] = useDetail();
  if (usage === null) {
    return null;
  }
  return (
    <div className="task-usage">
      <Button
        kind="ghost"
        className="flush"
        aria-expanded={open}
        onClick={() => {
          setOpen(!open);
        }}
      >
        {USAGE_COPY.toggle}
      </Button>
      {open && <UsageLines usage={usage} />}
    </div>
  );
}

type TaskEndRow = Extract<Row, { kind: "taskEnd" }>;

// UI-1 RV3: closed as done, no result left open or failed, and its changes where they belong.
function isSettled(row: TaskEndRow, covered: boolean): boolean {
  const checked =
    row.checks !== "ran" ||
    (row.gate?.layers.every((l) => gateLayerTone(l) === "passed") ?? false);
  const placed =
    row.kept ||
    row.bringBack?.state === "brought" ||
    (row.bringBack === null && row.filesChanged === 0);
  return row.closedAs !== "abandoned" && checked && placed && !covered;
}

function editedInApp(row: TaskEndRow): boolean {
  return (
    row.gate?.surface?.causes.some(
      (cause) => "edit" in cause && cause.edit === "inApp",
    ) === true
  );
}

const changeKey = (taskId: string) => `change:${taskId}:`;

// b4 CV7: the list whose link opened the changes page is open again on the way back.
function isBackAt(store: AppStore, taskId: string): boolean {
  const key = store.getSnapshot().chatPlace?.key;
  return key?.startsWith(changeKey(taskId)) === true;
}

// UI-2 FL2: the commit's files, each with what happened to it.
function TaskFiles({ row, store, chatId }: TaskEndProps) {
  const { files, filesMore: more, taskId, commit } = row;
  const list = useRef<HTMLUListElement>(null);
  useLayoutEffect(() => {
    fadeIn(list.current);
  }, []);
  return (
    <StopList list={list} className="task-files">
      {files.map(({ path, status }) => {
        const name = (
          <code>
            <Escaped text={path} oneLine />
          </code>
        );
        const key = `${changeKey(taskId)}${path}`;
        return (
          <li key={path}>
            {commit === null ? (
              name
            ) : (
              <Button
                kind="ghost"
                className="file-link"
                data-from={key}
                onClick={() => {
                  store.openChanges(
                    chatId,
                    { kind: "finished", taskId },
                    path,
                    { chatId, row: row.id, key },
                  );
                }}
              >
                {name}
              </Button>
            )}
            {" · "}
            {pathStatusCopy(status)}
          </li>
        );
      })}
      {more > 0 && <li>{moreFilesCopy(more)}</li>}
    </StopList>
  );
}

interface TaskEndProps {
  row: TaskEndRow;
  store: AppStore;
  chatId: string;
}

// P2.6 T1: a task with nothing left to look at is one folded line; one that waited on screen opens in place when it settles.
export function TaskEnd(props: TaskEndProps) {
  const { row, store, chatId } = props;
  const covered = useCovered(store, chatId, row.taskId);
  const waits =
    row.kept ||
    covered ||
    row.bringBack?.state === "held" ||
    row.bringBack?.state === "clash" ||
    row.bringBack?.state === "clashBelow" ||
    row.bringBack?.state === "otherBranch";
  const quiet =
    isSettled(row, covered) &&
    !waits &&
    row.flags.length === 0 &&
    !editedInApp(row);
  const waited = useRef(false);
  const pressed = useRef(false);
  useLayoutEffect(() => {
    waited.current ||= waits;
  }, [waits]);
  return quiet ? (
    <QuietEnd {...props} waited={waited} pressed={pressed} />
  ) : (
    <FullEnd {...props} covered={covered} pressed={pressed} />
  );
}

function QuietEnd({
  row,
  store,
  chatId,
  waited,
  pressed,
}: TaskEndProps & {
  waited: RefObject<boolean>;
  pressed: RefObject<boolean>;
}) {
  const [open, setOpen] = useDetail(() => isBackAt(store, row.taskId));
  const [strip, setStrip] = useDetail();
  const head = useRef<HTMLHeadingElement>(null);
  const more = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (waited.current) {
      setOpen(true);
    }
    if (pressed.current && document.activeElement === document.body) {
      head.current?.querySelector("button")?.focus();
    }
  }, [waited, pressed, setOpen]);
  useLayoutEffect(() => {
    if (open) {
      fadeIn(more.current);
    }
  }, [open]);
  const ran = row.checks === "ran";
  const folder = useAppState(
    store,
    (s) => s.sidebar[chatId]?.info.folder ?? "",
  );
  return (
    <div className="row task-divider quiet-end" data-row={row.id} tabIndex={-1}>
      <div className="quiet-line">
        <h2 ref={head} className="task-title">
          <Fold
            open={open}
            onToggle={() => {
              setOpen(!open);
            }}
            line={
              <Escaped
                text={finishedLine(
                  row.by,
                  row.filesChanged,
                  ran,
                  row.bringBack?.state === "brought" && row.bringBack.allWritten
                    ? folderName(folder)
                    : null,
                )}
                oneLine
              />
            }
          />
        </h2>
        <RowTime at={row.at} />
      </div>
      {open && (
        <div ref={more} className="quiet-more">
          {row.files.length > 0 ? (
            <TaskFiles row={row} store={store} chatId={chatId} />
          ) : (
            <div>{filesCopy(row.filesChanged)}</div>
          )}
          {row.commit !== null && (
            <div>
              {TASK_COPY.commit} <code>{row.commit.slice(0, 7)}</code>
            </div>
          )}
          <div>
            {ran ? (
              <GateStrip gate={row.gate} open={strip} setOpen={setStrip} />
            ) : (
              TASK_COPY.noChecks
            )}
          </div>
          {row.bringBack !== null && (
            <BringBack
              line={row.bringBack}
              kept={false}
              store={store}
              chatId={chatId}
              row={row}
              pressed={pressed}
            />
          )}
          {row.usage !== null && (
            <div className="task-usage">
              <UsageLines usage={row.usage} />
            </div>
          )}
        </div>
      )}
      <Helped
        store={store}
        chatId={chatId}
        row={row.id}
        memories={row.memories}
        more={row.memoriesMore}
      />
      <MoveSaid row={row.id} store={store} chatId={chatId} />
      {open && strip && row.gate !== null && (
        <div className="quiet-more">
          <GateReasons gate={row.gate} />
        </div>
      )}
    </div>
  );
}

function FullEnd({
  row,
  store,
  chatId,
  covered,
  pressed,
}: TaskEndProps & { covered: boolean; pressed: RefObject<boolean> }) {
  const [open, setOpen] = useDetail();
  const [filesOpen, setFilesOpen] = useDetail(() =>
    isBackAt(store, row.taskId),
  );
  const listed = row.files.length > 0;
  const apart = listed && row.checks === "ran";
  // pol3 CE3: said with their names instead.
  const flags = row.flags.filter(
    (f) => f !== "nestedRepoSkipped" || row.nestedLeftOut.length === 0,
  );
  const checks =
    row.checks === "ran" ? (
      <GateStrip gate={row.gate} open={open} setOpen={setOpen} />
    ) : (
      TASK_COPY.noChecks
    );
  return (
    <div className="row task-divider" data-row={row.id} tabIndex={-1}>
      <RowTime at={row.at} />
      <h2 className="task-title">
        {isSettled(row, covered) && (
          <>
            <Icon name="check" />{" "}
          </>
        )}
        {taskTitle(
          row.by,
          row.closedAs,
          row.bringBack !== null && row.bringBack.state !== "brought",
        )}
      </h2>
      <div className="task-meta">
        {listed ? (
          <Fold
            inline
            open={filesOpen}
            onToggle={() => {
              setFilesOpen(!filesOpen);
            }}
            line={filesCopy(row.filesChanged)}
          />
        ) : (
          filesCopy(row.filesChanged)
        )}
        {row.commit !== null && (
          <>
            {" · "}
            <code>{row.commit.slice(0, 7)}</code>
          </>
        )}
        {!apart && (
          <>
            {" · "}
            {checks}
          </>
        )}
      </div>
      {filesOpen && <TaskFiles row={row} store={store} chatId={chatId} />}
      {apart && <div className="task-meta">{checks}</div>}
      {editedInApp(row) && (
        <div className="task-flags">{GATE_COPY.userEdit}</div>
      )}
      {flags.length > 0 && <div className="task-flags">{flagsCopy(flags)}</div>}
      {row.nestedLeftOut.length > 0 && (
        <NestedLeftOut paths={row.nestedLeftOut} more={row.nestedLeftOutMore} />
      )}
      {covered && (
        <div className="task-bring-back held">{REVIEW_COPY.covered}</div>
      )}
      {!covered && row.bringBack !== null && (
        <BringBack
          line={row.bringBack}
          kept={row.kept}
          store={store}
          chatId={chatId}
          row={row}
          pressed={pressed}
        />
      )}
      <Usage usage={row.usage} />
      <Helped
        store={store}
        chatId={chatId}
        row={row.id}
        memories={row.memories}
        more={row.memoriesMore}
      />
      <MoveSaid row={row.id} store={store} chatId={chatId} />
      {open && row.gate !== null && <GateReasons gate={row.gate} />}
    </div>
  );
}

// Issue 304 V5, K8, K9: what became of the user's own versions.
function Brought({
  line,
  folder,
}: {
  line: Extract<BringBackLine, { state: "brought" }>;
  folder: string;
}) {
  const { kept, replaced, backup } = line;
  const until = dateOf(backup?.until);
  return (
    <div className="task-bring-back">
      <p>
        {line.nothingWritten
          ? BRING_BACK_COPY.nothingWritten(folder, kept.length)
          : BRING_BACK_COPY.brought(folder, line.branch)}
      </p>
      {kept.length > 0 && !line.nothingWritten && (
        <p>{BRING_BACK_COPY.kept(kept.length)}</p>
      )}
      {replaced.length > 0 && backup !== null && (
        <p>
          {BRING_BACK_COPY.replaced(
            replaced.length,
            until === null ? null : dayCopy(until),
            backup.dir,
          )}
        </p>
      )}
    </div>
  );
}

// P2.8 A1, H2, O9 V8: where the task's changes are, and "Bring back now" while they wait in the private copy.
function BringBack({
  line: shown,
  kept,
  store,
  chatId,
  row,
  pressed,
}: {
  line: BringBackLine;
  kept: boolean;
  store: AppStore;
  chatId: string;
  row: TaskEndRow;
  pressed: RefObject<boolean>;
}) {
  const folder = useAppState(
    store,
    (s) => s.sidebar[chatId]?.info.folder ?? "",
  );
  const connected = useAppState(store, (s) => s.connection === "connected");
  const busy = useAppState(store, (s) => s.bringBackBusy[chatId] === true);
  const error = useAppState(store, (s) => s.bringBackErrors[chatId]);
  const refused = useAppState(store, (s) => s.bringBackRefused[chatId]);
  useEffect(() => {
    if (refused !== undefined || error !== undefined) {
      pressed.current = false;
    }
  }, [refused, error, pressed]);
  const away = useAwaySpot(store, chatId) !== null;
  const { taskId } = row;
  const heldAway =
    !kept && shown.state === "otherBranch" && away
      ? heldAwayParts(shown, folder, row.closedAs === "abandoned")
      : null;
  const refusedHere =
    refused?.reason === "otherBranch" && refused.taskIds.at(-1) === taskId;
  const heldText = heldAway === null ? null : plainText(heldAway);
  useEffect(() => {
    if (refusedHere && heldText !== null) {
      announce(heldText);
    }
  }, [refusedHere, heldText]);
  if (heldAway !== null) {
    return (
      <div className="task-bring-back held">
        <p>
          <Words parts={heldAway} />
        </p>
        <MoveChat row={row.id} store={store} chatId={chatId} />
      </div>
    );
  }
  const line: Exclude<BringBackLine, { state: "otherBranch" }> = kept
    ? { state: "notBrought" }
    : shown.state === "otherBranch"
      ? { state: "notBroughtYet" }
      : shown;
  if (line.state === "brought") {
    return <Brought line={line} folder={folder} />;
  }
  if (line.state === "clashBelow") {
    return (
      <div className="task-bring-back held">{BRING_BACK_COPY.clashBelow}</div>
    );
  }
  if (line.state === "clash") {
    return (
      <>
        <Clash
          line={line}
          folder={folder}
          store={store}
          chatId={chatId}
          disabled={!connected || busy}
          onPress={() => {
            pressed.current = true;
            void store.bringBack(chatId, line.clashes);
          }}
        />
        {error !== undefined && <div className="task-error">{error}</div>}
      </>
    );
  }
  const refusal =
    line.state === "held" &&
    refused !== undefined &&
    refused.taskIds.includes(taskId) &&
    refused.reason === line.reason
      ? refusedCopy(refused.reason, folder, refused.heldBefore.has(taskId))
      : null;
  return (
    <div className="task-bring-back held">
      <p>
        {line.state === "held"
          ? BRING_BACK_COPY.held(
              folder,
              heldReasonCopy(line.reason, line.detail),
            )
          : kept
            ? REVIEW_COPY.kept
            : BRING_BACK_COPY[line.state]}
      </p>
      {line.state === "held" && line.paths.length > 0 && (
        <ul>
          {line.paths.map((p) => (
            <li key={p}>
              <code>
                <Escaped text={p} />
              </code>
            </li>
          ))}
        </ul>
      )}
      {line.state === "held" && line.reason === "pathConflict" && (
        <p>
          <Escaped text={pathConflictCopy(line.paths, line.detail)} />
        </p>
      )}
      {line.state === "held" && line.savedTo !== null && (
        <p>{BRING_BACK_COPY.savedTo(line.savedTo)}</p>
      )}
      <div className="actions">
        <Button
          kind="primary"
          disabled={!connected || busy}
          onClick={() => {
            pressed.current = true;
            void store.bringBack(chatId);
          }}
        >
          {BRING_BACK_COPY.bringBackNow}
        </Button>
      </div>
      {!kept && shown.state === "otherBranch" && (
        <MoveChat row={row.id} store={store} chatId={chatId} />
      )}
      {refusal !== null && <p role="status">{refusal}</p>}
      {line.state === "held" &&
        !(refusal !== null && manualHidden(line.reason)) && (
          <p>{BRING_BACK_COPY.manual}</p>
        )}
      {error !== undefined && <div className="task-error">{error}</div>}
    </div>
  );
}

function NestedLeftOut({ paths, more }: { paths: string[]; more: number }) {
  const [before, after] = nestedCopy(paths.length + more);
  const last = more === 0 ? paths.length - 1 : -1;
  return (
    <div className="task-flags">
      {before}
      {paths.map((path, i) => (
        <Fragment key={path}>
          {i > 0 && (i === last ? " and " : ", ")}
          <code>
            <Escaped text={path} oneLine />
          </code>
        </Fragment>
      ))}
      {more > 0 && ` ${moreFilesCopy(more)}`}
      {after}
    </div>
  );
}

export function TaskDiscarded({
  row,
}: {
  row: Extract<Row, { kind: "taskDiscarded" }>;
}) {
  return (
    <div className="row task-divider">
      <RowTime at={row.at} />
      <h2 className="task-title">{TASK_COPY.discarded(row.files)}</h2>
      {row.flags.length > 0 && (
        <div className="task-flags">{flagsCopy(row.flags)}</div>
      )}
      <Usage usage={row.usage} />
    </div>
  );
}

// T3, U7: a footer at the end of the chat, under the latest open task when no answer runs and the chat isn't resuming; Discard hidden in read-only chats (Q9).
export function TaskActions({
  store,
  chatId,
}: {
  store: AppStore;
  chatId: string;
}) {
  const info = useAppState(store, (s) => s.sidebar[chatId]?.info);
  const offered = useAppState(store, () =>
    store.offeredTaskActions(chatId).join(" "),
  ).split(" ");
  const connected = useAppState(store, (s) => s.connection === "connected");
  const busy = useAppState(store, (s) => s.taskBusy[chatId]);
  const error = useAppState(store, (s) => s.taskErrors[chatId]);
  const confirming = useAppState(store, (s) => s.discardConfirm === chatId);
  const sent = useAppState(store, (s) =>
    confirming ? sentCalls(s.views[chatId]?.rows ?? []) : 0,
  );
  // pol3 CE1.
  const edited = useAppState(store, (s) => {
    const view = s.views[chatId];
    return (
      view !== undefined &&
      s.sidebar[chatId]?.info.state !== "running" &&
      store.hasCopy(chatId) &&
      hasEdits(view)
    );
  });
  if (info === undefined || offered[0] === "") {
    return null;
  }
  const running = info.state === "running";
  const canDiscard = offered.includes("discard");
  const disabled = !connected || busy !== undefined;
  return (
    <div className="task-actions">
      {edited && !running && (
        <p>
          {offered.includes("markDone") ? TASK_COPY.bringsIn : TASK_COPY.inCopy}
        </p>
      )}
      <div className="actions">
        {offered.includes("markDone") && (
          <Button
            title={TASK_COPY.markDoneTip}
            disabled={disabled}
            onClick={() => {
              void store.taskAction(chatId, "markDone");
            }}
          >
            {TASK_COPY.markDone}
          </Button>
        )}
        {offered.includes("close") && (
          <Button
            title={TASK_COPY.closeTip}
            disabled={disabled}
            onClick={() => {
              void store.taskAction(chatId, "close");
            }}
          >
            {TASK_COPY.close}
          </Button>
        )}
        {canDiscard && (
          <Button
            title={TASK_COPY.discardTip}
            disabled={disabled || confirming}
            onClick={() => {
              store.openDiscard(chatId);
            }}
          >
            {TASK_COPY.discard}
          </Button>
        )}
      </div>
      {confirming && canDiscard && (
        <Confirm
          label={TASK_COPY.discard}
          text={
            sent === 0
              ? TASK_COPY.confirmDiscard
              : `${TASK_COPY.confirmDiscard} ${sentCallsText(sent)}`
          }
          confirm={TASK_COPY.discard}
          cancel={TASK_COPY.cancel}
          disabled={!connected}
          onConfirm={() => {
            void store.confirmDiscard();
          }}
          onClose={() => {
            store.closeDiscard();
          }}
        />
      )}
      {error !== undefined && <div className="task-error">{error}</div>}
    </div>
  );
}
