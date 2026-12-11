// The composer: typed and pasted text tracked apart (fail closed), long pastes as chips, Enter to send or queue, Send turning into Stop (P1.6 S6, S7, Q9).
import { useEffect, useReducer, useRef } from "react";
import { liveAsk } from "../model/chat";
import { MODE_LABEL, degradedCopy } from "../model/copy";
import { type Draft, isLongPaste, originOf } from "../model/draft";
import { type AppStore, useAppState } from "../model/store";

interface Before {
  inputType: string;
  start: number;
  end: number;
  value: string;
}

// The edit that turned `old` into `next`: the pre-edit selection when it explains the change, else a plain diff.
function editOf(
  old: string,
  next: string,
  before: Before | null,
): [number, number, string] {
  if (before !== null) {
    const { start, end } = before;
    const tail = old.length - end;
    if (
      next.length >= start + tail &&
      next.slice(0, start) === old.slice(0, start) &&
      next.slice(next.length - tail) === old.slice(end)
    ) {
      return [start, end, next.slice(start, next.length - tail)];
    }
  }
  let p = 0;
  while (p < old.length && p < next.length && old[p] === next[p]) {
    p += 1;
  }
  let s = 0;
  while (
    s < old.length - p &&
    s < next.length - p &&
    old[old.length - 1 - s] === next[next.length - 1 - s]
  ) {
    s += 1;
  }
  return [p, old.length - s, next.slice(p, next.length - s)];
}

function QueuedList({ store, chatId }: { store: AppStore; chatId: string }) {
  const pending = useAppState(store, (s) => s.views[chatId]?.pending);
  if (pending === undefined || pending.length === 0) {
    return null;
  }
  return (
    <ul className="queued">
      {pending.map((entry) => (
        <li key={entry.queueId}>
          <span className="queued-text">
            {entry.spans.map((s) => s.text).join("")}
          </span>
          <button
            type="button"
            className="ghost"
            onClick={() => {
              void store.unqueue(chatId, entry.queueId, true);
            }}
          >
            Edit
          </button>
          <button
            type="button"
            className="ghost"
            onClick={() => {
              void store.unqueue(chatId, entry.queueId, false);
            }}
          >
            Remove
          </button>
        </li>
      ))}
    </ul>
  );
}

// M1, A4 I1 to I3: the chat's mode, always visible; a click moves it on, and it changes only when modeChanged arrives (Q1); degraded Auto names its cause.
function ModeIndicator({ store, chatId }: { store: AppStore; chatId: string }) {
  const mode = useAppState(store, () => store.modeOf(chatId));
  const pending = useAppState(store, (s) => s.modePending[chatId] === true);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const causes = useAppState(store, () => store.degradedOf(chatId));
  if (mode === null) {
    return null;
  }
  const degraded = causes.length > 0 ? degradedCopy(causes) : null;
  return (
    <button
      type="button"
      className={pending ? "mode pending" : "mode"}
      title={degraded?.title ?? "Shift+Tab"}
      aria-busy={pending}
      disabled={!connected || pending}
      onClick={() => {
        void store.indicatorClick(chatId);
      }}
    >
      {degraded?.label ?? MODE_LABEL[mode]}
      {pending && "…"}
    </button>
  );
}

function setCaret(el: HTMLTextAreaElement, draft: Draft, caret: number): void {
  el.value = draft.display();
  el.setSelectionRange(caret, caret);
}

