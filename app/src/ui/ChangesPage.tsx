// What one task, or one waiting review card, changed: its files as folds, each with its diff (b4 CV).
import {
  Fragment,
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
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { covered } from "./Cards";
import { isPlainEsc } from "./memory/keep";
import { Button } from "./parts/Button";
import { Fold } from "./parts/Fold";
import { StopList } from "./parts/StopList";

const LINES_AT_ONCE = 300;
const CAN_OBSERVE = "IntersectionObserver" in window;

function Line({ line }: { line: ChangeLine }) {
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
    <div className={`change-line${look}`}>
      <span className="change-n">{n}</span>
      <span>{sign}</span>
      <span className="change-text">
        <Escaped text={text} oneLine />
      </span>
    </div>
  );
}

// A diff can hold 100,000 lines, so the next ones are drawn when the view comes near them.
const Lines = memo(function Lines({ text }: { text: string }) {
  const lines = useMemo(() => changeLines(text), [text]);
  const [drawn, setDrawn] = useState(
    CAN_OBSERVE ? LINES_AT_ONCE : Number.POSITIVE_INFINITY,
  );
  const end = useRef<HTMLDivElement>(null);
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
  return (
    <div className="change-lines">
      {lines.slice(0, drawn).map((line, i) => (
        <Line key={i} line={line} />
      ))}
      {hasMore && <div ref={end} />}
    </div>
  );
});

function Diff({
  diff,
  canAsk,
  onShow,
}: {
  diff: DiffState | undefined;
  canAsk: boolean;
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
          <Lines text={diff.text} />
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
}: {
  store: AppStore;
  file: TaskChange;
  isOpen: boolean;
  diff: DiffState | undefined;
  canAsk: boolean;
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
          onToggle={() => {
            store.toggleChange(path);
            if (isOpen) {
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
        <Diff
          diff={diff}
          canAsk={canAsk}
          onShow={() => {
            head.current?.querySelector("button")?.focus();
            void store.loadChange(path, true);
          }}
        />
      )}
    </li>
  );
});

export function ChangesPage({ store }: { store: AppStore }) {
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
  const hasMore =
    phase === "done" &&
    shown.length < (of.kind === "card" ? files.length : total);
  return (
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
  );
}
