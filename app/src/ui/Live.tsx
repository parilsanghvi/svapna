// U6: one polite region for the open chat's state changes and one assertive region for stops and every error the window shows.
import { useEffect, useRef } from "react";
import { CARD_COPY, LIVE_COPY } from "../model/copy";
import { CATCH_UP_COPY, folderLineCopy } from "../model/catchUpCopy";
import { folderLine, isReplayed } from "../model/chat";
import { memoryErrors } from "../model/memory";
import { isWaiting } from "../model/review";
import { type AppState, type AppStore, useAppState } from "../model/store";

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

function errors(s: AppState): Map<string, string> {
  const all = new Map<string, string>();
  const add = (key: string, text: string | null | undefined) => {
    if (text !== null && text !== undefined) {
      all.set(key, text);
    }
  };
  add("banner", s.banner);
  add("composer", s.composerError);
  for (const [chat, text] of Object.entries(s.taskErrors)) {
    add(`task:${chat}`, text);
  }
  for (const [ask, a] of Object.entries(s.answers)) {
    add(`answer:${ask}`, a.error);
  }
  for (const [card, a] of Object.entries(s.gateAnswers)) {
    add(`gate:${card}`, a.error);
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

  // M5 KB5: what the Memory page has to say, once each.
  const said = useAppState(store, (s) => s.memory.said);
  useEffect(() => {
    if (said !== null) {
      say((said.atOnce ? assertive : polite).current, said.text);
    }
  }, [said]);

  // V2.5 D10b RU2: what the dream screens have to say, once each.
  const dreamSaid = useAppState(store, (s) => s.dreams.said);
  useEffect(() => {
    if (dreamSaid !== null) {
      say((dreamSaid.atOnce ? assertive : polite).current, dreamSaid.text);
    }
  }, [dreamSaid]);

  useEffect(() => {
    let shown = errors(store.getSnapshot());
    return store.subscribe(() => {
      const now = errors(store.getSnapshot());
      for (const [key, text] of now) {
        if (shown.get(key) !== text) {
          say(assertive.current, text);
        }
      }
      shown = now;
    });
  }, [store]);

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
