// U6: one polite region for the open chat's state changes and one assertive region for stops and every error the window shows.
import { useCallback, useEffect, useRef } from "react";
import { CARD_COPY, LIVE_COPY } from "../model/copy";
import { CATCH_UP_COPY, folderLineCopy } from "../model/catchUpCopy";
import { folderLine, isReplayed } from "../model/chat";
import { visitNow } from "../model/dreams";
import { memoryErrors, visitOf } from "../model/memory";
import { isWaiting } from "../model/review";
import { escapedText } from "../model/escape";
import { wordsText } from "../model/memoryCopy";
import {
  type AppState,
  type AppStore,
  type ComposerError,
  useAppState,
} from "../model/store";
import { chatTitle } from "./Chrome";

const STATE_SAYS: Record<string, string> = {
  running: LIVE_COPY.working,
  idle: LIVE_COPY.finished,
  interrupted: LIVE_COPY.resuming,
};

function say(region: HTMLDivElement | null, text: string): void {
  if (region !== null) {
    region.textContent = region.textContent === text ? `${text}\u00a0` : text;
  }
}

// "Working…" right after a line about the folder would cut it off.
const LINE_ALONE_MS = 3000;

let politeRegion: HTMLDivElement | null = null;

// UI-1 CB3: "Copied", said once in the window's one polite region.
export function announce(text: string): void {
  say(politeRegion, text);
}

interface Problem {
  text: string;
  // What tells it from the last one of the same place.
  mark: string | number;
}

// What the urgent region holds: problems that last as long as they show, or words said once (pol2 LR1 to LR3).
interface Held {
  problems: readonly string[];
  isSaid: boolean;
  isTrue: (s: AppState) => boolean;
}

const NOTHING: Held = { problems: [], isSaid: false, isTrue: () => true };

// The page, or the chat, that is on screen.
const placeOf = (s: AppState): string => {
  const { mainView } = s;
  const visit =
    mainView.kind === "memory"
      ? visitOf(s.memory)
      : mainView.kind === "dreams"
        ? visitNow(s.dreams)
        : null;
  return `${mainView.kind} ${String(visit?.key ?? s.openChatId ?? "")}`;
};

// Until the page or the chat is left, or the chat runs again.
function stopIsTrue(from: AppState, id: string): (s: AppState) => boolean {
  const place = placeOf(from);
  return (s) =>
    placeOf(s) === place && s.views[s.openChatId ?? ""]?.stopId === id;
}

// Until the page is left; what a command answered goes with its line.
function saidIsTrue(from: AppState, text: string): (s: AppState) => boolean {
  const place = placeOf(from);
  const chat = from.openChatId ?? "";
  const refusal = from.dreams.refusals[chat];
  const isRefusal =
    from.mainView.kind === "chat" &&
    refusal !== undefined &&
    wordsText(refusal.words) === text;
  return (s) =>
    placeOf(s) === place && (!isRefusal || s.dreams.refusals[chat] === refusal);
}

function composerSays(s: AppState, chat: string, e: ComposerError): string {
  if (!e.isAway) {
    return e.text;
  }
  const title = escapedText(chatTitle(s.sidebar[chat]?.info), true);
  return e.kind === "send"
    ? `${title}: ${CARD_COPY.unsent}. ${e.text}`
    : `${title}: ${e.text}`;
}

function problemsOf(s: AppState): Map<string, Problem> {
  const all = new Map<string, Problem>();
  const add = (key: string, text: string | null | undefined) => {
    if (text !== null && text !== undefined) {
      all.set(key, { text, mark: text });
    }
  };
  add("banner", s.banner);
  for (const [chat, e] of Object.entries(s.composerErrors)) {
    all.set(`composer:${chat}`, { text: composerSays(s, chat, e), mark: e.n });
  }
  for (const [chat, text] of Object.entries(s.taskErrors)) {
    add(`task:${chat}`, text);
  }
  for (const [ask, a] of Object.entries(s.answers)) {
    add(`answer:${ask}`, a.error);
  }
  for (const [card, a] of Object.entries(s.gateAnswers)) {
    add(`gate:${card}`, a.error);
  }
  for (const [plan, a] of Object.entries(s.planAnswers)) {
    add(`plan:${plan}`, a.error);
  }
  for (const [card, a] of Object.entries(s.reviewAnswers)) {
    add(`review:${card}`, a.error);
  }
  for (const [ask, u] of Object.entries(s.undos)) {
    add(`undo:${ask}`, u.error);
  }
  for (const [project, a] of Object.entries(s.rulesAck)) {
    add(`rules:${project}`, a.error);
  }
  for (const [project, a] of Object.entries(s.configAcks)) {
    add(`config:${project}`, a.error);
  }
  for (const [project, f] of Object.entries(s.configForms)) {
    add(`settings:${project}`, f.error?.text);
    add(`settingsLoad:${project}`, f.loadError);
  }
  for (const [project, f] of Object.entries(s.rulesForms)) {
    add(`rulesList:${project}`, f.error?.text);
  }
  for (const [project, c] of Object.entries(s.onboardingCalls)) {
    add(`onboarding:${project}`, c.error);
  }
  add("draftForm", s.onboardingForm?.error?.text);
  for (const [key, text] of memoryErrors(s.memory)) {
    add(`memory:${key}`, text);
  }
  return all;
}

