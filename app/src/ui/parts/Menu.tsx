// The one menu, for a chat's row and the composer's mode: arrow keys, Esc and Tab, and focus back to what opened it (UI-1 LY5).
import { type ReactNode, useEffect, useLayoutEffect, useRef } from "react";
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
  const menu = useRef<HTMLDivElement>(null);
  const latest = useRef({ opener, onClose });
  latest.current = { opener, onClose };
  const back = () => {
    latest.current.onClose();
    latest.current.opener()?.focus();
  };
  useLayoutEffect(() => {
    const el = menu.current;
    fadeIn(el);
    (
      el?.querySelector<HTMLElement>('[aria-checked="true"]:enabled') ??
      el?.querySelector<HTMLElement>("button:enabled") ??
      el
    )?.focus();
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.isComposing) {
        return;
      }
      if (e.key === "Escape" || (e.key === "Tab" && !e.ctrlKey)) {
        e.preventDefault();
        e.stopImmediatePropagation();
        back();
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
  return (
    <div
      ref={menu}
      className={className === undefined ? "menu" : `menu ${className}`}
      role="menu"
      aria-label={label}
      tabIndex={-1}
      onBlur={(e) => {
        const to = e.relatedTarget;
        if (
          to !== null &&
          !e.currentTarget.contains(to) &&
          opener()?.contains(to) !== true
        ) {
          onClose();
        }
      }}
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
            <>
              {" "}
              <span className="menu-hint">{item.hint}</span>
            </>
          )}
        </button>
      ))}
    </div>
  );
}
