// What a dream does now, or why none runs and the way out of that (V2.5 D10b DP4, RU3).
import { useEffect } from "react";
import type { DreamSettingsResult } from "../../generated/DreamSettingsResult";
import type { ProviderId } from "../../generated/ProviderId";
import type { DreamStatus } from "../../generated/DreamStatus";
import { DREAM_COPY, type DreamKey, say } from "../../model/dreamCopy";
import {
  type DreamFault,
  type DreamsState,
  type NowSaid,
  mayDream,
  newProviders,
  providersNamed,
} from "../../model/dreams";
import { limitWords } from "../../model/dreamNote";
import { type Words, wordsText } from "../../model/memoryCopy";
import { type AppState, type AppStore, useAppState } from "../../model/store";
import { timeCopy } from "../../model/times";
import { Sentence } from "../memory/Bits";
import { Button } from "../parts/Button";
import { FaultWords } from "./Noted";
import { Act, Failed, Loading } from "./parts";

export type StateFault = Extract<DreamFault, { kind: "state" }>;

type Way = "now" | "chat" | "memory" | "limit" | "dailyLimit";

interface Why {
  words: Words;
  way: Way | null;
}

const both = (...keys: DreamKey[]): Words =>
  keys.flatMap((key, i) => [...(i === 0 ? [] : [" "]), ...say(key)]);

// The first read of the page that says that dream files can't be used.
export function stateFault(d: DreamsState): StateFault | null {
  const { nowSaid, statusFault, notesFault, runsFault } = d;
  return (
    [statusFault, notesFault, runsFault, nowSaid?.fault ?? null].find(
      (fault): fault is StateFault => fault?.kind === "state",
    ) ?? null
  );
}

function noYesWords(s: DreamSettingsResult): Words {
  return s.enabled === true
    ? say("RU3.provider", providersNamed(newProviders(s)))
    : say("RU3.off");
}

function whyNone(
  why: string | undefined,
  s: DreamSettingsResult | null,
  next: string | undefined,
  memory: string | undefined,
  { provider, size }: Pick<NowSaid, "provider" | "size"> = {},
): Why {
  const byDay = s?.keepAwake === false;
  switch (why) {
    case undefined:
    case "idle":
      return {
        words: byDay ? both("RU3.idle", "RU3.idle.byDay") : say("RU3.idle"),
        way: "now",
      };
    case "input":
      return {
        words: byDay ? both("RU3.input", "RU3.input.byDay") : say("RU3.input"),
        way: "now",
      };
    case "task":
      return { words: say("RU3.task"), way: "chat" };
    case "battery":
      return { words: say("RU3.battery"), way: "now" };
    case "memory":
    case "memoryHeld":
    case "memoryUnavailable":
      return {
        words: say(
          why === "memoryUnavailable" ||
            (why === "memory" && memory === "unavailable")
            ? "RU3.memoryUnavailable"
            : "RU3.memoryHeld",
        ),
        way: "memory",
      };
    case "retry":
      return {
        words:
          next === undefined
            ? say("RU3.retry.soon")
            : say("RU3.retry", timeCopy(new Date(next))),
        way: "now",
      };
    case "notAnswered":
    case "off":
      return { words: say("RU3.off"), way: null };
    case "provider":
    case "providerNotAgreed":
      return {
        words: say(
          "RU3.provider",
          providersNamed(s === null ? [] : newProviders(s)),
        ),
        way: null,
      };
    case "notReady":
      return { words: say("RU3.notReady"), way: null };
    case "purge":
    case "purgeWaiting":
      return { words: say("RU3.purge"), way: null };
    case "capUsed":
      return { words: say("RU3.capUsed"), way: "limit" };
    case "dailyLimit":
    case "limitUnreadable":
    case "limitTooSmall":
      return provider === undefined
        ? { words: say("RU3.other"), way: null }
        : {
            words: limitWords(`RU3.${why}`, provider, size),
            way: "dailyLimit",
          };
    case "alreadyRunning":
      return { words: say("RU3.alreadyRunning"), way: null };
    case "busy":
      return { words: say("RU3.busy"), way: "now" };
    case "failed":
      return { words: say("RU3.failed"), way: "now" };
    default:
      return { words: say("RU3.other"), way: "now" };
  }
}

const stepKey = (step: string | undefined): DreamKey => {
  const key = step === "read" ? "DP4.step.reading" : `DP4.step.${step ?? ""}`;
  return key in DREAM_COPY ? (key as DreamKey) : "DP4.step.other";
};

// RU3: of several running tasks, the newest one's chat.
function busiestChat(s: AppState): string | null {
  const running = Object.values(s.sidebar)
    .map(({ info }) => info)
    .filter(({ state }) => state === "running")
    .sort((a, b) =>
      (b.lastActivityAt ?? b.createdAt).localeCompare(
        a.lastActivityAt ?? a.createdAt,
      ),
    );
  return running[0]?.chatId ?? null;
}

export function DreamNow({
  store,
  isPrimary = false,
}: {
  store: AppStore;
  isPrimary?: boolean;
}) {
  return (
    <Act
      store={store}
      kind={isPrimary ? "primary" : "secondary"}
      onClick={() => {
        void store.dreaming.dreamNow();
      }}
    >
      {DREAM_COPY["DP5.now"]}
    </Act>
  );
}

