// What one task, or one waiting review card, changed: its files as folds, each with its diff (b4 CV).
import {
  Fragment,
  type KeyboardEvent as Pressed,
  memo,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { TaskChange } from "../generated/TaskChange";
import {
  CHANGES_COPY,
  type ChangeLine,
  changeLines,
  countsCopy,
  countsOf,
  hiddenLine,
  hiddenShort,
  overCopy,
} from "../model/changes";
import { LIVE_COPY, REVIEW_COPY, pathStatusCopy } from "../model/copy";
import { escapedText } from "../model/escape";
import type { DiffState } from "../model/review";
import {
  type ChangeNote,
  NO_NOTES,
  NOTES_COPY,
  type Notes,
  closeField,
  keepField,
  openField,
  removeNote,
  writeField,
} from "../model/notes";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { covered } from "./Cards";
import { KeptNote, NoteField, NotesBar } from "./ChangeNotes";
import { isPlainEsc } from "./memory/keep";
import { Button } from "./parts/Button";
import { Fold } from "./parts/Fold";
import { StopList } from "./parts/StopList";

const LINES_AT_ONCE = 300;
const CAN_OBSERVE = "IntersectionObserver" in window;

// NT7: a click that makes or takes away a mark is no click on a line.
const isMarked = () => window.getSelection()?.isCollapsed === false;

interface LineNotes {
  canNote: boolean;
  kept: readonly ChangeNote[];
  field: ChangeNote | null;
  onOpen: (at: number, line: ChangeNote["line"]) => void;
  onWrite: (text: string) => void;
  onKeep: () => void;
  onCancel: () => void;
  onRemove: (at: number) => void;
}

const Line = memo(function Line({
  line,
  at,
  isStop,
  isNoted,
  canNote,
}: {
  line: ChangeLine;
  at: number;
  isStop: boolean;
  isNoted: boolean;
  canNote: boolean;
}) {
  if (line.kind !== "line") {
    return (
      <div className="change-line apart">
        {line.kind === "gap" ? (
          CHANGES_COPY.leftOut
        ) : (
          <Escaped text={line.text} oneLine />
        )}
      </div>
    );
  }
  const { sign, n, text } = line;
  const look = sign === "+" ? " add" : sign === "-" ? " del" : "";
  return (
    <div
      className={`change-line${look}${isNoted ? " noted" : ""}${canNote ? " can-note" : ""}`}
      data-at={at}
      role={canNote ? "button" : undefined}
      tabIndex={isStop ? 0 : -1}
      aria-description={isNoted ? NOTES_COPY.noted : undefined}
    >
      <span className="change-n">{n}</span>
      <span>{sign}</span>
      <span className="change-text">
        <Escaped text={text} />
      </span>
    </div>
  );
});

// A diff can hold 100,000 lines, so the next ones are drawn when the view comes near them.
const Lines = memo(function Lines({
  text,
  notes,
}: {
  text: string;
  notes: LineNotes;
}) {
  const lines = useMemo(() => changeLines(text), [text]);
  const [drawn, setDrawn] = useState(
    CAN_OBSERVE ? LINES_AT_ONCE : Number.POSITIVE_INFINITY,
  );
  const [stop, setStop] = useState(() =>
    lines.findIndex((line) => line.kind === "line"),
  );
  const box = useRef<HTMLDivElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const hadMark = useRef(false);
  const hasMore = drawn < lines.length;
  useEffect(() => {
    const el = end.current;
    if (el === null || !hasMore) {
      return undefined;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          setDrawn((n) => n + LINES_AT_ONCE);
        }
      },
      { root: el.closest(".changes-page"), rootMargin: "0px 0px 1200px" },
    );
    observer.observe(el);
    return () => {
      observer.disconnect();
    };
  }, [hasMore, drawn]);
  const { canNote, kept, field, onOpen, onWrite, onKeep, onCancel, onRemove } =
    notes;
  const byLine = useMemo(
    () => new Map(kept.map((note) => [note.at, note])),
    [kept],
  );
  const lineAt = (at: number) =>
    box.current?.querySelector<HTMLElement>(`[data-at="${String(at)}"]`);
  // The field or the buttons go, and the focus stays at their line.
  const backTo = (at: number, act: () => void) => () => {
    setStop(at);
    lineAt(at)?.focus();
    act();
  };
  const open = (at: number) => {
    const line = lines[at];
    if (canNote && line?.kind === "line") {
      setStop(at);
      onOpen(at, line);
    }
  };
  const placeOf = (target: EventTarget) => {
    const line =
      target instanceof Element
        ? target.closest<HTMLElement>("[data-at]")
        : null;
    return line === null ? null : Number(line.dataset.at);
  };
  const onKeyDown = (e: Pressed<HTMLDivElement>) => {
    const at = placeOf(e.target);
    if (at === null || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) {
      return;
    }
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      open(at);
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const step = e.key === "ArrowDown" ? 1 : -1;
      let to = at + step;
      while (lines[to] !== undefined && lines[to]?.kind !== "line") {
        to += step;
      }
      const next = lineAt(to);
      if (next != null) {
        setStop(to);
        next.focus();
      }
    }
  };
  return (
    <div
      ref={box}
      className="change-lines"
      data-one-stop
      onKeyDown={onKeyDown}
      onMouseDown={() => {
        hadMark.current = isMarked();
      }}
      onClick={(e) => {
        const at = placeOf(e.target);
        if (at !== null && !hadMark.current && !isMarked()) {
          open(at);
        }
      }}
    >
      {lines.slice(0, drawn).map((line, i) => {
        const note = byLine.get(i);
        const isOpen = field?.at === i;
        return (
          <Fragment key={i}>
            <Line
              line={line}
              at={i}
              isStop={stop === i}
              isNoted={isOpen || note !== undefined}
              canNote={canNote}
            />
            {isOpen ? (
              <NoteField
                note={field}
                onWrite={onWrite}
                onKeep={backTo(i, onKeep)}
                onCancel={backTo(i, onCancel)}
              />
            ) : (
              note !== undefined && (
                <KeptNote
                  note={note}
                  onEdit={() => {
                    onOpen(i, note.line);
                  }}
                  onRemove={backTo(i, () => {
                    onRemove(i);
                  })}
                />
              )
            )}
          </Fragment>
        );
      })}
      {hasMore && <div ref={end} />}
    </div>
  );
});