export function Announcer({ store }: { store: AppStore }) {
  const open = useAppState(store, (s) => s.openChatId);
  const state = useAppState(store, (s) =>
    s.openChatId === null
      ? null
      : (s.sidebar[s.openChatId]?.info.state ?? null),
  );
  const waiting = useAppState(store, (s) => {
    const info =
      s.openChatId === null ? undefined : s.sidebar[s.openChatId]?.info;
    return info !== undefined && isWaiting(info);
  });
  // Catch-up A2, A7: the look and the newest line about the folder.
  const folder = useAppState(store, (s) =>
    s.openChatId === null ? "" : (s.sidebar[s.openChatId]?.info.folder ?? ""),
  );
  const checking = useAppState(
    store,
    (s) =>
      s.openChatId !== null && s.workspaces[s.openChatId]?.catchingUp === true,
  );
  const replayed = useAppState(store, (s) =>
    isReplayed(s.openChatId === null ? undefined : s.views[s.openChatId]),
  );
  const line = useAppState(store, (s) =>
    folderLine(s.openChatId === null ? undefined : s.views[s.openChatId]),
  );
  const stop = useAppState(store, (s) => {
    const rows =
      s.openChatId === null ? [] : (s.views[s.openChatId]?.rows ?? []);
    const last = rows[rows.length - 1];
    return last?.kind === "stop" ? last : null;
  });
  const polite = useRef<HTMLDivElement>(null);
  const assertive = useRef<HTMLDivElement>(null);
  const held = useRef(NOTHING);
  const now = {
    open,
    state,
    waiting,
    stop: stop?.id ?? null,
    checking,
    replayed,
    line: line?.id ?? null,
  };
  const seen = useRef(now);
  const lineSaid = useRef(-Infinity);

  useEffect(() => {
    politeRegion = polite.current;
    return () => {
      politeRegion = null;
    };
  }, []);

  useEffect(() => {
    const prev = seen.current;
    seen.current = now;
    if (prev.open !== open || open === null) {
      return;
    }
    if (stop !== null && stop.id !== prev.stop) {
      say(assertive.current, stop.message);
      held.current = {
        problems: [],
        isSaid: false,
        isTrue: stopIsTrue(store.getSnapshot(), stop.id),
      };
    } else if (waiting && !prev.waiting) {
      say(polite.current, CARD_COPY.waiting);
    } else if (line !== null && prev.replayed && line.id !== prev.line) {
      const text = folderLineCopy(line, folder);
      if (text !== null) {
        lineSaid.current = performance.now();
        say(polite.current, text);
      }
    } else if (checking && !prev.checking) {
      say(polite.current, CATCH_UP_COPY.checking(folder));
    } else if (state !== prev.state && state !== null) {
      const text = STATE_SAYS[state];
      const early =
        state === "running" &&
        performance.now() - lineSaid.current < LINE_ALONE_MS;
      if (text !== undefined && !early) {
        say(polite.current, text);
      }
    }
  });

  const empty = useCallback(() => {
    if (assertive.current !== null) {
      assertive.current.textContent = "";
    }
    held.current = NOTHING;
  }, []);

  const sayOnce = useCallback(
    ({ text, atOnce }: { text: string; atOnce: boolean }) => {
      const { problems, isSaid } = held.current;
      if (!atOnce) {
        if (isSaid && problems.length === 0) {
          empty();
        }
        say(polite.current, text);
        return;
      }
      // The same words as the problem that holds the region: it goes with the problem.
      const isSame =
        assertive.current?.textContent.replace(/\u00a0$/, "") === text;
      say(assertive.current, text);
      held.current = {
        problems: isSame ? problems : [],
        isSaid: true,
        isTrue: saidIsTrue(store.getSnapshot(), text),
      };
    },
    [store, empty],
  );

  // M5 KB5: what the Memory page has to say, once each.
  const said = useAppState(store, (s) => s.memory.said);
  useEffect(() => {
    if (said !== null) {
      sayOnce(said);
    }
  }, [said, sayOnce]);

  // V2.5 D10b RU2: what the dream screens have to say, once each.
  const dreamSaid = useAppState(store, (s) => s.dreams.said);
  useEffect(() => {
    if (dreamSaid !== null) {
      sayOnce(dreamSaid);
    }
  }, [dreamSaid, sayOnce]);

  useEffect(() => {
    let shown = problemsOf(store.getSnapshot());
    return store.subscribe(() => {
      const s = store.getSnapshot();
      const now = problemsOf(s);
      const { problems, isTrue } = held.current;
      if (!isTrue(s) || problems.some((key) => !now.has(key))) {
        empty();
      }
      const fresh = [...now].filter(
        ([key, { mark }]) => shown.get(key)?.mark !== mark,
      );
      if (fresh.length > 0) {
        say(assertive.current, fresh.map(([, { text }]) => text).join(" "));
        held.current = { ...NOTHING, problems: fresh.map(([key]) => key) };
      }
      shown = now;
    });
  }, [store, empty]);

  return (
    <>
      <div ref={polite} className="sr-only" role="status" aria-live="polite" />
      <div
        ref={assertive}
        className="sr-only"
        role="alert"
        aria-live="assertive"
      />
    </>
  );
}
