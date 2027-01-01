// What a dream knows of a memory, on that memory's own page and in the list (V2.5 D10b MP1, MP3).
import { useEffect, useState } from "react";
import type { DreamMoment } from "../../generated/DreamMoment";
import type { MemoryNode } from "../../generated/MemoryNode";
import type { MemoryScope } from "../../generated/MemoryScope";
import {
  DREAM_COPY,
  type DreamKey,
  counted,
  tell,
} from "../../model/dreamCopy";
import { wireDay } from "../../model/dreamNote";
import { marksKey, scopeOf } from "../../model/dreams";
import type { MemoryPage, Mark as MarkOf } from "../../model/memory";
import { wordsText } from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { type Go, MemoryLinkButton, Title } from "../memory/Bits";
import { StopList } from "../parts/StopList";
import { ChatLink, FoldHead, Mark } from "./parts";

// MP2: a dream may be wrong only about what it wrote, and an index says nothing of its own.
export const isDreamt = ({ author, kind }: MemoryNode): boolean =>
  author !== "user" && kind !== "index";

const CONFIDENCE: Readonly<Record<string, DreamKey>> = {
  high: "MP1.high",
  medium: "MP1.medium",
  low: "MP1.low",
};

const NOT_LIVE = ["probation", "regression"];

const projectOf = (scope: MemoryScope): string | null =>
  scope.kind === "user" ? null : scope.projectId;

const signed = (points: number): string =>
  points > 0
    ? `+${String(points)}`
    : points < 0
      ? `\u2212${String(-points)}`
      : "0";

export function useWatchedMarks(store: AppStore, scope: MemoryScope): void {
  const projectId = projectOf(scope);
  useEffect(() => store.dreaming.watchMarks(projectId), [store, projectId]);
}

const useMarks = (store: AppStore, scope: MemoryScope) =>
  useAppState(store, (s) => s.dreams.marks[marksKey(projectOf(scope))]);

function Moment({ store, one }: { store: AppStore; one: DreamMoment }) {
  const { why, day, points, chat } = one;
  const key = `MP1.why.${why}`;
  const isKnown = useAppState(
    store,
    (s) => chat !== undefined && chat in s.sidebar,
  );
  return (
    <li>
      <span className="dream-day">{wireDay(day)}</span>
      <span className="dream-text">
        {why === "set"
          ? tell("MP1.why.set", wireDay(day))
          : key in DREAM_COPY && DREAM_COPY[key as DreamKey]}
        {isKnown && chat !== undefined && (
          <>
            {" · "}
            <ChatLink
              store={store}
              chat={chat}
              about={`${wireDay(day)}, ${signed(points)}`}
            />
          </>
        )}
      </span>
      <span className="dream-points-n">
        {why === "set" ? String(points) : signed(points)}
      </span>
    </li>
  );
}

export function Score({ store, node }: { store: AppStore; node: MemoryNode }) {
  const { id, scope } = node;
  const [isOpen, setOpen] = useState(false);
  useEffect(() => store.dreaming.watchScore(id), [store, id]);
  const read = useAppState(store, (s) => s.dreams.scores[id]);
  useWatchedMarks(store, scope);
  const marks = useMarks(store, scope);
  if (read === undefined) {
    return null;
  }
  const { score, confidence, state, lastUsed, history, left } = read;
  if (state !== null && NOT_LIVE.includes(state)) {
    return (
      <section>
        <p>{DREAM_COPY["MP1.notLive"]}</p>
      </section>
    );
  }
  const isWeak = marks?.notWorking.some((m) => m.id === id) === true;
  const own: [boolean, DreamKey][] = [
    [isWeak, "MP3.notWorking"],
    [state === "deletion", "MP3.fading"],
    [state === "stale", "MP3.stale"],
  ];
  const sure = confidence === null ? undefined : CONFIDENCE[confidence];
  if (score === null && !own.some(([isOn]) => isOn)) {
    return null;
  }
  return (
    <section>
      {score !== null && <h2>{tell("MP1.score", Number(score.toFixed(2)))}</h2>}
      <div className="memory-marks">
        {own.map(
          ([isOn, key]) =>
            isOn && (
              <Mark key={key} isStale>
                {DREAM_COPY[key]}
              </Mark>
            ),
        )}
        {score !== null && (
          <>
            {sure !== undefined && <Mark>{DREAM_COPY[sure]}</Mark>}
            <Mark>
              {lastUsed === null
                ? DREAM_COPY["MP1.neverUsed"]
                : tell("MP1.lastUsed", wireDay(lastUsed))}
            </Mark>
          </>
        )}
      </div>
      {isWeak && <p>{DREAM_COPY["MP3.notWorking.why"]}</p>}
      {score !== null && (
        <FoldHead
          isOpen={isOpen}
          onToggle={() => {
            setOpen(!isOpen);
          }}
        >
          {DREAM_COPY["MP1.whyButton"]}
        </FoldHead>
      )}
      {score !== null &&
        isOpen &&
        (history.length === 0 ? (
          <p className="memory-note">{DREAM_COPY["MP1.noHistory"]}</p>
        ) : (
          <>
            <ul className="memory-plain dream-score">
              {history.map((one, i) => (
                <Moment key={i} store={store} one={one} />
              ))}
            </ul>
            {left > 0 && (
              <p className="memory-note">
                {wordsText(counted("MP1.more", left))}
              </p>
            )}
          </>
        ))}
    </section>
  );
}

// MP3: what a row of the list says beside its own marks.
export function useRowMarks(
  store: AppStore,
  scope: MemoryScope,
): (row: { id: string; scope: MemoryScope }) => MarkOf[] {
  const marks = useMarks(store, scope);
  return ({ id, scope: own }) => {
    const word = projectOf(own) ?? "user";
    const has = (list: readonly { id: string; scope: string }[] = []) =>
      list.some((m) => m.id === id && m.scope === word);
    return [
      ...(has(marks?.notWorking)
        ? [{ stale: true, text: DREAM_COPY["MP3.notWorking"] }]
        : []),
      ...(has(marks?.fading)
        ? [{ stale: true, text: DREAM_COPY["MP3.fading"] }]
        : []),
    ];
  };
}

// MP3: they aren't in the tree, so they stand under a heading of their own.
export function StaleList({
  store,
  scope,
  go,
}: {
  store: AppStore;
  scope: MemoryScope;
  go: Go;
}) {
  const marks = useMarks(store, scope);
  const { stale = [], left = 0 } = marks ?? {};
  const own = stale.filter(
    (one) => scope.kind === "project" || one.scope === "user",
  );
  return (
    <>
      {left > 0 && (
        <p className="memory-note">{wordsText(counted("MP3.more", left))}</p>
      )}
      {own.length > 0 && (
        <section>
          <h2>{DREAM_COPY["MP3.staleTitle"]}</h2>
          <StopList className="memory-plain">
            {own.map(({ id, scope: word, title }) => {
              const from = `stale:${word}:${id}`;
              const page: MemoryPage = { kind: "memory", id };
              return (
                <li key={from}>
                  <MemoryLinkButton
                    from={from}
                    onClick={() => {
                      go(scopeOf(word), page, from, title);
                    }}
                  >
                    {title === null ? (
                      DREAM_COPY["NT2.untitled"]
                    ) : (
                      <Title text={title} />
                    )}
                  </MemoryLinkButton>
                </li>
              );
            })}
          </StopList>
        </section>
      )}
    </>
  );
}
