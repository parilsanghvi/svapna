// The Dreams page: the question, what needs the user, what runs now, the nights, whether it helps, and the settings (V2.5 D10b DP1).
import { DREAM_COPY, type DreamKey, tell } from "../../model/dreamCopy";
import type { DreamRunEntry } from "../../generated/DreamRunEntry";
import { needLines, nightCopy } from "../../model/dreamNote";
import { type DreamVisit, needsYes } from "../../model/dreams";
import { type AppStore, useAppState } from "../../model/store";
import { timeCopy } from "../../model/times";
import { Button } from "../parts/Button";
import { Icon } from "../parts/Icon";
import { Consent } from "./Consent";
import { DreamSettings } from "./DreamSettings";
import { Helping } from "./Helping";
import { DreamNow, NowLine, stateFault } from "./Now";
import { Act, Failed, Lines, Loading } from "./parts";

const COUNTS = [
  ["DP1.learned", "learned"],
  ["DP1.checking", "checking"],
  ["DP1.needsYou", "needsYou"],
  ["DP1.gone", "gone"],
] as const;

function runLine({ end, note, counts, stopped }: DreamRunEntry): string {
  const parts = COUNTS.flatMap(([key, name]) => {
    const n = counts?.[name] ?? 0;
    return n === 0
      ? []
      : [tell(n === 1 && key === "DP1.needsYou" ? `${key}.one` : key, n)];
  });
  const line =
    end === "empty"
      ? DREAM_COPY["DP1.noChats"]
      : end === "cancelled"
        ? DREAM_COPY["DP1.dropped"]
        : !note || parts.length === 0
          ? DREAM_COPY["DP1.nothing"]
          : parts.join(", ");
  return stopped === true ? `${line} · ${DREAM_COPY["DP1.stopped"]}` : line;
}

// DP1: two runs of one day are told apart by their time.
function dayCopies(runs: readonly DreamRunEntry[]): string[] {
  const days = runs.map(({ at }) => nightCopy(at));
  return days.map((day, i) => {
    const at = runs[i]?.at;
    return at === undefined || days.filter((d) => d === day).length === 1
      ? day
      : `${day}, ${timeCopy(new Date(at))}`;
  });
}

function Nights({ store }: { store: AppStore }) {
  const runs = useAppState(store, (s) => s.dreams.runs);
  const fault = useAppState(store, (s) => s.dreams.runsFault);
  const days = dayCopies(runs?.entries ?? []);
  return (
    <section>
      <h2>{DREAM_COPY["DP1.nights"]}</h2>
      {fault !== null ? (
        <Failed
          store={store}
          onAgain={() => {
            store.dreaming.readRuns();
          }}
        />
      ) : (
        runs === null && <Loading />
      )}
      {runs !== null && (
        <ul className="memory-plain dream-rows">
          {runs.entries.map((entry, i) => {
            const { run, at } = entry;
            const from = `night:${run}`;
            return (
              <li key={run}>
                <Button
                  kind="ghost"
                  className="dream-row"
                  data-from={from}
                  onClick={() => {
                    store.dreaming.open({ kind: "night", run, at }, from);
                  }}
                >
                  <span className="dream-day">{days[i]}</span>{" "}
                  <span className="dream-text">{runLine(entry)}</span>
                  <Icon name="chevron-right" />
                </Button>
              </li>
            );
          })}
        </ul>
      )}
      {runs !== null && runs.left > 0 && (
        <Act
          store={store}
          onClick={() => {
            store.dreaming.moreRuns();
          }}
        >
          {DREAM_COPY["RU3.more"]}
        </Act>
      )}
    </section>
  );
}

function Needs({ store }: { store: AppStore }) {
  const needs = useAppState(store, (s) => s.dreams.notes?.value.needsYou);
  const fault = useAppState(store, (s) => s.dreams.notesFault);
  if (fault === null && (needs === undefined || needs.length === 0)) {
    return null;
  }
  return (
    <section>
      <h2>{DREAM_COPY["DP1.needs"]}</h2>
      {fault !== null && (
        <Failed
          store={store}
          onAgain={() => {
            store.dreaming.readNotes();
          }}
        />
      )}
      {needs !== undefined && (
        <Lines
          lines={needLines(needs)}
          onGo={(target, line) => {
            store.dreaming.go(target, line.key);
          }}
        />
      )}
    </section>
  );
}

const WHAT: readonly DreamKey[] = ["DP5.what.1", "DP5.what.2", "DP5.what.3"];

function What() {
  return (
    <ul className="memory-plain memory-dots">
      {WHAT.map((key) => (
        <li key={key}>{DREAM_COPY[key]}</li>
      ))}
    </ul>
  );
}

export function DreamsHome({
  store,
  visit,
}: {
  store: AppStore;
  visit: DreamVisit;
}) {
  const d = useAppState(store, (s) => s.dreams);
  const { settings, settingsFault, runs, status, nowSaid, stop } = d;
  // CS1: nothing to press until it is known whether the question comes on top.
  if (settings === null && settingsFault === null) {
    return <Loading />;
  }
  const isBroken = stateFault(d) !== null;
  const isAsked = settings !== null && needsYes(settings);
  const isOn = status?.state === "running" || status?.state === "paused";
  const isFirst = !isBroken && runs?.entries.length === 0 && !isOn;
  const isPlain =
    isFirst &&
    !isAsked &&
    nowSaid === null &&
    stop === "none" &&
    status?.state === "idle";
  return (
    <>
      {isAsked && <Consent store={store} settings={settings} isPage />}
      {!isBroken && <Needs store={store} />}
      {isPlain ? (
        <section>
          <What />
          <div className="memory-bar">
            <DreamNow store={store} isPrimary />
          </div>
        </section>
      ) : (
        <section>
          <h2>{DREAM_COPY["DP4.title"]}</h2>
          <NowLine store={store} />
          {isFirst && <What />}
        </section>
      )}
      {!isBroken && runs?.entries.length !== 0 && <Nights store={store} />}
      <Helping store={store} isOpen={visit.helps} />
      <DreamSettings store={store} />
    </>
  );
}
