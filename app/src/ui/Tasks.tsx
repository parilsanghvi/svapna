// Task dividers and the open task's Mark done, Close task and Discard, with Discard's confirmation (P2.6 T1 to T5).
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { TaskUsage } from "../generated/TaskUsage";
import type { BringBackLine, Row } from "../model/chat";
import {
  BRING_BACK_COPY,
  TASK_COPY,
  USAGE_COPY,
  filesCopy,
  flagsCopy,
  heldReasonCopy,
  manualHidden,
  refusedCopy,
  taskTitle,
} from "../model/copy";
import { Escaped } from "./AskCard";
import { type AppStore, useAppState } from "../model/store";

// A4 U1, Q20: a collapsed Usage toggle; the judge line only when the task made judge calls.
function Usage({ usage }: { usage: TaskUsage | null }) {
  const [open, setOpen] = useState(false);
  if (usage === null) {
    return null;
  }
  return (
    <div className="task-usage">
      <button
        type="button"
        className="ghost"
        aria-expanded={open}
        onClick={() => {
          setOpen(!open);
        }}
      >
        {USAGE_COPY.toggle}
      </button>
      {open && (
        <>
          <div>{USAGE_COPY.agent(usage.agent)}</div>
          {usage.judge.calls > 0 && <div>{USAGE_COPY.judge(usage.judge)}</div>}
        </>
      )}
    </div>
  );
}

export function TaskEnd({
  row,
  store,
  chatId,
}: {
  row: Extract<Row, { kind: "taskEnd" }>;
  store: AppStore;
  chatId: string;
}) {
  return (
    <div className="row task-divider">
      <div className="task-title">
        <span className="task-check" aria-hidden="true">
          ✓{" "}
        </span>
        {taskTitle(row.by, row.closedAs)}
      </div>
      <div className="task-meta">
        {filesCopy(row.filesChanged)}
        {row.commit !== null && (
          <>
            {" · "}
            <code>{row.commit.slice(0, 7)}</code>
          </>
        )}
        {" · "}
        {TASK_COPY.noChecks}
      </div>
      {row.flags.length > 0 && (
        <div className="task-flags">{flagsCopy(row.flags)}</div>
      )}
      {row.bringBack !== null && (
        <BringBack
          line={row.bringBack}
          store={store}
          chatId={chatId}
          taskId={row.taskId}
        />
      )}
      <Usage usage={row.usage} />
    </div>
  );
}

// P2.8 A1, H2: where the task's changes are, and "Bring back now" while they wait in the private copy.
function BringBack({
  line,
  store,
  chatId,
  taskId,
}: {
  line: BringBackLine;
  store: AppStore;
  chatId: string;
  taskId: string;
}) {
  const folder = useAppState(
    store,
    (s) => s.sidebar[chatId]?.info.folder ?? "",
  );
  const connected = useAppState(store, (s) => s.connection === "connected");
  const busy = useAppState(store, (s) => s.bringBackBusy[chatId] === true);
  const error = useAppState(store, (s) => s.bringBackErrors[chatId]);
  const refused = useAppState(store, (s) => s.bringBackRefused[chatId]);
  if (line.state === "brought") {
    return (
      <div className="task-bring-back">
        {BRING_BACK_COPY.brought(folder, line.branch)}
      </div>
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
          : BRING_BACK_COPY.notBrought}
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
      {line.state === "held" && line.savedTo !== null && (
        <p>{BRING_BACK_COPY.savedTo(line.savedTo)}</p>
      )}
      <div className="actions">
        <button
          type="button"
          className="primary"
          disabled={!connected || busy}
          onClick={() => {
            void store.bringBack(chatId);
          }}
        >
          {BRING_BACK_COPY.bringBackNow}
        </button>
      </div>
      {refusal !== null && <p role="status">{refusal}</p>}
      {line.state === "held" &&
        !(refusal !== null && manualHidden(line.reason)) && (
          <p>{BRING_BACK_COPY.manual}</p>
        )}
      {error !== undefined && <div className="task-error">{error}</div>}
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
      <div className="task-title">{TASK_COPY.discarded(row.files)}</div>
      {row.flags.length > 0 && (
        <div className="task-flags">{flagsCopy(row.flags)}</div>
      )}
      <Usage usage={row.usage} />
    </div>
  );
}

function DiscardConfirm({ store }: { store: AppStore }) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const cancel = useRef<HTMLButtonElement>(null);
  // U3: focus moves into the confirmation and back to where it was once the opener is enabled again.
  useLayoutEffect(() => {
    const opener =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    cancel.current?.focus();
    return () => {
      queueMicrotask(() => {
        if (opener?.isConnected === true) {
          opener.focus();
        }
      });
    };
  }, []);
  // T4: Esc closes the confirmation before anything else, so it never stops the answer.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.isComposing) {
        return;
      }
      e.stopImmediatePropagation();
      store.closeDiscard();
    };
    window.addEventListener("keydown", onKey, { capture: true });
    return () => {
      window.removeEventListener("keydown", onKey, { capture: true });
    };
  }, [store]);
  return (
    <div className="task-confirm" role="alertdialog" aria-label="Discard">
      <p>{TASK_COPY.confirmDiscard}</p>
      <div className="actions">
        <button
          type="button"
          className="danger"
          disabled={!connected}
          onClick={() => {
            void store.confirmDiscard();
          }}
        >
          {TASK_COPY.discard}
        </button>
        <button
          ref={cancel}
          type="button"
          className="ghost"
          onClick={() => {
            store.closeDiscard();
          }}
        >
          {TASK_COPY.cancel}
        </button>
      </div>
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
  const fromEvents = useAppState(
    store,
    (s) => s.views[chatId]?.taskOpen ?? null,
  );
  const deleted = useAppState(store, (s) => s.views[chatId]?.deleted ?? false);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const busy = useAppState(store, (s) => s.taskBusy[chatId]);
  const error = useAppState(store, (s) => s.taskErrors[chatId]);
  const confirming = useAppState(store, (s) => s.discardConfirm === chatId);
  const readOnly = useAppState(store, () => store.isReadOnly(chatId));
  if (info === undefined || deleted) {
    return null;
  }
  const open = fromEvents ?? info.openTask;
  if (!open || info.state === "running" || info.state === "interrupted") {
    return null;
  }
  const disabled = !connected || busy !== undefined;
  return (
    <div className="task-actions">
      <div className="actions">
        <button
          type="button"
          disabled={disabled}
          onClick={() => {
            void store.taskAction(chatId, "markDone");
          }}
        >
          {TASK_COPY.markDone}
        </button>
        <button
          type="button"
          disabled={disabled}
          onClick={() => {
            void store.taskAction(chatId, "close");
          }}
        >
          {TASK_COPY.close}
        </button>
        {!readOnly && (
          <button
            type="button"
            disabled={disabled || confirming}
            onClick={() => {
              store.openDiscard(chatId);
            }}
          >
            {TASK_COPY.discard}
          </button>
        )}
      </div>
      {confirming && !readOnly && <DiscardConfirm store={store} />}
      {error !== undefined && <div className="task-error">{error}</div>}
    </div>
  );
}
