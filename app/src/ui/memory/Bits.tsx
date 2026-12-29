// The Memory page's small pieces: memory's words set off from svapna's, marks, links and cut lists (M5 ES9, LO3, LO5).
import {
  Fragment,
  type ReactNode,
  memo,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { MemoryScope } from "../../generated/MemoryScope";
import { capText } from "../../model/copy";
import {
  type Mark,
  type MemoryPage,
  type MemoryState,
  cutList,
  sameScope,
} from "../../model/memory";
import {
  LIST_COPY,
  OUTSIDE_COPY,
  PAGE_COPY,
  type Words,
} from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { folderName, projectPathOf } from "../Chrome";
import { Button } from "../parts/Button";

// ES3: a title in a list or a sentence, cut at 200 characters.
export function Title({ text }: { text: string }) {
  return (
    <span className="memory-name">
      <Escaped text={capText(text)} oneLine />
    </span>
  );
}

export function Path({ text }: { text: string }) {
  return (
    <code className="memory-path">
      <Escaped text={capText(text)} oneLine />
    </code>
  );
}

// ES9: svapna's own words where a title would stand.
export function StandIn({ children }: { children: ReactNode }) {
  return <span className="stand-in">{children}</span>;
}

export function Sentence({ words }: { words: Words }) {
  return words.map((w, i) => {
    if (typeof w === "string") {
      return <Fragment key={i}>{w}</Fragment>;
    }
    if ("title" in w) {
      return (
        <span key={i} className="memory-name quoted">
          {'"'}
          <Escaped text={capText(w.title)} oneLine />
          {'"'}
        </span>
      );
    }
    return "value" in w ? (
      <Path key={i} text={w.value} />
    ) : (
      <span key={i} className="esc">
        {w.mark}
      </span>
    );
  });
}

export function Marks({ marks }: { marks: readonly Mark[] }) {
  return marks.map((m) => (
    <span
      key={m.text}
      className={m.stale ? "memory-mark stale" : "memory-mark"}
    >
      {m.text}
    </span>
  ));
}

// Where a press on this page leads, and what Back puts focus on again.
export type Go = (
  scope: MemoryScope,
  page: MemoryPage,
  from: string,
  title: string | null,
) => void;

export function MemoryLinkButton({
  from,
  label,
  onClick,
  children,
}: {
  from: string;
  label?: string;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <Button
      kind="link"
      className="memory-link"
      aria-label={label}
      data-from={from}
      onClick={onClick}
    >
      {children}
    </Button>
  );
}

// LO5: Show more, with what the press reveals; what the daemon left out shows once the list is whole.
export function CutList<T>({
  items,
  cut,
  left = 0,
  count,
  leftOut = count,
  row,
  beside,
  className = "",
  focusAt = 0,
}: {
  items: readonly T[];
  cut: number;
  left?: number;
  count: (n: number) => string;
  leftOut?: (n: number) => string;
  row: (item: T, i: number) => ReactNode;
  beside?: ReactNode;
  className?: string;
  focusAt?: number;
}) {
  const [all, setAll] = useState(false);
  const list = useRef<HTMLUListElement>(null);
  const goTo = (i: number) => {
    const li = list.current?.children[i];
    if (li instanceof HTMLElement) {
      (li.querySelector<HTMLElement>("button") ?? li).focus();
    }
  };
  useLayoutEffect(() => {
    if (all) {
      goTo(cut);
    }
  }, [all, cut]);
  useLayoutEffect(() => {
    if (focusAt > 0) {
      goTo(0);
    }
  }, [focusAt]);
  const { shown, hidden, left: missing } = cutList(items, cut, all, left);
  return (
    <>
      <ul ref={list} className={`memory-plain ${className}`.trim()}>
        {shown.map((item, i) => (
          <li key={i} tabIndex={-1}>
            {row(item, i)}
          </li>
        ))}
      </ul>
      {(hidden > 0 || missing > 0 || beside !== undefined) && (
        <div className="memory-bar">
          {hidden > 0 && (
            <Button
              onClick={() => {
                setAll(true);
              }}
            >
              {OUTSIDE_COPY.showMore}
            </Button>
          )}
          {(hidden > 0 || missing > 0) && (
            <span className="memory-note">
              {hidden > 0 ? count(hidden) : leftOut(missing)}
            </span>
          )}
          {beside}
        </div>
      )}
    </>
  );
}

// PG7: a project with no chats takes its folder from what memory's own answers say.
function pathIn(m: MemoryState, projectId: string): string | null {
  const scope: MemoryScope = { kind: "project", projectId };
  for (const { data } of m.trail) {
    const known =
      data?.scopes?.scopes.find((s) => sameScope(s.scope, scope))
        ?.projectPath ??
      data?.node?.linkedFrom.find((l) => sameScope(l.from.scope, scope))?.from
        .projectPath;
    if (typeof known === "string") {
      return known;
    }
  }
  return null;
}

export function useScopePath(
  store: AppStore,
  scope: MemoryScope | null,
): string | null {
  return useAppState(store, (s) =>
    scope?.kind === "project"
      ? (projectPathOf(store, scope.projectId) ??
        pathIn(s.memory, scope.projectId))
      : null,
  );
}

// The project's folder name, or "All projects" for the user's memories.
export const ScopeName = memo(function ScopeName({
  store,
  scope,
  path = null,
}: {
  store: AppStore;
  scope: MemoryScope;
  path?: string | null;
}) {
  const known = useScopePath(store, scope) ?? path;
  if (scope.kind === "user") {
    return LIST_COPY.allProjects;
  }
  return known === null ? (
    <>
      <StandIn>{PAGE_COPY.noFolder}</StandIn> <Path text={scope.projectId} />
    </>
  ) : (
    <Escaped text={folderName(known)} oneLine />
  );
});
