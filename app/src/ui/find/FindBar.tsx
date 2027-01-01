// Find in the open chat: the bar under its header, the count, and the way from find to find (B2 FC).
import {
  type ReactElement,
  type RefObject,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { ChatFindResult } from "../../generated/ChatFindResult";
import { type Row, isOutsideTool } from "../../model/chat";
import {
  FIND_COPY,
  type Found,
  MOST_MARKS,
  MOST_QUERY,
  type Mark,
  countCopy,
  countIn,
  numberOf,
  resultTexts,
  rowAt,
  searchedRows,
  sizeOf,
  stepFrom,
  totalOf,
} from "../../model/finds";
import type { Around, DisplayRow, Undos } from "../../model/fold";
import { appKeyOf } from "../../model/keys";
import { type AppStore, useAppState } from "../../model/store";
import { fallbackFocus } from "../Cards";
import { keysStandDown } from "../Keys";
import { TextBox } from "../parts/Field";
import { Button } from "../parts/Button";
import { Icon } from "../parts/Icon";
import { type Drawn, drawnFinds, loadDrawing, textsOf } from "./drawn";

const COUNT_AFTER_MS = 150;
const READ_AGAIN_AFTER_MS = 200;
const SLICE_MS = 12;
const RESULT_WAIT_MS = 15_000;

type Searched = ReturnType<typeof searchedRows>;

// The scrolling list of rows, as the bar needs it.
export interface FindRows {
  scroller: RefObject<HTMLDivElement | null>;
  boxes: RefObject<HTMLDivElement | null>;
  atBottom: RefObject<boolean>;
  items: DisplayRow[];
  around: Around;
  scrollTo: (index: number) => void;
  draw: (shown: DisplayRow) => ReactElement;
}

// What find opened, to be closed when it goes on, unless the user touched it.
interface Opened {
  key: string;
  group: string | null;
  line: string | null;
  folds: HTMLElement[];
  isTouched: boolean;
}

interface Answer {
  query: string;
  upTo: number;
  result: ChatFindResult | null;
}

const frame = () =>
  new Promise<void>((done) => {
    requestAnimationFrame(() => {
      done();
    });
  });

async function until<T>(
  look: () => T | null | undefined,
  isOver: () => boolean,
  ms = 1000,
): Promise<T | null> {
  const end = performance.now() + ms;
  for (;;) {
    const found = look();
    if (found != null) {
      return found;
    }
    if (isOver() || performance.now() > end) {
      return null;
    }
    await frame();
  }
}

function sourceOf(shown: DisplayRow): unknown {
  switch (shown.kind) {
    case "row":
      return shown.ways ?? shown.row;
    case "helped":
      return shown.row;
    case "closing":
      return shown.text;
    case "toolGroup":
      return shown.group.line;
    case "ways":
      return shown.ways;
  }
}

function resultSeqOf({ shown }: Searched[number]): number | null {
  return shown.kind === "row" &&
    shown.row.kind === "tool" &&
    shown.row.verdict?.outcome !== "blocked"
    ? shown.row.resultSeq
    : null;
}

// The words of every row, read in short steps so that typing never waits.
function useTexts(
  searched: Searched,
  draw: FindRows["draw"],
): { texts: ReadonlyMap<string, readonly string[]>; isRead: boolean } {
  const known = useRef(
    new Map<string, { of: unknown; texts: readonly string[] }>(),
  );
  const [read, setRead] = useState<{
    of: Searched | null;
    texts: ReadonlyMap<string, readonly string[]>;
  }>({ of: null, texts: new Map() });
  const latestDraw = useRef(draw);
  latestDraw.current = draw;
  const isFirst = useRef(true);
  useEffect(() => {
    let isOver = false;
    const run = async () => {
      await loadDrawing();
      let from = performance.now();
      const texts = new Map<string, readonly string[]>();
      for (const { shown } of searched) {
        const of = sourceOf(shown);
        let entry = known.current.get(shown.key);
        if (entry?.of !== of || entry === undefined) {
          if (performance.now() - from > SLICE_MS) {
            await new Promise((next) => setTimeout(next));
            from = performance.now();
          }
          if (isOver) {
            return;
          }
          entry = { of, texts: textsOf(latestDraw.current(shown)) };
          known.current.set(shown.key, entry);
        }
        texts.set(shown.key, entry.texts);
      }
      setRead({ of: searched, texts });
    };
    const timer = window.setTimeout(
      () => void run(),
      isFirst.current ? 0 : READ_AGAIN_AFTER_MS,
    );
    isFirst.current = false;
    return () => {
      isOver = true;
      window.clearTimeout(timer);
    };
  }, [searched]);
  return { texts: read.texts, isRead: read.of !== null };
}

// FC7: the daemon's counts, asked for 150 ms after the last key and again for new results, one question at a time.
function useAnswer(
  store: AppStore,
  chatId: string,
  query: string,
  newest: number,
): Answer | null {
  const [answer, setAnswer] = useState<Answer | null>(null);
  const asking = useRef<string | null>(null);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const [again, setAgain] = useState(0);
  useEffect(() => {
    if (query === "" || asking.current === query) {
      return undefined;
    }
    let isOver = false;
    asking.current = query;
    void store.findInResults(chatId, query).then((result) => {
      if (asking.current === query) {
        asking.current = null;
        if (!isOver) {
          setAnswer({ query, upTo: newest, result });
        } else {
          setAgain((n) => n + 1);
        }
      }
    });
    return () => {
      isOver = true;
    };
  }, [store, chatId, query, newest, connected, again]);
  return answer?.query === query ? answer : null;
}

function slotOf(scroller: HTMLElement | null, index: number) {
  return scroller?.querySelector<HTMLElement>(
    `.row-slot[data-index="${String(index)}"]`,
  );
}

const resultsOf = (slot: HTMLElement) => [
  ...slot.querySelectorAll<HTMLElement>("[data-tool-result]"),
];

const rectsOf = (range: Range): DOMRect[] =>
  "getClientRects" in range ? [...range.getClientRects()] : [];

// Brings the find into the middle of the view, and into view in every box inside that scrolls.
function centre(range: Range, scroller: HTMLElement): void {
  for (
    let el = range.startContainer.parentElement;
    el !== null && scroller.contains(el);
    el = el.parentElement
  ) {
    const [rect] = rectsOf(range);
    if (rect === undefined) {
      return;
    }
    const box = el.getBoundingClientRect();
    if (el === scroller || el.scrollHeight > el.clientHeight + 1) {
      const middle = (rect.top + rect.bottom) / 2;
      el.scrollTop += middle - (box.top + el.clientHeight / 2);
    }
    if (rect.left < box.left || rect.right > box.left + el.clientWidth) {
      if (el.scrollWidth > el.clientWidth + 1) {
        el.scrollLeft += rect.left - box.left - el.clientWidth / 3;
      }
    }
  }
}

// FC4: at most 200 marks in one row, the current one among them.
function marksOf(drawn: Drawn, now: number | null): Range[] {
  const most = Math.max(drawn.count - MOST_MARKS, 0);
  const from = Math.min(Math.max((now ?? 0) - MOST_MARKS / 2, 0), most);
  const marks: Range[] = [];
  for (let i = from; i < Math.min(from + MOST_MARKS, drawn.count); i += 1) {
    const range = i === now ? null : drawn.range(i);
    if (range !== null) {
      marks.push(range);
    }
  }
  return marks;
}

function setHighlights(marks: Range[], now: Range | null): void {
  if (typeof Highlight === "undefined") {
    return;
  }
  CSS.highlights.set("find", new Highlight(...marks));
  const current = new Highlight(...(now === null ? [] : [now]));
  current.priority = 1;
  CSS.highlights.set("find-now", current);
}

function clearHighlights(): void {
  if (typeof Highlight !== "undefined") {
    CSS.highlights.delete("find");
    CSS.highlights.delete("find-now");
  }
}

export function FindBar({
  store,
  chatId,
  rows,
  running,
  undos,
  isReady,
  list,
}: {
  store: AppStore;
  chatId: string;
  rows: Row[];
  running: boolean;
  undos: Undos;
  isReady: boolean;
  list: FindRows;
}) {
  const finding = useAppState(store, (s) => s.finding);
  const text = finding?.text ?? "";
  const opened = finding?.opened ?? 0;
  const [query, setQuery] = useState(text);
  useEffect(() => {
    const timer = window.setTimeout(() => {
      setQuery(text);
    }, COUNT_AFTER_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [text]);

  const searched = useMemo(
    () => searchedRows(rows, running, undos, list.around),
    [rows, running, undos, list.around],
  );
  const { texts, isRead } = useTexts(searched, list.draw);
  const newest = Math.max(0, ...searched.map((s) => resultSeqOf(s) ?? 0));
  const answer = useAnswer(store, chatId, query, newest);
  const loaded = useAppState(store, (s) => s.toolResults);
  const outsides = useAppState(store, (s) => s.outsideResults);

  const found = useMemo(() => {
    const hits = new Map(
      answer?.result?.hits.map(({ seq, count }) => [seq, count]),
    );
    return searched.map((s): Found => {
      const seq = resultSeqOf(s);
      const at = `${chatId}:${String(seq)}`;
      const result = seq === null ? undefined : loaded[at];
      const row = s.shown.kind === "row" ? s.shown.row : null;
      return {
        key: s.shown.key,
        group: s.group,
        own: query === "" ? 0 : countIn(texts.get(s.shown.key) ?? [], query),
        result:
          seq === null || query === ""
            ? 0
            : result === undefined || row?.kind !== "tool"
              ? (hits.get(seq) ?? 0)
              : countIn(resultTexts(row, result, outsides[at]), query),
      };
    });
  }, [searched, texts, answer, loaded, outsides, chatId, query]);

  const [mark, setMark] = useState<Mark | null>(null);
  const markedFor = useRef<string | null>(null);
  const latest = useRef({ found, searched, mark, query, list });
  latest.current = { found, searched, mark, query, list };
  const landing = useRef(0);
  const openedNow = useRef<Opened | null>(null);
  const centredAt = useRef(0);

  // Draws the marks and the box round the current one on the rows that are on the page now.
  const paint = useCallback(() => {
    const { list, mark: now, query: words, found: all } = latest.current;
    const scroller = list.scroller.current;
    const boxes = list.boxes.current;
    if (scroller === null || boxes === null) {
      return;
    }
    const marks: Range[] = [];
    let current: Range | null = null;
    if (words !== "") {
      for (const slot of scroller.querySelectorAll<HTMLElement>(".row-slot")) {
        const key = list.items[Number(slot.dataset.index)]?.key;
        const own = drawnFinds([slot], words);
        const inResult = drawnFinds(resultsOf(slot), words);
        const isHere = now !== null && key === now.key;
        const size = all.find((f) => f.key === key)?.own ?? 0;
        const atOwn = isHere && now.at < size ? now.at : null;
        const atResult = isHere && now.at >= size ? now.at - size : null;
        marks.push(...marksOf(own, atOwn));
        marks.push(...marksOf(inResult, atResult));
        if (isHere) {
          current =
            atOwn !== null ? own.range(atOwn) : inResult.range(atResult ?? 0);
        }
      }
    }
    setHighlights(marks, current);
    const pane = boxes.getBoundingClientRect();
    const view = scroller.getBoundingClientRect();
    const seen = (current === null ? [] : rectsOf(current)).filter(
      (rect) => rect.bottom > view.top && rect.top < view.bottom,
    );
    boxes.replaceChildren(
      ...seen.map((rect) => {
        const box = document.createElement("div");
        Object.assign(box.style, {
          left: `${String(rect.left - pane.left)}px`,
          top: `${String(rect.top - pane.top)}px`,
          width: `${String(rect.width)}px`,
          height: `${String(rect.height)}px`,
        });
        return box;
      }),
    );
  }, []);

  const closeOpened = useCallback(
    (next: Found) => {
      const was = openedNow.current;
      if (was === null || was.key === next.key) {
        return;
      }
      openedNow.current = null;
      if (was.isTouched) {
        return;
      }
      const { toolLines, toolGroups } = store.getSnapshot();
      if (was.line !== null && toolLines[chatId]?.[was.line] === true) {
        store.toggleToolLine(chatId, was.line);
      }
      for (const fold of was.folds.toReversed()) {
        if (fold.isConnected && fold.ariaExpanded === "true") {
          fold.click();
        }
      }
      if (was.group === null || toolGroups[chatId]?.[was.group] !== true) {
        return;
      }
      if (was.group === next.group) {
        openedNow.current = {
          key: next.key,
          group: was.group,
          line: null,
          folds: [],
          isTouched: false,
        };
      } else {
        store.toggleToolGroup(chatId, was.group);
      }
    },
    [store, chatId],
  );

  const open = useCallback((key: string): Opened => {
    if (openedNow.current?.key !== key) {
      openedNow.current = {
        key,
        group: null,
        line: null,
        folds: [],
        isTouched: false,
      };
    }
    return openedNow.current;
  }, []);

  // FC4: opens what holds the find, loads its text and scrolls it into the middle; the last press wins.
  const go = useCallback(
    async (to: Mark | null, by: 1 | -1) => {
      landing.current += 1;
      const mine = landing.current;
      const isOver = () => landing.current !== mine;
      setMark(to);
      latest.current.mark = to;
      const target = latest.current.found.find((f) => f.key === to?.key);
      if (to === null || target === undefined) {
        store.findGoesInto(null);
        paint();
        return;
      }
      const { list: view } = latest.current;
      view.atBottom.current = false;
      closeOpened(target);
      const { toolGroups } = store.getSnapshot();
      if (
        target.group !== null &&
        toolGroups[chatId]?.[target.group] !== true
      ) {
        open(target.key).group = target.group;
        store.toggleToolGroup(chatId, target.group);
      }
      const indexNow = () => {
        const at = latest.current.list.items.findIndex(
          (d) => d.key === target.key,
        );
        return at < 0 ? null : at;
      };
      const index = await until(indexNow, isOver);
      if (index === null || isOver()) {
        return;
      }
      const scroller = view.scroller.current;
      if (slotOf(scroller, index) == null) {
        latest.current.list.scrollTo(index);
      }
      const slot = await until(() => slotOf(scroller, index), isOver);
      if (slot === null || scroller === null || isOver()) {
        return;
      }
      const row = latest.current.searched.find(
        (s) => s.shown.key === target.key,
      )?.shown;
      const words = latest.current.query;
      const isInResult = to.at >= target.own;
      store.findGoesInto(isInResult && row?.kind === "row" ? row.row.id : null);
      const needsMore = () =>
        isInResult
          ? resultsOf(slot).length === 0
          : drawnFinds([slot], words).count < target.own;
      if (needsMore() && row?.kind === "row" && row.row.kind === "tool") {
        open(target.key).line = row.row.id;
        store.toggleToolLine(chatId, row.row.id);
      }
      for (let i = 0; i < 4 && !isInResult && needsMore(); i += 1) {
        const folds = [
          ...slot.querySelectorAll<HTMLElement>('[aria-expanded="false"]'),
        ].filter((el) => !el.hasAttribute("aria-haspopup"));
        if (row?.kind !== "row" || row.row.kind !== "tool") {
          open(target.key).folds.push(...folds);
          for (const fold of folds) {
            fold.click();
          }
        }
        await frame();
      }
      if (isInResult && row?.kind === "row" && row.row.kind === "tool") {
        const seq = row.row.resultSeq;
        const key = `${chatId}:${String(seq)}`;
        const read = () => store.getSnapshot().toolResults[key];
        if (seq !== null && read() === undefined) {
          void store.fetchToolResult(chatId, seq, isOutsideTool(row.row.name));
          await until(read, isOver, RESULT_WAIT_MS);
          await frame();
        }
      }
      if (isOver()) {
        return;
      }
      const rangeNow = () => {
        const place = slotOf(scroller, indexNow() ?? index);
        return place == null
          ? null
          : isInResult
            ? drawnFinds(resultsOf(place), words).range(to.at - target.own)
            : drawnFinds([place], words).range(to.at);
      };
      const range = await until(rangeNow, isOver, 200);
      if (isOver()) {
        return;
      }
      if (range === null) {
        const size = sizeOf(
          latest.current.found.find((f) => f.key === to.key) ?? target,
        );
        const next = stepFrom(
          latest.current.found,
          { key: to.key, at: by === 1 ? size - 1 : 0 },
          by,
        );
        if (next !== null && next.key !== to.key) {
          void go(next, by);
        }
        return;
      }
      // The rows above get their real heights once they are drawn, so it is centred until it stays.
      for (let i = 0; i < 6 && !isOver(); i += 1) {
        const now = rangeNow();
        if (now === null) {
          break;
        }
        const before = scroller.scrollTop;
        centredAt.current = performance.now();
        centre(now, scroller);
        await frame();
        if (i > 0 && Math.abs(scroller.scrollTop - before) < 1) {
          break;
        }
      }
      paint();
    },
    [store, chatId, paint, closeOpened, open],
  );

  // FC4, R6: the nearest find above the end of what is on screen, else the last one; after a search result, the one in its message.
  const seq = finding?.seq ?? null;
  const total = totalOf(found);
  useEffect(() => {
    const wanted = `${query}\n${String(seq)}`;
    if (query === "" || !isRead || !isReady || markedFor.current === wanted) {
      return;
    }
    const inMessage = seq === null ? null : rowAt(searched, seq);
    if (inMessage !== null) {
      markedFor.current = wanted;
      const row = found.find((f) => f.key === inMessage);
      if (row !== undefined && sizeOf(row) > 0) {
        void go({ key: inMessage, at: 0 }, 1);
      } else {
        const at = list.items.findIndex((d) => d.key === inMessage);
        list.atBottom.current = false;
        list.scrollTo(at);
        void go(null, 1);
        list.scrollTo(at);
      }
      return;
    }
    if (total === 0) {
      return;
    }
    markedFor.current = wanted;
    void go(startOf(found, list, query), -1);
  }, [query, seq, isRead, isReady, total, found, searched, list, go]);
  useEffect(() => {
    if (query === "" || total === 0) {
      markedFor.current = null;
      setMark(null);
    }
  }, [query, total]);

  useLayoutEffect(() => {
    paint();
  }, [paint, query, found, mark]);

  // The marks follow every change of the rows, and the box every scroll.
  useEffect(() => {
    const scroller = latest.current.list.scroller.current;
    if (scroller === null) {
      return undefined;
    }
    let due = 0;
    const later = () => {
      cancelAnimationFrame(due);
      due = requestAnimationFrame(paint);
    };
    const onScroll = (e: Event) => {
      const isOwn = performance.now() - centredAt.current < 300;
      if (e.target !== scroller && !isOwn) {
        touch(e);
      }
      later();
    };
    const touch = (e: Event) => {
      const was = openedNow.current;
      const slot =
        e.target instanceof Element
          ? e.target.closest<HTMLElement>(".row-slot")
          : null;
      const key =
        latest.current.list.items[Number(slot?.dataset.index ?? -1)]?.key;
      if (was !== null && key === was.key) {
        was.isTouched = true;
      }
    };
    const watch = new MutationObserver(later);
    watch.observe(scroller, {
      childList: true,
      subtree: true,
      characterData: true,
      attributeFilter: ["style", "class"],
    });
    scroller.addEventListener("scroll", onScroll, { capture: true });
    scroller.addEventListener("pointerdown", touch);
    scroller.addEventListener("keydown", touch);
    window.addEventListener("resize", later);
    return () => {
      cancelAnimationFrame(due);
      watch.disconnect();
      scroller.removeEventListener("scroll", onScroll, { capture: true });
      scroller.removeEventListener("pointerdown", touch);
      scroller.removeEventListener("keydown", touch);
      window.removeEventListener("resize", later);
    };
  }, [paint]);

  const box = useRef<HTMLInputElement>(null);
  const back = useRef<HTMLElement | null>(null);
  useLayoutEffect(() => {
    if (document.activeElement !== box.current) {
      back.current =
        document.activeElement instanceof HTMLElement &&
        document.activeElement !== document.body
          ? document.activeElement
          : null;
    }
    box.current?.focus();
    box.current?.select();
  }, [opened]);
  // R5: the view stays where it is, and follows the answer again only if it did before.
  useEffect(() => {
    const { atBottom } = latest.current.list;
    const wasAtBottom = atBottom.current;
    return () => {
      landing.current += 1;
      clearHighlights();
      atBottom.current = wasAtBottom;
    };
  }, []);

  const step = useCallback(
    (by: 1 | -1) => {
      const { found: all, mark: now } = latest.current;
      void go(stepFrom(all, now, by), by);
    },
    [go],
  );
  const close = useCallback(() => {
    const had = box.current?.parentElement?.contains(document.activeElement);
    const to = back.current;
    store.closeFind();
    if (had === true) {
      queueMicrotask(() => {
        (to?.isConnected === true ? to : fallbackFocus())?.focus();
      });
    }
  }, [store]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.isComposing || keysStandDown()) {
        return;
      }
      const key = appKeyOf(e);
      if (e.key === "Escape") {
        // The message box's own lists close first.
        if (
          e.target instanceof HTMLTextAreaElement &&
          e.target.hasAttribute("aria-controls")
        ) {
          return;
        }
        e.preventDefault();
        e.stopImmediatePropagation();
        if (!e.repeat) {
          close();
        }
      } else if (key === "findNext" || key === "findPrevious") {
        e.preventDefault();
        step(key === "findNext" ? 1 : -1);
      }
    };
    window.addEventListener("keydown", onKey, { capture: true });
    return () => {
      window.removeEventListener("keydown", onKey, { capture: true });
    };
  }, [close, step]);

  const more = answer !== null && (answer.result === null || answer.result.cut);
  return (
    <div className="find-bar" role="search" aria-label={FIND_COPY.label}>
      <TextBox
        className="find-text"
        ref={box}
        value={text}
        maxLength={MOST_QUERY}
        aria-label={FIND_COPY.label}
        onChange={(e) => {
          store.setFind(e.target.value);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.nativeEvent.isComposing) {
            e.preventDefault();
            step(e.shiftKey ? -1 : 1);
          }
        }}
      />
      <span className="find-count" role="status">
        {query !== "" && countCopy(numberOf(found, mark), total, more)}
      </span>
      <Button
        className="find-step"
        aria-label={FIND_COPY.previous}
        title={FIND_COPY.previous}
        onClick={() => {
          step(-1);
        }}
      >
        <Icon name="arrow-up" />
      </Button>
      <Button
        className="find-step"
        aria-label={FIND_COPY.next}
        title={FIND_COPY.next}
        onClick={() => {
          step(1);
        }}
      >
        <Icon name="arrow-down" />
      </Button>
      <Button
        kind="ghost"
        className="find-close"
        aria-label={FIND_COPY.close}
        title={FIND_COPY.close}
        onClick={close}
      >
        <Icon name="x" />
      </Button>
    </div>
  );
}

