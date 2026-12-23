// A list's entries (UI-3 SP1): a line with its own actions, or a small form with them under it.
import { type ReactNode, useLayoutEffect, useRef } from "react";

export function Entry({
  actions,
  under,
  children,
}: {
  actions: ReactNode;
  under?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="entry">
      <div className="entry-line">
        {children}
        {actions}
      </div>
      {under}
    </div>
  );
}

export function EntryForm({
  actions,
  children,
}: {
  actions: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="entry-form">
      {children}
      <div className="entry-actions">{actions}</div>
    </div>
  );
}

// U5: after a list row is added, moved or removed, focus goes to the first of these keys that is there and enabled.
export function useRowFocus(): [
  React.RefObject<HTMLDivElement | null>,
  (...keys: string[]) => void,
] {
  const list = useRef<HTMLDivElement>(null);
  const wanted = useRef<string[]>([]);
  useLayoutEffect(() => {
    const keys = wanted.current;
    wanted.current = [];
    for (const key of keys) {
      const el = list.current?.querySelector<HTMLElement>(
        `[data-focus="${key}"]:enabled`,
      );
      if (el != null) {
        el.focus();
        return;
      }
    }
  });
  return [
    list,
    (...keys) => {
      wanted.current = keys;
    },
  ];
}
