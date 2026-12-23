// UI-3 IC3: a card or notice in the open chat fades in once, when it arrives live; never by replay, scrolling or a change of chat.
import { type RefObject, useLayoutEffect, useRef } from "react";
import { type ChatView, type Row, isReplayed } from "../model/chat";
import type { DisplayRow } from "../model/fold";
import { type AppStore, useAppState } from "../model/store";
import { fadeIn } from "./parts/motion";

const ARRIVES: readonly Row["kind"][] = [
  "ask",
  "gateCard",
  "reviewCard",
  "note",
  "stop",
];

// Rows are drawn a frame or so after they arrive; one still not drawn by then is out of sight.
const DRAWN_WITHIN_MS = 100;

// The same text from one moment to the next means everything new in between came live.
export function useLiveSpan(store: AppStore, chatId: string): string | null {
  return useAppState(store, (s) => {
    const view = s.views[chatId];
    return s.connection === "connected" &&
      isReplayed(view) &&
      !view.resubscribing
      ? `${chatId}:${String(view.replayTo)}`
      : null;
  });
}

export function useFadeOnArrival(
  span: string | null,
  shown: boolean,
  find: () => Element | null | undefined,
): void {
  const before = useRef({ span, shown });
  useLayoutEffect(() => {
    const was = before.current;
    if (shown && !was.shown && span !== null && span === was.span) {
      fadeIn(find());
    }
    before.current = { span, shown };
  });
}

export function useFadeArrivedRows(
  span: string | null,
  view: ChatView | undefined,
  items: readonly DisplayRow[],
  list: RefObject<HTMLElement | null>,
): void {
  const before = useRef({ span, view });
  const waiting = useRef(new Map<string, number>());
  useLayoutEffect(() => {
    const was = before.current;
    before.current = { span, view };
    if (span === null || span !== was.span) {
      waiting.current.clear();
      return;
    }
    const now = performance.now();
    if (view !== was.view) {
      const rows = view?.rows ?? [];
      for (let i = rows.length - 1; i >= 0; i -= 1) {
        const row = rows[i];
        if (row === undefined || was.view?.index[row.id] !== undefined) {
          break;
        }
        if (
          ARRIVES.includes(row.kind) &&
          document.visibilityState !== "hidden"
        ) {
          waiting.current.set(row.id, now);
        }
      }
    }
    for (const [id, at] of waiting.current) {
      const index = items.findIndex((d) => d.kind === "row" && d.row.id === id);
      const slot = list.current?.querySelector(
        `[data-index="${String(index)}"]`,
      );
      if (slot != null) {
        fadeIn(slot);
      }
      if (slot != null || now - at > DRAWN_WITHIN_MS) {
        waiting.current.delete(id);
      }
    }
  });
}
