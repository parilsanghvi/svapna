// The composer: typed and pasted text tracked apart (fail closed), long pastes as chips, Enter to send or queue, Send turning into Stop (P1.6 S6, S7, Q9).
import { escapedText } from "../model/escape";
import {
  useEffect,
  useEffectEvent,
  useId,
  useLayoutEffect,
  useReducer,
  useRef,
  useState,
} from "react";
import type { ChatMode } from "../generated/ChatMode";
import { liveAsk } from "../model/chat";
import {
  MODE_COPY,
  MODE_LABEL,
  PICTURE_COPY,
  degradedCopy,
  modeTitle,
} from "../model/copy";
import { type Draft, isLongPaste, originOf } from "../model/draft";
import { pathText } from "../model/files";
import { type AppStore, useAppState } from "../model/store";
import { fallbackFocus } from "./Cards";
import {
  CommandMenu,
  CommandRefused,
  markedId,
  useCommands,
} from "./dreams/Commands";
import { FileMenu, markedFileId, useFiles } from "./FileList";
import { ModelButton } from "./ModelMenu";
import { BoxPictures } from "./Pictures";
import { Button } from "./parts/Button";
import { Menu } from "./parts/Menu";

export interface Before {
  inputType: string;
  start: number;
  end: number;
  value: string;
}

// The edit that turned `old` into `next`: the pre-edit selection when it explains the change, else a plain diff.
export function editOf(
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

export function QueuedList({
  store,
  chatId,
}: {
  store: AppStore;
  chatId: string;
}) {
  const pending = useAppState(store, (s) => s.views[chatId]?.pending);
  const list = useRef<HTMLUListElement>(null);
  const focused = useRef<{ row: number; button: number } | null>(null);
  // UI-3 NL5: when the row with focus goes, the same button of the next row takes it.
  useLayoutEffect(() => {
    const was = focused.current;
    if (was === null || document.activeElement !== document.body) {
      return;
    }
    focused.current = null;
    const rows = list.current?.children;
    const row = rows?.[Math.min(was.row, rows.length - 1)];
    (row?.querySelectorAll("button")[was.button] ?? fallbackFocus())?.focus();
  }, [pending]);
  if (pending === undefined || pending.length === 0) {
    return null;
  }
  return (
    <ul
      ref={list}
      className="queued"
      onFocus={(e) => {
        const row = e.target.closest("li");
        focused.current =
          row === null
            ? null
            : {
                row: [...e.currentTarget.children].indexOf(row),
                button: [...row.querySelectorAll("button")].findIndex(
                  (b) => b === document.activeElement,
                ),
              };
      }}
      onBlur={() => {
        focused.current = null;
      }}
    >
      {pending.map((entry) => (
        <li key={entry.queueId}>
          <span
            className="queued-text"
            title={escapedText(entry.spans.map((s) => s.text).join(""))}
          >
            {entry.spans.map((s) => s.text).join("")}
          </span>
          {entry.pictures !== undefined && entry.pictures.length > 0 && (
            <span className="queued-pictures">
              {PICTURE_COPY.queued(entry.pictures.length)}
            </span>
          )}
          <Button
            kind="ghost"
            onClick={() => {
              void store.unqueue(chatId, entry.queueId, true);
            }}
          >
            Edit
          </Button>
          <Button
            kind="ghost"
            onClick={() => {
              void store.unqueue(chatId, entry.queueId, false);
            }}
          >
            Remove
          </Button>
        </li>
      ))}
    </ul>
  );
}

const MODES: ChatMode[] = ["plan", "ask", "acceptEdits", "auto"];

// M1, A4 I1 to I3, UI-1 MO4: the chat's mode, always visible; a click opens its menu, and it changes only when modeChanged arrives (Q1); degraded Auto names its cause.
function ModeIndicator({ store, chatId }: { store: AppStore; chatId: string }) {
  const mode = useAppState(store, () => store.modeOf(chatId));
  const pending = useAppState(store, (s) => s.modePending[chatId] === true);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const causes = useAppState(store, () => store.degradedOf(chatId));
  const offered = useAppState(store, () => store.autoOffered());
  const leaving = useAppState(store, (s) => s.leaving[chatId] === true);
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  if (mode === null) {
    return null;
  }
  const degraded = causes.length > 0;
  return (
    <div className="mode-anchor">
      <Button
        ref={button}
        className={pending ? "mode pending" : "mode"}
        title={degraded ? modeTitle(causes, offered) : "Shift+Tab"}
        aria-busy={pending}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => {
          setOpen(!open);
        }}
      >
        {degraded ? degradedCopy(causes).label : MODE_LABEL[mode]}
        {pending && "…"}
      </Button>
      {open && (
        <Menu
          label={MODE_COPY.menu}
          className="mode-menu"
          opener={() => button.current}
          onClose={() => {
            setOpen(false);
          }}
          items={MODES.filter((m) => m !== "auto" || offered).map((m) => ({
            id: m,
            label: (
              <>
                <strong>{MODE_LABEL[m]}:</strong> {MODE_COPY[m]}
              </>
            ),
            hint:
              m === "auto" && causes.includes("noticeChanged")
                ? MODE_COPY.noticeChanged
                : undefined,
            checked: m === mode,
            disabled: !connected || leaving || pending,
            onChoose: () => {
              void store.chooseMode(chatId, m);
            },
          }))}
        />
      )}
    </div>
  );
}

