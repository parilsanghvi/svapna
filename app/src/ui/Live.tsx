// U6: one polite region for the open chat's state changes and one assertive region for errors.
import { useEffect, useRef } from "react";
import { CARD_COPY, LIVE_COPY } from "../model/copy";
import { type AppStore, useAppState } from "../model/store";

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

export function Announcer({ store }: { store: AppStore }) {
  const open = useAppState(store, (s) => s.openChatId);
  const state = useAppState(store, (s) =>
    s.openChatId === null
      ? null
      : (s.sidebar[s.openChatId]?.info.state ?? null),
  );
  const waiting = useAppState(store, (s) =>
    s.openChatId === null
      ? false
      : s.sidebar[s.openChatId]?.info.pendingAsk === true,
  );
  const stop = useAppState(store, (s) => {
    const rows =
      s.openChatId === null ? [] : (s.views[s.openChatId]?.rows ?? []);
    const last = rows[rows.length - 1];
    return last?.kind === "stop" ? last : null;
  });
  const banner = useAppState(store, (s) => s.banner);
  const polite = useRef<HTMLDivElement>(null);
  const assertive = useRef<HTMLDivElement>(null);
  const seen = useRef({ open, state, waiting, stop: stop?.id ?? null });

  useEffect(() => {
    const prev = seen.current;
    seen.current = { open, state, waiting, stop: stop?.id ?? null };
    if (prev.open !== open || open === null) {
      return;
    }
    if (stop !== null && stop.id !== prev.stop) {
      say(assertive.current, stop.message);
    } else if (waiting && !prev.waiting) {
      say(polite.current, CARD_COPY.waiting);
    } else if (state !== prev.state && state !== null) {
      const text = STATE_SAYS[state];
      if (text !== undefined) {
        say(polite.current, text);
      }
    }
  }, [open, state, waiting, stop]);

  useEffect(() => {
    if (banner !== null) {
      say(assertive.current, banner);
    }
  }, [banner]);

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
