// The sidebar beside the chat, or slid over it in a narrow window (UI-1 SB1 to SB3, UI-3 NL1 to NL3).
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { isNarrow } from "../model/narrow";
import { fallbackFocus, sidebarPlace } from "./Cards";
import { slideIn } from "./parts/motion";

function narrowNow(): boolean {
  const text = parseFloat(getComputedStyle(document.documentElement).fontSize);
  return isNarrow(window.innerWidth, text > 0 ? text : 14);
}

// The hidden mark's size is one rem, so a change of text size is seen without a resize.
function useNarrow(): [boolean, React.RefObject<HTMLDivElement | null>] {
  const [narrow, setNarrow] = useState(narrowNow);
  const mark = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const look = () => {
      setNarrow(narrowNow());
    };
    window.addEventListener("resize", look);
    const watch =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(look);
    if (mark.current !== null) {
      watch?.observe(mark.current);
    }
    return () => {
      window.removeEventListener("resize", look);
      watch?.disconnect();
    };
  }, []);
  return [narrow, mark];
}

function heading(): HTMLElement | null {
  return document.querySelector<HTMLElement>(".main h1[tabindex]");
}

function composerOrHeading(): HTMLElement | null {
  return document.querySelector<HTMLElement>(".composer textarea") ?? heading();
}

function active(): HTMLElement | null {
  const el = document.activeElement;
  return el instanceof HTMLElement && el !== document.body ? el : null;
}

export interface SidebarFrame {
  shown: boolean;
  over: boolean;
  narrow: boolean;
  mark: React.RefObject<HTMLDivElement | null>;
  layer: React.RefObject<HTMLDivElement | null>;
  nav: (el: HTMLElement) => () => void;
  toggle: () => void;
  close: () => void;
  chosen: () => void;
}

export function useSidebarFrame(view: string): SidebarFrame {
  const [narrow, mark] = useNarrow();
  const [hidden, setHidden] = useState(false);
  const [openOver, setOpenOver] = useState<string | null>(null);
  const over = narrow && openOver === view;
  const shown = narrow ? over : !hidden;
  const layer = useRef<HTMLDivElement>(null);
  const opener = useRef<HTMLElement | null>(null);
  const why = useRef<"closed" | "chosen" | null>(null);
  const focusLost = useRef(false);
  const before = useRef({ over, shown, narrow });

  const nav = useRef((el: HTMLElement) => () => {
    focusLost.current = el.contains(document.activeElement);
  }).current;

  useLayoutEffect(() => {
    const was = before.current;
    before.current = { over, shown, narrow };
    const lost = focusLost.current;
    focusLost.current = false;
    if (openOver !== null && !over) {
      setOpenOver(null);
    }
    if (over && !was.over) {
      const name = document.querySelector<HTMLElement>(".sidebar .name-box");
      (name ?? sidebarPlace())?.focus();
      slideIn(document.querySelector(".sidebar"));
    } else if (was.over && !over && narrow) {
      const back = opener.current;
      if (why.current === null) {
        heading()?.focus();
      } else if (why.current === "closed" && back?.isConnected === true) {
        back.focus();
      } else {
        (fallbackFocus() ?? heading())?.focus();
      }
    } else if (was.shown && !shown && lost) {
      composerOrHeading()?.focus();
    }
    why.current = null;
  }, [over, shown, narrow, openOver]);

  const toggle = () => {
    if (!narrow) {
      setHidden(!hidden);
    } else if (over) {
      why.current = "closed";
      setOpenOver(null);
    } else {
      opener.current = active();
      setOpenOver(view);
    }
  };
  const leave = (reason: "closed" | "chosen") => () => {
    if (over) {
      why.current = reason;
      setOpenOver(null);
    }
  };
  const close = leave("closed");
  const latest = useRef(close);
  latest.current = close;

  // NL2: Esc closes the topmost thing only, a dialog or a menu before the sidebar.
  useEffect(() => {
    if (!over) {
      return undefined;
    }
    const onKey = (e: KeyboardEvent) => {
      if (
        e.key !== "Escape" ||
        e.isComposing ||
        document.querySelector(
          'dialog[open], [role="menu"], .chat-rename:focus-within',
        ) !== null
      ) {
        return;
      }
      e.stopImmediatePropagation();
      if (!e.repeat) {
        latest.current();
      }
    };
    window.addEventListener("keydown", onKey, { capture: true });
    return () => {
      window.removeEventListener("keydown", onKey, { capture: true });
    };
  }, [over]);

  // The rest of a double click that opened or closed the sidebar, or of a held key, never lands on what lies there now.
  useEffect(() => {
    let wasOver = false;
    let pressed: EventTarget | null = null;
    const onMouse = (e: MouseEvent) => {
      if (e.detail <= 1) {
        wasOver = before.current.over;
      } else if (before.current.over !== wasOver) {
        e.preventDefault();
        e.stopPropagation();
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (!e.repeat) {
        pressed = e.target;
      } else if ((e.key === "Enter" || e.key === " ") && e.target !== pressed) {
        e.preventDefault();
        e.stopPropagation();
      }
    };
    window.addEventListener("mousedown", onMouse, { capture: true });
    window.addEventListener("click", onMouse, { capture: true });
    window.addEventListener("keydown", onKey, { capture: true });
    return () => {
      window.removeEventListener("mousedown", onMouse, { capture: true });
      window.removeEventListener("click", onMouse, { capture: true });
      window.removeEventListener("keydown", onKey, { capture: true });
    };
  }, []);

  return {
    shown,
    over,
    narrow,
    mark,
    layer,
    nav,
    toggle,
    close,
    chosen: leave("chosen"),
  };
}