function WayOut({
  store,
  way,
  provider,
}: {
  store: AppStore;
  way: Way;
  provider: ProviderId | undefined;
}) {
  const chat = useAppState(store, busiestChat);
  switch (way) {
    case "now":
      return <DreamNow store={store} />;
    case "chat":
      return chat === null ? null : (
        <Button
          onClick={() => {
            store.openChat(chat);
          }}
        >
          {DREAM_COPY["RU3.openChat"]}
        </Button>
      );
    case "memory":
      return (
        <Button
          data-from="now"
          onClick={() => {
            store.dreaming.go(
              {
                to: "memory",
                scope: { kind: "user" },
                page: { kind: "list" },
                field: null,
              },
              "now",
            );
          }}
        >
          {DREAM_COPY["NT2.openMemory"]}
        </Button>
      );
    case "dailyLimit":
      return (
        <Button
          onClick={() => {
            store.openUsage(provider);
          }}
        >
          {DREAM_COPY["RU3.changeDailyLimit"]}
        </Button>
      );
    case "limit":
      return (
        <Button
          onClick={() => {
            store.dreaming.changeLimit();
          }}
        >
          {DREAM_COPY["RU3.changeLimit"]}
        </Button>
      );
  }
}

// RU3, RU6: the folder svapna won't use can't be mended by starting fresh.
export function DreamFiles({
  store,
  fault,
}: {
  store: AppStore;
  fault: StateFault;
}) {
  const { why } = fault;
  return (
    <div className="dream-now">
      <span className="dream-text">
        <FaultWords fault={fault} />
      </span>
      {why !== null && why !== "guardFailed" && (
        <Act
          store={store}
          onClick={() => {
            store.dreaming.askFresh(why);
          }}
        >
          {DREAM_COPY["RU3.fresh"]}
        </Act>
      )}
      <Button
        onClick={() => {
          store.openLog();
        }}
      >
        {DREAM_COPY["RU3.openLog"]}
      </Button>
    </div>
  );
}

function Tokens({ status }: { status: DreamStatus }) {
  return (
    <span className="memory-note">
      <Sentence words={say("DP4.tokens", status.tokens, status.cap)} />
    </span>
  );
}

function Running({
  store,
  status,
  why,
}: {
  store: AppStore;
  status: DreamStatus;
  why: Why;
}) {
  const stop = useAppState(store, (s) => s.dreams.stop);
  const said = useAppState(store, (s) => s.dreams.nowSaid?.why);
  const isStopping = stop === "stopping";
  const isWaiting = status.state === "waiting";
  return (
    <div className="dream-now">
      <span className="dream-text">
        {isStopping ? (
          DREAM_COPY["DP4.stopping"]
        ) : isWaiting ? (
          <Sentence words={why.words} />
        ) : status.state === "paused" ? (
          <>
            {DREAM_COPY["DP4.paused"]} <Sentence words={why.words} />
          </>
        ) : (
          DREAM_COPY[stepKey(status.step)]
        )}
        {said === "busy" && (
          <span className="memory-danger"> {DREAM_COPY["RU3.busy"]}</span>
        )}
        {!isWaiting && <Tokens status={status} />}
      </span>
      {why.way !== null &&
        !isStopping &&
        status.state !== "running" &&
        !(status.state === "paused" && why.way === "now") && (
          <WayOut store={store} way={why.way} provider={status.provider} />
        )}
      <Act
        store={store}
        off={isStopping}
        onClick={() => {
          void store.dreaming.stop();
        }}
      >
        {DREAM_COPY["DP4.stop"]}
      </Act>
    </div>
  );
}

// What stands under "Now", one reason at a time.
export function NowLine({ store }: { store: AppStore }) {
  const d = useAppState(store, (s) => s.dreams);
  const memory = useAppState(store, (s) => s.memory.status?.state);
  const { settings, status, statusFault, nowSaid, stop } = d;
  const isNoYes = settings !== null && !mayDream(settings);
  const said =
    nowSaid?.fault === null
      ? whyNone(nowSaid.why, settings, undefined, memory, nowSaid)
      : null;
  const spoken = said === null ? null : wordsText(said.words);

  useEffect(() => {
    if (spoken !== null) {
      store.dreaming.sayAnswer(spoken);
    }
  }, [store, spoken]);

  const fault = stateFault(d);
  if (fault !== null) {
    return <DreamFiles store={store} fault={fault} />;
  }
  // b6 D5c: with an unreadable config.toml the yes can't be read either, so the limit is named first.
  if (isNoYes && nowSaid?.why !== "limitUnreadable") {
    return (
      <div className="dream-now">
        <span className="dream-text">
          <Sentence words={noYesWords(settings)} />
        </span>
      </div>
    );
  }
  const live = said === null || status?.state !== "waiting" ? status : null;
  if (live !== null && live.state !== "idle") {
    return (
      <Running
        store={store}
        status={live}
        why={whyNone(live.why ?? "other", settings, live.next, memory, live)}
      />
    );
  }
  if (said === null && status === null) {
    return statusFault === null ? (
      <Loading />
    ) : (
      <Failed
        store={store}
        onAgain={() => {
          store.dreaming.readStatus();
        }}
      />
    );
  }
  const { words, way } = said ?? whyNone("idle", settings, undefined, memory);
  return (
    <div className="dream-now">
      <span className="dream-text">
        {said === null && (stop === "stopped" || stop === "nothing") && (
          <>
            {
              DREAM_COPY[
                stop === "stopped" ? "DP4.stopped" : "DP4.stopped.nothing"
              ]
            }{" "}
          </>
        )}
        <Sentence words={words} />
      </span>
      {way !== null && (
        <WayOut store={store} way={way} provider={nowSaid?.provider} />
      )}
      {status?.state === "waiting" && (
        <Act
          store={store}
          onClick={() => {
            void store.dreaming.stop();
          }}
        >
          {DREAM_COPY["DP4.stop"]}
        </Act>
      )}
    </div>
  );
}
