// The dream pages: the way back, the heading, and which of them is open (V2.5 D10b DP).
import {
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
} from "react";
import { DREAM_COPY, say } from "../../model/dreamCopy";
import { nightCopy } from "../../model/dreamNote";
import { type DreamVisit, visitNow } from "../../model/dreams";
import { PAGE_COPY, type Words, wordsText } from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { covered } from "../Cards";
import { Sentence } from "../memory/Bits";
import { DeleteDialog } from "../memory/DeleteDialog";
import { TYPING, isPlainEsc, useFocusKept } from "../memory/keep";
import { Button } from "../parts/Button";
import { showWholeOnTab } from "../parts/Field";
import { Compare } from "./Compare";
import { DreamsHome } from "./Home";
import { LearningBody, LearningFacts, learningTitle } from "./Learning";
import { Night } from "./Night";
import { useAsked } from "./parts";
import { EndMark, SeenParts } from "./seen";

function titleOf(visit: DreamVisit): Words {
  const { page, night } = visit;
  switch (page.kind) {
    case "dreams":
      return [DREAM_COPY["NT7.entry"]];
    case "night":
      return say("DP2.title", nightCopy(night?.at ?? page.at));
    case "learning":
      return learningTitle(visit, page);
    case "compare":
      return [DREAM_COPY["NT2.compare"]];
  }
}

function Page({ store, visit }: { store: AppStore; visit: DreamVisit }) {
  const page = useRef<HTMLElement>(null);
  const outer = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const { page: at, learning } = visit;
  const words = titleOf(visit);
  const spoken = wordsText(words);

  // RU2: Back puts the scroll and the focus where they were.
  const arrival = useRef({ ...visit, isDone: visit.from === null });
  useLayoutEffect(() => {
    const { from, scroll, isDone } = arrival.current;
    if (isDone) {
      if (from === null) {
        heading.current?.focus();
        arrival.current.from = "";
      }
      return;
    }
    for (const el of [outer.current, body.current]) {
      if (el !== null && scroll > 0) {
        el.scrollTop = scroll;
      }
    }
    const opener = [
      ...(page.current?.querySelectorAll<HTMLElement>("[data-from]") ?? []),
    ].find((el) => el.dataset.from === from);
    arrival.current.isDone = true;
    arrival.current.from = "";
    (opener ?? heading.current)?.focus({ preventScroll: true });
  });

  const scrolled = useCallback(
    () => Math.max(outer.current?.scrollTop ?? 0, body.current?.scrollTop ?? 0),
    [],
  );
  useLayoutEffect(() => store.dreaming.onScreen(scrolled), [store, scrolled]);

  const isLoaded = isRead(visit);
  useEffect(() => {
    if (isLoaded) {
      store.dreaming.sayHeading(spoken);
    }
  }, [store, isLoaded, spoken]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = document.activeElement;
      if (
        !isPlainEsc(e) ||
        covered() ||
        (el instanceof HTMLElement && el.matches(TYPING))
      ) {
        return;
      }
      e.preventDefault();
      e.stopImmediatePropagation();
      store.dreaming.back();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [store]);

  useAsked(store, { heading });
  const deleting = useAppState(store, (s) => s.memory.dialog);
  const kept = useFocusKept(heading, true);
  return (
    <section className="settings memory dreams" ref={page} {...kept}>
      <div className="page-top">
        <div className="page-strip">
          <div className="settings-head-inner">
            <div className="memory-back-row">
              <Button
                kind="ghost"
                className="back flush"
                onClick={() => {
                  store.dreaming.back();
                }}
              >
                {PAGE_COPY.back}
              </Button>
            </div>
          </div>
        </div>
      </div>
      <SeenParts store={store} visit={visit}>
        <div ref={outer} className="settings-scroll" onKeyUp={showWholeOnTab}>
          <header className="settings-head">
            <div className="settings-head-inner">
              <div className="memory-title">
                <h1 ref={heading} tabIndex={-1}>
                  <Sentence words={words} />
                  {learning?.title != null && (
                    <EndMark part={`title:${learning.title}`} />
                  )}
                </h1>
                {at.kind === "learning" && learning !== null && (
                  <LearningFacts
                    store={store}
                    visit={visit}
                    learning={learning}
                  />
                )}
              </div>
            </div>
          </header>
          <div ref={body} className="settings-body">
            <div className="settings-inner">{bodyOf(store, visit)}</div>
          </div>
        </div>
      </SeenParts>
      {deleting?.kind === "delete" && (
        <DeleteDialog store={store} dialog={deleting} scrolled={scrolled} />
      )}
    </section>
  );
}

function bodyOf(store: AppStore, visit: DreamVisit): ReactNode {
  const { page } = visit;
  switch (page.kind) {
    case "dreams":
      return <DreamsHome store={store} visit={visit} />;
    case "night":
      return <Night store={store} visit={visit} />;
    case "learning":
      return <LearningBody store={store} visit={visit} page={page} />;
    case "compare":
      return <Compare store={store} visit={visit} copies={page.copies} />;
  }
}

function isRead({ page, night, learning, nodes, fault }: DreamVisit): boolean {
  switch (page.kind) {
    case "dreams":
      return true;
    case "night":
      return night !== null || fault !== null;
    case "learning":
      return learning !== null || fault !== null;
    case "compare":
      return page.copies.every(({ id }) => id in nodes) || fault !== null;
  }
}

export function DreamsPage({ store }: { store: AppStore }) {
  const visit = useAppState(store, (s) => visitNow(s.dreams));
  return visit === null ? null : (
    <Page key={visit.key} store={store} visit={visit} />
  );
}