function Diff({
  diff,
  canAsk,
  notes,
  onShow,
}: {
  diff: DiffState | undefined;
  canAsk: boolean;
  notes: LineNotes;
  onShow: () => void;
}) {
  switch (diff?.state) {
    case undefined:
      return <p className="change-note">{CHANGES_COPY.notLoaded}</p>;
    case "loading":
      return <p className="change-note">{LIVE_COPY.loading}</p>;
    case "text":
      return (
        <>
          <Lines text={diff.text} notes={notes} />
          {diff.cut && <p className="change-note">{REVIEW_COPY.cut}</p>}
        </>
      );
    case "binary":
      return <p className="change-note">{REVIEW_COPY.binary}</p>;
    case "hidden":
      return (
        <>
          <p className="change-note">
            {hiddenLine(diff.why)}{" "}
            <Button disabled={!canAsk} onClick={onShow}>
              {CHANGES_COPY.show}
            </Button>
          </p>
          {diff.error !== null && (
            <p role="alert" className="change-wrong">
              {diff.error}
            </p>
          )}
        </>
      );
    case "error":
      return <p className="change-wrong">{diff.text}</p>;
  }
}

const File = memo(function File({
  store,
  file,
  isOpen,
  diff,
  canAsk,
  canNote,
  kept,
  field,
  change,
}: {
  store: AppStore;
  file: TaskChange;
  isOpen: boolean;
  diff: DiffState | undefined;
  canAsk: boolean;
  canNote: boolean;
  kept: readonly ChangeNote[];
  field: ChangeNote | null;
  change: (next: (notes: Notes) => Notes) => void;
}) {
  const head = useRef<HTMLDivElement>(null);
  const { path, status } = file;
  const nameAt = path.lastIndexOf("/") + 1;
  // The diff's answer is newer than the list's.
  const why =
    diff === undefined || diff.state === "error"
      ? (file.hidden ?? null)
      : diff.state === "loading"
        ? (diff.reveal?.why ?? file.hidden ?? null)
        : diff.why;
  const counts =
    countsOf(diff) ??
    (why === null && file.added != null && file.removed != null
      ? { added: file.added, removed: file.removed }
      : null);
  // NT5: a line of a hidden file takes no note.
  const takesNotes = canNote && why === null;
  const notes = useMemo<LineNotes>(
    () => ({
      canNote: takesNotes,
      kept,
      field,
      onOpen: (at, line) => {
        change((now) => openField(now, { path, at }, line));
      },
      onWrite: (text) => {
        change((now) => writeField(now, text));
      },
      onKeep: () => {
        change(keepField);
      },
      onCancel: () => {
        change(closeField);
      },
      onRemove: (at) => {
        change((now) => removeNote(now, { path, at }));
      },
    }),
    [takesNotes, kept, field, change, path],
  );
  const says = [
    pathStatusCopy(status),
    counts === null ? "" : countsCopy(counts.added, counts.removed),
    why === null ? "" : hiddenShort(why),
  ].filter((text) => text !== "");
  return (
    <li data-path={path}>
      <div ref={head} className={isOpen ? "change-head open" : "change-head"}>
        <Fold
          open={isOpen}
          wide
          onToggle={() => {
            store.toggleChange(path);
            if (isOpen) {
              change((now) =>
                now.field?.path === path ? keepField(now) : now,
              );
              head.current?.parentElement?.scrollIntoView({ block: "nearest" });
            }
          }}
          line={
            <>
              <code title={escapedText(path)}>
                <span>
                  <Escaped text={path.slice(0, nameAt)} oneLine />
                </span>
                <span>
                  <Escaped text={path.slice(nameAt)} oneLine />
                </span>
              </code>{" "}
              <span className="change-says">{says.join(" \u00b7 ")}</span>
            </>
          }
        />
      </div>
      {isOpen && (
        <div data-own-stops>
          <Diff
            diff={diff}
            canAsk={canAsk}
            notes={notes}
            onShow={() => {
              head.current?.querySelector("button")?.focus();
              void store.loadChange(path, true);
            }}
          />
        </div>
      )}
    </li>
  );
});

