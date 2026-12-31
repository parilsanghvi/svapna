// The one menu, for a chat's row and the composer's mode: arrow keys, Esc and Tab, and focus back to what opened it (UI-1 LY5).
import {
  type FocusEvent,
  type ReactNode,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useRef,
} from "react";
import { Icon } from "./Icon";
import { fadeIn } from "./motion";

export interface MenuItem {
  id: string;
  label: ReactNode;
  hint?: string | undefined;
  checked?: boolean;
  disabled?: boolean;
  apart?: boolean;
  about?: string | undefined;
  onChoose: () => void;
}

const MOVES: Partial<Record<string, (at: number, last: number) => number>> = {
  ArrowDown: (at, last) => Math.min(at + 1, last),
  ArrowUp: (at) => Math.max(at - 1, 0),
  Home: () => 0,
  End: (_, last) => last,
};

interface MenuKeys {
  menu: RefObject<HTMLDivElement | null>;
  back: () => void;
  onBlur: (e: FocusEvent<HTMLDivElement>) => void;
}

// What every menu does with keys, focus and clicks; `page` names the list shown, and `onUp` leads out of an inner one.
export function useMenu({
  opener,
  onClose,
  page = "",
  onUp = null,
}: {
  opener: () => HTMLElement | null;
  onClose: () => void;
  page?: string;
  onUp?: (() => void) | null;
}): MenuKeys {
  const menu = useRef<HTMLDivElement>(null);
  const latest = useRef({ opener, onClose, onUp });
  latest.current = { opener, onClose, onUp };
  const back = () => {
    latest.current.onClose();
    latest.current.opener()?.focus();
  };
  useLayoutEffect(() => {
    fadeIn(menu.current);
  }, []);
  useLayoutEffect(() => {
    const el = menu.current;
    (
      el?.querySelector<HTMLElement>("[data-came-from]:enabled") ??
      el?.querySelector<HTMLElement>('[aria-checked="true"]:enabled') ??
      el?.querySelector<HTMLElement>("button:enabled") ??
      el
    )?.focus();
  }, [page]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.isComposing) {
        return;
      }
      if (e.key === "Escape" || e.key === "Tab") {
        e.preventDefault();
        e.stopImmediatePropagation();
        if (e.key === "Escape" && latest.current.onUp !== null) {
          latest.current.onUp();
        } else {
          back();
        }
        return;
      }
      const move = MOVES[e.key];
      if (move === undefined || e.ctrlKey || e.altKey || e.metaKey) {
        return;
      }
      e.preventDefault();
      e.stopImmediatePropagation();
      const enabled = [
        ...(menu.current?.querySelectorAll<HTMLElement>("button:enabled") ??
          []),
      ];
      const at = enabled.findIndex((el) => el === document.activeElement);
      enabled[move(at, enabled.length - 1)]?.focus();
    };
    const onDown = (e: MouseEvent) => {
      const from = latest.current.opener();
      if (
        e.target instanceof Node &&
        (menu.current?.contains(e.target) === true ||
          from?.contains(e.target) === true)
      ) {
        return;
      }
      latest.current.onClose();
      // The browser moves focus after mousedown, so only a click on something that takes none gives it back.
      window.setTimeout(() => {
        const active = document.activeElement;
        if (active === null || active === document.body) {
          from?.focus();
        }
      }, 0);
    };
    window.addEventListener("keydown", onKey, { capture: true });
    window.addEventListener("mousedown", onDown);
    return () => {
      window.removeEventListener("keydown", onKey, { capture: true });
      window.removeEventListener("mousedown", onDown);
    };
  }, []);
  const onBlur = (e: FocusEvent<HTMLDivElement>) => {
    const to = e.relatedTarget;
    if (
      to !== null &&
      !e.currentTarget.contains(to) &&
      opener()?.contains(to) !== true
    ) {
      onClose();
    }
  };
  return { menu, back, onBlur };
}

export function Menu({
  label,
  items,
  className,
  opener,
  onClose,
}: {
  label: string;
  items: MenuItem[];
  className?: string;
  opener: () => HTMLElement | null;
  onClose: () => void;
}) {
  const { menu, back, onBlur } = useMenu({ opener, onClose });
  return (
    <div
      ref={menu}
      className={className === undefined ? "menu" : `menu ${className}`}
      role="menu"
      aria-label={label}
      tabIndex={-1}
      onBlur={onBlur}
    >
      {items.map((item) => (
        <button
          key={item.id}
          type="button"
          role={item.checked === undefined ? "menuitem" : "menuitemradio"}
          aria-checked={item.checked}
          tabIndex={-1}
          disabled={item.disabled}
          className={item.apart === true ? "apart" : undefined}
          aria-describedby={item.about}
          onClick={() => {
            back();
            item.onChoose();
          }}
        >
          {item.checked === true && <Icon name="check" />}
          {item.label}
          {item.hint !== undefined && (
            <span className="menu-hint">{item.hint}</span>
          )}
        </button>
      ))}
    </div>
  );
}
