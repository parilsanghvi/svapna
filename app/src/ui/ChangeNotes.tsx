// Notes on the lines of a change: the field under a line, a kept note, and the bar that sends them (b4 NT, PP5 to PP11).
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import {
  type ChangeNote,
  NO_NOTES,
  NOTES_COPY,
  type Notes,
  allNotes,
  notesLeft,
  notesMessage,
  overLength,
} from "../model/notes";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { Confirm } from "./Confirm";
import { announce } from "./Live";
import { Button } from "./parts/Button";
import { TextField } from "./parts/Field";

export function NoteField({
  note,
  onWrite,
  onKeep,
  onCancel,
}: {
  note: ChangeNote;
  onWrite: (text: string) => void;
  onKeep: () => void;
  onCancel: () => void;
}) {
  const box = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    const el = box.current;
    el?.focus();
    el?.setSelectionRange(el.value.length, el.value.length);
    el?.closest(".note")?.scrollIntoView({ block: "nearest" });
  }, []);
  const isBlank = note.text.trim() === "";
  const over = overLength(note.text);
  const canKeep = !isBlank && over === 0;
  return (
    <div className="note">
      <div
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) {
            return;
          }
          if (e.key === "Enter" && e.ctrlKey) {
            e.preventDefault();
            if (canKeep) {
              onKeep();
            }
          } else if (e.key === "Escape") {
            e.preventDefault();
            e.nativeEvent.stopImmediatePropagation();
            if (isBlank) {
              onCancel();
            }
          }
        }}
      >
        <TextField
          label={NOTES_COPY.label(note.line.n)}
          hideLabel
          oneLine={false}
          rows={2}
          value={note.text}
          error={over > 0 ? NOTES_COPY.tooLong(over) : null}
          boxRef={box}
          onChange={onWrite}
        />
      </div>
      <div className="actions">
        <Button disabled={!canKeep} onClick={onKeep}>
          {NOTES_COPY.keep}
        </Button>
        <Button kind="ghost" onClick={onCancel}>
          {NOTES_COPY.cancel}
        </Button>
        <span className="note-says">{NOTES_COPY.keys}</span>
      </div>
    </div>
  );
}

export function KeptNote({
  note,
  onEdit,
  onRemove,
}: {
  note: ChangeNote;
  onEdit: () => void;
  onRemove: () => void;
}) {
  return (
    <div className="note">
      <p>
        <Escaped text={note.text.trim()} />
      </p>
      <div className="actions">
        <Button kind="ghost" className="flush" onClick={onEdit}>
          {NOTES_COPY.edit}
        </Button>
        <Button kind="ghost" onClick={onRemove}>
          {NOTES_COPY.remove}
        </Button>
      </div>
    </div>
  );
}

type Asking =
  | { kind: "all" }
  | { kind: "leave"; go: () => unknown }
  | { kind: "close"; go: () => void };

export function NotesBar({
  store,
  notes,
  paths,
  setNotes,
  onEmpty,
}: {
  store: AppStore;
  notes: Notes;
  paths: readonly string[];
  setNotes: (notes: Notes) => void;
  // Takes the focus once every note is deleted.
  onEmpty: () => void;
}) {
  const off = useAppState(store, () => store.notesOff());
  const [asking, setAsking] = useState<Asking | null>(null);
  const [isSending, setIsSending] = useState(false);
  const [wrong, setWrong] = useState<string | null>(null);
  const removeAll = useRef<HTMLButtonElement>(null);
  // The button that asked is drawn anew when the answer was no.
  const asked = useRef<Asking["kind"] | null>(null);
  useLayoutEffect(() => {
    if (
      asking === null &&
      asked.current === "all" &&
      document.activeElement === document.body
    ) {
      removeAll.current?.focus();
    }
    asked.current = asking?.kind ?? null;
  }, [asking]);
  const all = allNotes(notes);
  const count = all.length;
  const hasNotes = count > 0;
  const askClose = useCallback((go: () => void) => {
    setAsking({ kind: "close", go });
  }, []);
  useEffect(() => {
    if (!hasNotes) {
      return undefined;
    }
    store.holdLeaving((go) => {
      setAsking({ kind: "leave", go });
    });
    store.holdClosing(askClose);
    return () => {
      store.holdLeaving(null);
      store.holdClosing(null);
    };
  }, [store, hasNotes, askClose]);
  if (!hasNotes) {
    return null;
  }
  const text = () => notesMessage(all, paths);
  const stay = () => {
    setAsking(null);
    if (asking?.kind === "close") {
      store.holdClosing(askClose);
    }
  };
  const send = async () => {
    setAsking(null);
    setWrong(null);
    setIsSending(true);
    const { key } = store.getSnapshot().changes ?? {};
    const why = await store.sendNotes(text());
    if (store.getSnapshot().changes?.key !== key) {
      return;
    }
    setIsSending(false);
    if (why === null) {
      await store.leaveHeld(() => {
        store.leaveChanges(true);
      });
    } else {
      setWrong(why);
    }
  };
  const left = notesLeft(count);
  const says = [
    NOTES_COPY.count(count),
    ...(left === null || off !== null ? [] : [NOTES_COPY.left(left)]),
    off ?? NOTES_COPY.sends,
  ].join(" \u00b7 ");
  const isTooLong = all.some((note) => overLength(note.text) > 0);
  const canSend = off === null && !isSending && !isTooLong;
  const problem = notes.isFull ? NOTES_COPY.full : wrong;
  return (
    <footer className="save-bar notes-bar">
      <div className="save-bar-inner">
        {problem !== null && asking === null && (
          <p role="alert" className="change-wrong">
            {problem}
          </p>
        )}
        {asking?.kind === "all" ? (
          <Confirm
            label={NOTES_COPY.removeAll}
            text={NOTES_COPY.askAll(count)}
            confirm={NOTES_COPY.removeAll}
            cancel={NOTES_COPY.stay}
            disabled={false}
            onConfirm={() => {
              onEmpty();
              setNotes(NO_NOTES);
            }}
            onClose={stay}
          />
        ) : asking !== null ? (
          <Confirm
            label={NOTES_COPY.askLeave(count)}
            text={NOTES_COPY.askLeave(count)}
            confirm={
              asking.kind === "close" ? NOTES_COPY.close : NOTES_COPY.leave
            }
            cancel={NOTES_COPY.stay}
            disabled={false}
            {...(asking.kind === "leave" && canSend
              ? {
                  first: {
                    text: NOTES_COPY.send,
                    onClick: () => {
                      void send();
                    },
                  },
                }
              : {})}
            onConfirm={() => {
              void store.leaveHeld(asking.go);
            }}
            onClose={stay}
          />
        ) : (
          <div className="actions">
            <span role="status" className="note-says">
              {says}
            </span>
            {count > 1 && (
              <Button
                ref={removeAll}
                kind="ghost"
                className="apart"
                onClick={() => {
                  setAsking({ kind: "all" });
                }}
              >
                {NOTES_COPY.removeAll}
              </Button>
            )}
            <Button
              onClick={() => {
                void navigator.clipboard.writeText(text()).then(
                  () => {
                    setWrong(null);
                    announce(NOTES_COPY.copied);
                  },
                  () => {
                    setWrong(NOTES_COPY.notCopied);
                  },
                );
              }}
            >
              {NOTES_COPY.copy}
            </Button>
            <Button
              kind="primary"
              disabled={!canSend}
              onClick={() => {
                void send();
              }}
            >
              {NOTES_COPY.send}
            </Button>
          </div>
        )}
      </div>
    </footer>
  );
}