function startOf(
  found: readonly Found[],
  list: FindRows,
  query: string,
): Mark | null {
  const scroller = list.scroller.current;
  const end = scroller?.getBoundingClientRect().bottom ?? 0;
  const slots = [
    ...(scroller?.querySelectorAll<HTMLElement>(".row-slot") ?? []),
  ].filter((slot) => slot.getBoundingClientRect().top < end);
  const last = Math.max(-1, ...slots.map((slot) => Number(slot.dataset.index)));
  const lastKey = list.items[last]?.key;
  const from = found.findIndex((f) => f.key === lastKey);
  for (let i = from; i >= 0; i -= 1) {
    const f = found[i];
    if (f === undefined || sizeOf(f) === 0) {
      continue;
    }
    if (i !== from) {
      return { key: f.key, at: sizeOf(f) - 1 };
    }
    // A find in a closed detail is where its line is.
    const slot = slotOf(scroller, last);
    const own = drawnFinds(slot == null ? [] : [slot], query);
    const results = slot == null ? [] : resultsOf(slot);
    const inResult = drawnFinds(results, query);
    const below = (at: number) => {
      const range =
        at < f.own
          ? own.count === f.own && own.range(at)
          : results.length > 0 && inResult.range(at - f.own);
      return (
        range !== false &&
        (range === null || (rectsOf(range)[0]?.top ?? 0) >= end)
      );
    };
    let at = sizeOf(f) - 1;
    while (at >= 0 && below(at)) {
      at -= 1;
    }
    if (at >= 0) {
      return { key: f.key, at };
    }
  }
  return stepFrom(found, null, -1);
}
