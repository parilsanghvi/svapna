// A long list with one Tab stop: Tab enters and leaves it, the arrow keys move through its rows and their buttons (b2 TB).
import {
  type KeyboardEvent,
  type ReactNode,
  type RefObject,
  useLayoutEffect,
  useRef,
} from "react";
import { STOP_LIST_COPY } from "../../model/copy";

const CONTROLS = "button, a[href], input";
// What keeps Tab stops of its own inside a row.
const APART = '[role="menu"], [data-own-stops]';

const lists = new Set<() => void>();
const heirs = new WeakMap<Element, () => HTMLElement | null>();

function controlsOf(box: HTMLElement | undefined): HTMLElement[] {
  return [...(box?.querySelectorAll<HTMLElement>(CONTROLS) ?? [])].filter(
    (el) => el.closest(APART) === null && !el.matches(":disabled"),
  );
}

// TB5: what takes the focus when this control's row is gone.
export function heirOf(gone: Element | null): HTMLElement | null {
  for (const look of lists) {
    look();
  }
  for (let at = gone; at !== null; at = at.parentElement) {
    const heir = heirs.get(at);
    if (heir !== undefined) {
      return heir();
    }
  }
  return null;
}

export function StopList({
  list,
  rows = ":scope > li",
  home = [],
  empty,
  className,
  children,
}: {
  list?: RefObject<HTMLUListElement | null>;
  rows?: string;
  home?: readonly string[];
  empty?: () => HTMLElement | null;
  className?: string;
  children: ReactNode;
}) {
  const own = useRef<HTMLUListElement>(null);
  const ref = list ?? own;
  const latest = useRef({ rows, home, empty });
  latest.current = { rows, home, empty };
  const order = useRef<HTMLElement[]>([]);
  const held = useRef<{ el: HTMLElement; box: HTMLElement } | null>(null);
  const used = useRef<HTMLElement | null>(null);

  const look = useRef(() => {
    const ul = ref.current;
    if (ul === null) {
      return;
    }
    const was = order.current;
    const boxes = [...ul.querySelectorAll<HTMLElement>(latest.current.rows)];
    order.current = boxes;
    was.forEach((box, at) => {
      if (!box.isConnected && !heirs.has(box)) {
        heirs.set(box, () => {
          const next =
            was.slice(at + 1).find((b) => b.isConnected) ??
            was.slice(0, at).findLast((b) => b.isConnected);
          return controlsOf(next)[0] ?? latest.current.empty?.() ?? null;
        });
      }
    });
    if (held.current !== null && document.activeElement === document.body) {
      const { el, box } = held.current;
      (el.isConnected && !el.matches(":disabled")
        ? el
        : box.isConnected
          ? controlsOf(box)[0]
          : heirs.get(box)?.()
      )?.focus();
    }
    const active = document.activeElement;
    const mains = boxes.map((box) => controlsOf(box)[0]);
    const stop =
      held.current !== null &&
      active instanceof HTMLElement &&
      ul.contains(active) &&
      active.matches(CONTROLS) &&
      active.closest(APART) === null &&
      !active.matches(":disabled")
        ? active
        : (latest.current.home
            .map((place) => ul.querySelector<HTMLElement>(place))
            .find((el) => el !== null) ??
          (used.current !== null && ul.contains(used.current)
            ? controlsOf(used.current)[0]
            : undefined) ??
          mains.find((el) => el !== undefined));
    for (const el of ul.querySelectorAll<HTMLElement>(CONTROLS)) {
      const tab = el === stop ? 0 : -1;
      if (
        el.closest(APART) === null &&
        (tab === -1) !== (el.getAttribute("tabindex") === "-1")
      ) {
        el.tabIndex = tab;
      }
    }
  }).current;

  useLayoutEffect(() => {
    const ul = ref.current;
    if (ul === null) {
      return undefined;
    }
    look();
    lists.add(look);
    const watch = new MutationObserver(look);
    watch.observe(ul, {
      childList: true,
      subtree: true,
      attributeFilter: ["class", "disabled"],
    });
    const onDown = (e: MouseEvent) => {
      if (e.target instanceof Node && !ul.contains(e.target)) {
        held.current = null;
      }
    };
    window.addEventListener("mousedown", onDown, { capture: true });
    return () => {
      lists.delete(look);
      watch.disconnect();
      window.removeEventListener("mousedown", onDown, { capture: true });
    };
  }, [ref, look]);

  const onKeyDown = (e: KeyboardEvent<HTMLUListElement>) => {
    if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) {
      return;
    }
    const el = e.target;
    const boxes = order.current;
    const row = boxes.findIndex((b) => b.contains(el as Node));
    const controls = controlsOf(boxes[row]);
    const at = controls.findIndex((c) => c === el);
    if (at < 0 || controls[at]?.matches("input") === true) {
      return;
    }
    const expanded = at === 0 ? controls[0]?.getAttribute("aria-expanded") : "";
    const main = (i: number) => controlsOf(boxes[i])[0];
    let to: HTMLElement | undefined;
    switch (e.key) {
      case "ArrowDown":
        to = main(row + 1);
        break;
      case "ArrowUp":
        to = main(row - 1);
        break;
      case "Home":
        to = main(0);
        break;
      case "End":
        to = main(boxes.length - 1);
        break;
      case "ArrowRight":
        if (expanded === "false") {
          controls[0]?.click();
        } else {
          to = controls[at + 1];
        }
        break;
      case "ArrowLeft":
        if (expanded === "true") {
          controls[0]?.click();
        } else {
          to = controls[at - 1];
        }
        break;
      default:
        return;
    }
    e.preventDefault();
    to?.focus();
  };

  return (
    <ul
      ref={ref}
      className={className}
      aria-description={STOP_LIST_COPY}
      onKeyDown={onKeyDown}
      onFocus={(e) => {
        const isIn = (b: HTMLElement) => b.contains(e.target);
        // The focus can come before the observer has told of new rows.
        if (!order.current.some(isIn)) {
          look();
        }
        const box = order.current.find(isIn);
        if (box !== undefined && e.target.closest('[role="menu"]') === null) {
          held.current = { el: e.target, box };
          used.current = box;
          look();
        }
      }}
      onBlur={(e) => {
        const to = e.relatedTarget;
        if (to !== null && !e.currentTarget.contains(to)) {
          held.current = null;
        }
        if (held.current === null) {
          look();
        }
      }}
    >
      {children}
    </ul>
  );
}