const NONE: readonly ChangeNote[] = [];

export function ChangesPage({ store }: { store: AppStore }) {
  const key = useAppState(store, (s) => s.changes?.key);
  return key === undefined ? null : <Page key={key} store={store} />;
}

function Page({ store }: { store: AppStore }) {
  const [notes, setNotes] = useState(NO_NOTES);
  const canNote = useAppState(store, () => store.takesNotes());
  const keptOf = useMemo(() => {
    const byPath = new Map<string, ChangeNote[]>();
    for (const note of notes.kept) {
      byPath.set(note.path, [...(byPath.get(note.path) ?? []), note]);
    }
    return byPath;
  }, [notes.kept]);
  const changes = useAppState(store, (s) => s.changes);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const over = useAppState(store, (s) =>
    s.changes === null
      ? null
      : overCopy(s.views[s.changes.chatId], s.changes.of),
  );
  const ofCard = useAppState(store, (s) =>
    s.changes?.of.kind === "card"
      ? s.reviewDiffs[s.changes.of.cardId]
      : undefined,
  );
  // The card's record goes when it is answered; what the page showed stays (CV11).
  const kept = useRef(ofCard);
  if (over === null) {
    kept.current = ofCard;
  }
  const page = useRef<HTMLElement>(null);
  const title = useRef<HTMLHeadingElement>(null);
  // How many files stood there when "Show 100 more" was pressed.
  const before = useRef<number | null>(null);
  const first = changes?.first ?? null;
  const isThere = changes?.files.some((file) => file.path === first) === true;
  useLayoutEffect(() => {
    title.current?.focus();
  }, []);
  useLayoutEffect(() => {
    if (!isThere) {
      return;
    }
    const row = [
      ...(page.current?.querySelectorAll<HTMLElement>("[data-path]") ?? []),
    ].find((el) => el.dataset.path === first);
    row?.scrollIntoView({ block: "start" });
    if (page.current?.contains(document.activeElement) === true) {
      row?.querySelector("button")?.focus({ preventScroll: true });
    }
  }, [isThere, first]);
  useLayoutEffect(() => {
    const at = before.current;
    const next =
      at === null
        ? undefined
        : page.current?.querySelectorAll<HTMLElement>("[data-path]")[at];
    if (next !== undefined) {
      before.current = null;
      if (document.activeElement === document.body) {
        next.querySelector("button")?.focus();
      }
    }
  }, [changes]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (isPlainEsc(e) && !covered()) {
        e.preventDefault();
        e.stopImmediatePropagation();
        store.leaveChanges();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [store]);
  if (changes === null) {
    return null;
  }
  const { of, files, total, atLeast, phase, error, more, open } = changes;
  const diffs = of.kind === "card" ? kept.current : changes.diffs;
  // Once the card is gone, no answer reaches its record.
  const diffOf = (path: string) => {
    const diff = diffs?.get(path);
    return of.kind === "card" && over !== null && diff?.state === "loading"
      ? undefined
      : diff;
  };
  const shown = of.kind === "card" ? files.slice(0, changes.shown) : files;
  const { field } = notes;
  const hasMore =
    phase === "done" &&
    shown.length < (of.kind === "card" ? files.length : total);
  return (
    <>
      <section ref={page} className="search-page changes-page">
        <div className="search-inner">
          <Button
            kind="ghost"
            className="back flush"
            onClick={() => {
              store.leaveChanges();
            }}
          >
            {CHANGES_COPY.back}
          </Button>
          <div className="search-top">
            <h1 ref={title} tabIndex={-1}>
              {CHANGES_COPY.title}
            </h1>
            <span role="status">
              {phase === "reading"
                ? LIVE_COPY.loading
                : total > 0 &&
                  [
                    REVIEW_COPY.files(total),
                    ...(atLeast > 0 ? [REVIEW_COPY.atLeast(atLeast)] : []),
                  ].join(" ")}
            </span>
          </div>
          {changes.summary !== null && (
            <p className="search-where">
              <Escaped text={changes.summary} oneLine />
            </p>
          )}
          {canNote && <p className="note-says">{NOTES_COPY.hint}</p>}
          {over !== null && (
            <p role="status" className="change-over">
              {over}
            </p>
          )}
          {error !== null && (
            <p role="alert" className="change-wrong">
              {error}
            </p>
          )}
          <StopList className="changes-files">
            {shown.map((file) => (
              <File
                key={file.path}
                store={store}
                file={file}
                isOpen={open.has(file.path)}
                diff={diffOf(file.path)}
                canAsk={connected && over === null}
                canNote={canNote}
                kept={keptOf.get(file.path) ?? NONE}
                field={field?.path === file.path ? field : null}
                change={setNotes}
              />
            ))}
          </StopList>
          {hasMore && (
            <Fragment>
              {more === "failed" && (
                <p role="alert" className="change-wrong">
                  {CHANGES_COPY.moreFailed}
                </p>
              )}
              <Button
                disabled={over !== null || !connected}
                aria-disabled={more === "reading"}
                onClick={() => {
                  before.current = shown.length;
                  store.moreChanges();
                }}
              >
                {CHANGES_COPY.more}
              </Button>
            </Fragment>
          )}
        </div>
      </section>
      <NotesBar
        store={store}
        notes={notes}
        paths={files.map(({ path }) => path)}
        setNotes={setNotes}
        onEmpty={() => {
          const at = notes.kept[0];
          const row = [
            ...(page.current?.querySelectorAll<HTMLElement>("[data-path]") ??
              []),
          ].find((el) => el.dataset.path === at?.path);
          (
            row?.querySelector<HTMLElement>(`[data-at="${String(at?.at)}"]`) ??
            title.current
          )?.focus();
        }}
      />
    </>
  );
}