export function setCaret(
  el: HTMLTextAreaElement,
  draft: Draft,
  caret: number,
): void {
  el.value = draft.display();
  el.setSelectionRange(caret, caret);
}

// Where the focus came back from by Tab, when that was the chat's rows and no card.
const FROM_ROWS = "rows";

const askOnPage = (): string | null =>
  document.querySelector("[data-ask-live]")?.getAttribute("data-ask-live") ??
  null;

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
  const fromCard = useRef<string | null>(null);
  const [, rerender] = useReducer((n: number) => n + 1, 0);
  const state = useAppState(
    store,
    (s) => s.sidebar[chatId]?.info.state ?? null,
  );
  const lastStop = useAppState(store, (s) => s.views[chatId]?.lastStop ?? null);
  const error = useAppState(
    store,
    (s) => s.composerErrors[chatId]?.text ?? null,
  );
  const connected = useAppState(store, (s) => s.connection === "connected");
  const running = state === "running" || state === "interrupted";
  // Catch-up A2: Stop ends the look at the folder too.
  const checking = useAppState(
    store,
    (s) => s.workspaces[chatId]?.catchingUp === true,
  );
  // UI-2 UC6: while this window's own delete of the unused chat is unanswered.
  const leaving = useAppState(store, (s) => s.leaving[chatId] === true);
  const wanted = useAppState(store, (s) => s.composerFocus);

  const ids = useId();
  const fieldId = `${ids}-field`;
  const menuId = `${ids}-commands`;
  const refusedId = `${ids}-refused`;
  const pictureId = `${ids}-pictures`;
  const hasPictures = draft.getPictures().length > 0;
  // Null without a reason to wait; the box's own changes render it anew.
  const pictureStop = useAppState(store, () => store.pictureStop(chatId));
  const isRefused = useAppState(
    store,
    (s) => s.dreams.refusals[chatId] !== undefined,
  );
  const commands = useCommands(store, draft, (letters) => {
    const el = ref.current;
    if (el !== null) {
      applying.current = true;
      const { caret } = draft.applyEdit(
        1,
        draft.display().length,
        letters,
        "pasted",
      );
      applying.current = false;
      draft.markFilled();
      setCaret(el, draft, caret);
      el.focus();
    }
  });
  const { onDraft } = commands;
  const filesId = `${ids}-files`;
  const files = useFiles(store, chatId, draft, ref, (at, path) => {
    const el = ref.current;
    if (el !== null) {
      const { start, word } = at;
      applying.current = true;
      const caret = draft.insertPath(
        start,
        start + 1 + word.length,
        pathText(path),
      );
      applying.current = false;
      setCaret(el, draft, caret);
      el.focus();
    }
  });
  const onTyped = useEffectEvent((isComposing: boolean) => {
    if (!isComposing) {
      files.onInput();
    }
  });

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
      onDraft();
      rerender();
    });
  }, [draft, onDraft]);

  const wasLeaving = useRef(leaving);
  const toCard = useRef(store.getSnapshot().reveal === chatId);
  // U3, N4: the composer takes focus when its chat opens, unless a card waits there or a modal is open, since Y, A and N ignore text fields.
  useEffect(() => {
    const freed = wasLeaving.current && !leaving;
    wasLeaving.current = leaving;
    const at = document.activeElement;
    if (
      leaving ||
      (freed && at !== document.body && at?.closest(".sidebar") == null)
    ) {
      return;
    }
    const s = store.getSnapshot();
    const revealed = toCard.current;
    toCard.current = false;
    const info = s.sidebar[chatId]?.info;
    const waiting =
      liveAsk(s.views[chatId]) !== null ||
      info?.pendingAsk === true ||
      (revealed && info?.pendingGateCardId != null);
    if (
      !waiting &&
      s.finding === null &&
      document.querySelector("dialog[open]") === null
    ) {
      ref.current?.focus();
    }
  }, [store, chatId, leaving, wanted]);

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
      onTyped(e instanceof InputEvent && e.isComposing);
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
      {error !== null && <div className="composer-error">{error}</div>}
      <CommandRefused store={store} chatId={chatId} id={refusedId} />
      <FileMenu id={filesId} list={files} />
      <div className="composer-box">
        <CommandMenu id={menuId} labelledBy={fieldId} list={commands} />
        <BoxPictures
          store={store}
          chatId={chatId}
          draft={draft}
          toText={() => {
            ref.current?.focus();
          }}
        />
        <textarea
          id={fieldId}
          ref={ref}
          className="composer-text"
          rows={1}
          disabled={leaving}
          placeholder={placeholder}
          aria-label="Message"
          aria-autocomplete="list"
          aria-controls={
            files.isOpen
              ? filesId
              : commands.rows.length > 0
                ? menuId
                : undefined
          }
          aria-activedescendant={
            markedFileId(filesId, files) ?? markedId(menuId, commands)
          }
          aria-invalid={isRefused || undefined}
          aria-describedby={
            isRefused ? refusedId : hasPictures ? pictureId : undefined
          }
          spellCheck
          onCompositionStart={() => {
            commands.setComposing(true);
          }}
          onCompositionEnd={() => {
            commands.setComposing(false);
            files.onInput();
          }}
          onSelect={files.onCaret}
          onBlur={() => {
            commands.shut();
            files.shut();
          }}
          onFocus={(e) => {
            const from = e.relatedTarget?.closest(
              "[data-ask-live], .waiting-slot",
            );
            fromCard.current =
              from != null
                ? askOnPage()
                : e.relatedTarget?.closest(".rows") != null
                  ? FROM_ROWS
                  : null;
          }}
          onClick={() => {
            fromCard.current = null;
          }}
          onPaste={(e) => {
            const text = e.clipboardData.getData("text/plain");
            // b8 IN1: a picture counts only when no words come with it.
            const files = [...e.clipboardData.files];
            if (text.trim() === "" && files.length > 0) {
              e.preventDefault();
              store.addPictures(chatId, files);
              return;
            }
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
            if (files.onKey(e) || commands.onKey(e)) {
              return;
            }
            const el = e.currentTarget;
            const passed = fromCard.current;
            fromCard.current = null;
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              void store.submit(chatId);
            } else if (
              e.key === "ArrowUp" &&
              !e.repeat &&
              !e.shiftKey &&
              !e.ctrlKey &&
              !e.altKey &&
              !e.metaKey &&
              draft.isEmpty()
            ) {
              const last = store.lastSent(chatId);
              if (last !== null) {
                e.preventDefault();
                commands.keepShut();
                draft.bringBack(last);
                setCaret(el, draft, draft.display().length);
                el.scrollTop = el.scrollHeight;
              }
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
              // P2.6 P3, pol1 TB7b: Tab from the composer reaches a waiting card, then Try again, unless it just came from there.
              const find = (selector: string) =>
                document.querySelector<HTMLButtonElement>(selector);
              const card =
                askOnPage() === passed
                  ? null
                  : find("[data-ask-live] button:enabled");
              const stopId = store.stopToTry(chatId);
              if (passed === FROM_ROWS || (card === null && stopId === null)) {
                return;
              }
              const button = card ?? find("[data-try-again]");
              if (button === null && stopId !== null) {
                e.preventDefault();
                store.goToRow(chatId, stopId);
              } else if (button !== null) {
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
        <div className="composer-bar">
          <div className="composer-set">
            <ModeIndicator store={store} chatId={chatId} />
            <ModelButton store={store} chatId={chatId} />
          </div>
          {running || checking ? (
            <Button
              className="stop"
              onClick={() => {
                void store.cancel(chatId);
              }}
            >
              Stop
            </Button>
          ) : (
            <Button
              kind="primary"
              className="send"
              disabled={
                !connected ||
                leaving ||
                pictureStop !== null ||
                (draft.isBlank() && placeholder !== "Press Enter to resume")
              }
              onClick={() => {
                void store.submit(chatId);
              }}
            >
              Send
            </Button>
          )}
        </div>
      </div>
      {hasPictures && (
        <p id={pictureId} className="picture-note">
          {pictureStop !== null && pictureStop !== "" && (
            <span className="picture-stop">{pictureStop}</span>
          )}
          {pictureStop === "" && (
            <span className="picture-reading">{`${PICTURE_COPY.reading}. `}</span>
          )}
          <span className="picture-warning">{PICTURE_COPY.warning}</span>
        </p>
      )}
    </div>
  );
}
