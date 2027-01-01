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
function useMenu({
  opener,
  onClose,
  page = "",
  onUp = null,
  giveFocus = () => {
    opener()?.focus();
  },
}: {
  opener: () => HTMLElement | null;
  onClose: () => void;
  page?: string;
  onUp?: (() => void) | null;
  giveFocus?: () => void;
}): MenuKeys {
  const menu = useRef<HTMLDivElement>(null);
  const latest = useRef({ opener, onClose, onUp, giveFocus });
  latest.current = { opener, onClose, onUp, giveFocus };
  const back = () => {
    latest.current.onClose();
    latest.current.giveFocus();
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
      if (e.key === "Escape" || (e.key === "Tab" && !e.ctrlKey)) {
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
          latest.current.giveFocus();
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

// A menu of several groups, and of lists that open in its place; `children` gets what closes it and gives the focus back.
export function GroupedMenu({
  label,
  className,
  page,
  opener,
  onUp,
  giveFocus,
  onClose,
  children,
}: {
  label: string;
  className: string;
  page: string;
  opener: () => HTMLElement | null;
  onUp: (() => void) | null;
  onClose: () => void;
  giveFocus: () => void;
  children: (back: () => void) => ReactNode;
}) {
  const { menu, back, onBlur } = useMenu({
    opener,
    onClose,
    page,
    onUp,
    giveFocus,
  });
  return (
    <div
      ref={menu}
      className={`menu ${className}`}
      role="menu"
      aria-label={label}
      tabIndex={-1}
      onBlur={onBlur}
    >
      {children(back)}
    </div>
  );
}

export function MenuGroup({
  head,
  onBack,
  backLabel,
  children,
}: {
  head: string;
  // With it the head is the way back to the menu this list opened from.
  onBack?: () => void;
  backLabel?: string;
  children: ReactNode;
}) {
  return (
    <div className="menu-group" role="group" aria-label={head}>
      {onBack === undefined ? (
        <div className="menu-head">{head}</div>
      ) : (
        <button
          type="button"
          role="menuitem"
          tabIndex={-1}
          className="menu-line menu-back"
          aria-label={backLabel}
          onClick={onBack}
        >
          <Icon name="chevron-left" />
          {head}
        </button>
      )}
      {children}
    </div>
  );
}

export function MenuNote({ children }: { children: ReactNode }) {
  return <p className="menu-note">{children}</p>;
}

export function MenuPick({
  label,
  hint,
  isOn,
  isOff,
  onPick,
}: {
  label: ReactNode;
  hint?: string | undefined;
  isOn: boolean;
  isOff: boolean;
  onPick: () => void;
}) {
  return (
    <button
      type="button"
      role="menuitemradio"
      aria-checked={isOn}
      tabIndex={-1}
      className="menu-line"
      disabled={isOff}
      onClick={onPick}
    >
      {isOn && <Icon name="check" />}
      {label}
      {hint !== undefined && <span className="menu-hint">{hint}</span>}
    </button>
  );
}

// `isFrom`: the list just left opened from here, so the focus comes back to it.
export function MenuOpens({
  label,
  hint,
  isFrom,
  onOpen,
}: {
  label: string;
  hint: ReactNode;
  isFrom: boolean;
  onOpen: () => void;
}) {
  return (
    <button
      type="button"
      role="menuitem"
      tabIndex={-1}
      className="menu-line opens"
      data-came-from={isFrom ? "" : undefined}
      onClick={onOpen}
    >
      {label}
      <Icon name="chevron-right" />
      <span className="menu-hint">{hint}</span>
    </button>
  );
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
