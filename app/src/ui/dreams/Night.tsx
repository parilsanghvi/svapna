// One night: its note in full, and what it looked at (V2.5 D10b DP2).
import type { DreamLearning } from "../../generated/DreamLearning";
import { DREAM_COPY, counted, say, tell } from "../../model/dreamCopy";
import { outcomeWords } from "../../model/dreamLearning";
import {
  costWords,
  learningPage,
  nightCopy,
  wholeNote,
} from "../../model/dreamNote";
import type { DreamVisit } from "../../model/dreams";
import { type AppStore, useAppState } from "../../model/store";
import { Sentence } from "../memory/Bits";
import { Button } from "../parts/Button";
import { Icon } from "../parts/Icon";
import { Act, Failed, Lines, Loading, Mark, Scope, kindLabel } from "./parts";

function Row({
  store,
  run,
  one,
}: {
  store: AppStore;
  run: string;
  one: DreamLearning;
}) {
  const { id, title, kind, scope, sources } = one;
  const from = `learning:${id}`;
  return (
    <li>
      <Button
        kind="ghost"
        className="dream-row"
        data-from={from}
        onClick={() => {
          store.dreaming.open(learningPage(id, run, { title }), from);
        }}
      >
        <span className="dream-text">
          {title === null ? (
            DREAM_COPY["NT2.untitled"]
          ) : (
            <Sentence words={[{ title }]} />
          )}{" "}
          <span className="memory-marks">
            <Mark>
              <Sentence words={outcomeWords(one)} />
            </Mark>
            <Mark>{kindLabel(kind)}</Mark>
            <Mark>
              <Scope store={store} scope={scope} />
            </Mark>
            <Mark>
              <Sentence words={counted("DP2.sources", sources.length)} />
            </Mark>
          </span>
        </span>
        <Icon name="chevron-right" />
      </Button>
    </li>
  );
}

export function Night({
  store,
  visit,
}: {
  store: AppStore;
  visit: DreamVisit;
}) {
  const undo = useAppState(store, (s) => s.dreams.undo);
  const said = useAppState(store, (s) => s.dreams.undoSaid);
  const { key, page, night, fault } = visit;
  const failed = fault !== null && fault !== "gone" && (
    <Failed
      store={store}
      onAgain={() => {
        if (page.kind === "night") {
          store.dreaming.readNight(key, page.run);
        }
      }}
    />
  );
  if (fault === "gone") {
    return <p>{DREAM_COPY["DP2.gone"]}</p>;
  }
  if (night === null) {
    return failed || <Loading />;
  }
  const { run, at, note, learnings, trimmed, left } = night;
  const lines = note === undefined ? [] : wholeNote(note);
  const cost = costWords(note?.cost ?? []);
  return (
    <>
      {failed}
      {said !== null && <p className="memory-note">{DREAM_COPY[said]}</p>}
      <section>
        {lines.length === 0 ? (
          <p>{DREAM_COPY["DP2.nothing"]}</p>
        ) : (
          <Lines
            lines={lines.map((line) =>
              line.isNeed || line.action?.target.to === "usage"
                ? line
                : { ...line, action: null },
            )}
            onGo={(target, line) => {
              store.dreaming.go(target, line.key);
            }}
          />
        )}
        {cost.map((words, i) => (
          <p key={i} className="memory-note">
            <Sentence words={words} />
          </p>
        ))}
        {undo?.run === run && (
          <div className="memory-bar">
            <Act
              store={store}
              onClick={() => {
                store.dreaming.askUndo();
              }}
            >
              <Sentence words={say("NT4.undo", nightCopy(at))} />
            </Act>
          </div>
        )}
      </section>
      {trimmed ? (
        <p className="memory-note">{DREAM_COPY["DP2.trimmed"]}</p>
      ) : (
        learnings.length > 0 && (
          <section>
            <h2>{DREAM_COPY["DP2.learnings"]}</h2>
            <p className="memory-note">{DREAM_COPY["DP3.byModel"]}</p>
            <ul className="memory-plain dream-rows">
              {learnings.map((one) => (
                <Row key={one.id} store={store} run={run} one={one} />
              ))}
            </ul>
            {left > 0 && (
              <p className="memory-note">{tell("NT4.more", left)}</p>
            )}
          </section>
        )
      )}
    </>
  );
}