export function Composer({
  store,
  chatId,
}: {
  store: AppStore;
  chatId: string;
}) {
  const draft = store.draft(chatId);
  const ref = useRef<HTMLTextAreaElement>(null);
  const before = useRef<Before | null>(null);
  const applying = useRef(false);
  const [, rerender] = useReducer((n: number) => n + 1, 0);
  const state = useAppState(
    store,
    (s) => s.sidebar[chatId]?.info.state ?? null,
  );
  const lastStop = useAppState(store, (s) => s.views[chatId]?.lastStop ?? null);
  const error = useAppState(store, (s) => s.composerError);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const running = state === "running" || state === "interrupted";

  useEffect(() => {
    const el = ref.current;
    if (el !== null) {
      el.value = draft.display();
    }
    return draft.subscribe(() => {
      const area = ref.current;
      if (
        !applying.current &&
        area !== null &&
        area.value !== draft.display()
      ) {
        const caret =
          area.value.length === area.selectionEnd
            ? draft.display().length
            : area.selectionEnd;
        setCaret(area, draft, Math.min(caret, draft.display().length));
      }
      rerender();
    });
  }, [draft]);

  // U3, N4: the composer takes focus when its chat opens, unless a card waits there or a modal is open, since Y, A and N ignore text fields.
  useEffect(() => {
    const s = store.getSnapshot();
    const waiting =
      liveAsk(s.views[chatId]) !== null ||
      s.sidebar[chatId]?.info.pendingAsk === true;
    if (!waiting && document.querySelector("dialog[open]") === null) {
      ref.current?.focus();
    }
  }, [store, chatId]);

  useEffect(() => {
    const el = ref.current;
    if (el === null) {
      return undefined;
    }
    const onBeforeInput = (e: InputEvent) => {
      before.current = {
        inputType: e.inputType,
        start: el.selectionStart,
        end: el.selectionEnd,
        value: el.value,
      };
    };
    const onInput = (e: Event) => {
      const b = before.current;
      before.current = null;
      const old = b?.value ?? draft.display();
      const next = el.value;
      const [start, end, inserted] = editOf(old, next, b);
      const inputType =
        b?.inputType ?? (e instanceof InputEvent ? e.inputType : "");
      applying.current = true;
      const result = draft.applyEdit(start, end, inserted, originOf(inputType));
      applying.current = false;
      if (result.rewritten || el.value !== draft.display()) {
        setCaret(el, draft, result.caret);
      }
    };
    el.addEventListener("beforeinput", onBeforeInput);
    el.addEventListener("input", onInput);
    return () => {
      el.removeEventListener("beforeinput", onBeforeInput);
      el.removeEventListener("input", onInput);
    };
  }, [draft]);

  const placeholder =
    state === "stopped" && lastStop === "interruptedByRestart"
      ? "Press Enter to resume"
      : running
        ? "Queue a message for the next step"
        : "Message svapna";

  const clipboard = (
    e: React.ClipboardEvent<HTMLTextAreaElement>,
    cut: boolean,
  ) => {
    const el = e.currentTarget;
    const { selectionStart: s, selectionEnd: end } = el;
    if (s === end || !draft.touchesChip(s, end)) {
      return;
    }
    e.preventDefault();
    const range = draft.textOf(s, end);
    e.clipboardData.setData("text/plain", range.text);
    if (cut) {
      applying.current = true;
      const result = draft.applyEdit(range.start, range.end, "", "pasted");
      applying.current = false;
      setCaret(el, draft, result.caret);
    }
  };

  return (
    <div className="composer">
      <QueuedList store={store} chatId={chatId} />
      {error !== null && <div className="composer-error">{error}</div>}
      <ModeIndicator store={store} chatId={chatId} />
      <div className="composer-box">
        <textarea
          ref={ref}
          rows={3}
          placeholder={placeholder}
          aria-label="Message"
          spellCheck
          onPaste={(e) => {
            const text = e.clipboardData.getData("text/plain");
            if (!isLongPaste(text)) {
              return;
            }
            e.preventDefault();
            const el = e.currentTarget;
            applying.current = true;
            const caret = draft.insertChip(
              el.selectionStart,
              el.selectionEnd,
              text,
            );
            applying.current = false;
            setCaret(el, draft, caret);
          }}
          onCopy={(e) => {
            clipboard(e, false);
          }}
          onCut={(e) => {
            clipboard(e, true);
          }}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing) {
              e.stopPropagation();
              return;
            }
            const el = e.currentTarget;
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              void store.submit(chatId);
            } else if (
              e.key === "Tab" &&
              e.shiftKey &&
              !e.ctrlKey &&
              !e.altKey &&
              !e.metaKey
            ) {
              e.preventDefault();
              if (!e.repeat) {
                void store.cycleMode(chatId);
              }
            } else if (
              e.key === "Tab" &&
              !e.shiftKey &&
              !e.ctrlKey &&
              !e.altKey &&
              !e.metaKey
            ) {
              // P2.6 P3: Tab from the composer reaches a waiting card.
              const button = document.querySelector<HTMLButtonElement>(
                "[data-ask-live] button:enabled",
              );
              if (button !== null) {
                e.preventDefault();
                button.focus();
              }
            } else if (
              e.ctrlKey &&
              !e.shiftKey &&
              e.key.toLowerCase() === "z"
            ) {
              if (draft.undoChip()) {
                e.preventDefault();
                setCaret(el, draft, draft.display().length);
              }
            } else if (
              e.ctrlKey &&
              (e.key.toLowerCase() === "y" ||
                (e.shiftKey && e.key.toLowerCase() === "z"))
            ) {
              if (draft.redoChip()) {
                e.preventDefault();
                setCaret(el, draft, draft.display().length);
              }
            }
          }}
        />
        {running ? (
          <button
            type="button"
            className="stop"
            onClick={() => {
              void store.cancel(chatId);
            }}
          >
            Stop
          </button>
        ) : (
          <button
            type="button"
            className="send primary"
            disabled={
              !connected ||
              (draft.isBlank() && placeholder !== "Press Enter to resume")
            }
            onClick={() => {
              void store.submit(chatId);
            }}
          >
            Send
          </button>
        )}
      </div>
    </div>
  );
}
