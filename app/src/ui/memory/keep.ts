// Keeping the focus on a page whose content is read again (M5 KB2, KB4; V2.5 D10b RU2).
import { useLayoutEffect, useRef } from "react";

export const TYPING = 'textarea, input:not([type="checkbox"], [type="radio"])';

export const isPlainEsc = (e: KeyboardEvent): boolean =>
  e.key === "Escape" &&
  !e.repeat &&
  !e.isComposing &&
  !e.ctrlKey &&
  !e.altKey &&
  !e.shiftKey &&
  !e.metaKey;

const isOut = (el: Element) => !el.isConnected || el.matches(":disabled");

interface Last {
  el: Element;
  list: Element | null;
  row: number;
}

const childrenOf = (list: Element | null): Element[] => [
  ...(list?.children ?? []),
];

// What a re-read or a dropped connection took the focus from, unless the user had already left it; `byRow` tries the row that took its place first.
export function useFocusKept(
  heading: React.RefObject<HTMLElement | null>,
  byRow = false,
) {
  const last = useRef<Last | null>(null);
  useLayoutEffect(() => {
    const was = last.current;
    const at = document.activeElement;
    if (
      was !== null &&
      isOut(was.el) &&
      (at === document.body || at === was.el)
    ) {
      last.current = null;
      const rows = was.list?.isConnected === true ? childrenOf(was.list) : [];
      const next = rows[Math.min(was.row, rows.length - 1)];
      const button = next?.querySelector<HTMLElement>(
        "button:not(:disabled), input:not(:disabled)",
      );
      (button ?? heading.current)?.focus({ preventScroll: true });
    }
  });
  return {
    onFocus: (e: React.FocusEvent) => {
      const li = byRow ? e.target.closest("li") : null;
      const list = li?.parentElement ?? null;
      last.current = {
        el: e.target,
        list,
        row: li === null ? -1 : childrenOf(list).indexOf(li),
      };
    },
    onBlur: (e: React.FocusEvent) => {
      const el = e.target;
      queueMicrotask(() => {
        if (last.current?.el === el && !isOut(el)) {
          last.current = null;
        }
      });
    },
  };
}
