// The small pieces of the dream screens (V2.5 D10b).
import {
  type ComponentProps,
  type ReactNode,
  type RefObject,
  useEffect,
  useRef,
} from "react";
import type { MemoryKind } from "../../generated/MemoryKind";
import { capText } from "../../model/copy";
import { DREAM_COPY, type DreamKey } from "../../model/dreamCopy";
import type { DreamLine, Target } from "../../model/dreamNote";
import { type FocusOn, scopeOf } from "../../model/dreams";
import { escapedText } from "../../model/escape";
import { KIND_LABEL, type Words, wordsText } from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { chatTitle } from "../Chrome";
import { ScopeName, Sentence } from "../memory/Bits";
import { refersTo, useOffline } from "../memory/Writes";
import { Button } from "../parts/Button";
import { Icon } from "../parts/Icon";

// RU3: a button that sends; while it can't, it stays reachable and says why.
export function Act({
  store,
  off = false,
  about,
  onClick,
  ...rest
}: Omit<ComponentProps<typeof Button>, "onClick"> & {
  store: AppStore;
  off?: boolean;
  about?: string | undefined;
  onClick: () => void;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const isOff = off || !connected;
  return (
    <Button
      {...rest}
      aria-disabled={isOff}
      aria-describedby={refersTo(about, offline)}
      onClick={() => {
        if (!isOff) {
          onClick();
        }
      }}
    />
  );
}

export function Failed({
  store,
  words = DREAM_COPY["RU3.failed"],
  onAgain,
}: {
  store: AppStore;
  words?: ReactNode;
  onAgain: () => void;
}) {
  return (
    <div className="dream-now">
      <span className="dream-text">{words}</span>
      <Act store={store} onClick={onAgain}>
        {DREAM_COPY["RU3.tryAgain"]}
      </Act>
    </div>
  );
}

export function Loading() {
  return <p className="memory-note">{DREAM_COPY["RU3.loading"]}</p>;
}

// RU2: no two buttons of a view have the same name.
export function nameWith(label: DreamKey, about: string | null): string {
  const name = DREAM_COPY[label];
  return about === null
    ? name
    : `${name}: ${escapedText(capText(about), true)}`;
}

export function titleIn(words: Words): string | null {
  const titles = words.flatMap((w) =>
    typeof w === "object" && "title" in w ? [w.title] : [],
  );
  return titles.length === 0 ? null : titles.join(", ");
}

// Where a press of the user's own puts the focus, once that part is there.
export function useAsked(
  store: AppStore,
  parts: Partial<Record<FocusOn, RefObject<HTMLElement | null>>>,
): void {
  const focus = useAppState(store, (s) => s.dreams.focus);
  const refs = useRef(parts);
  useEffect(() => {
    refs.current = parts;
  });
  useEffect(() => {
    const el = focus === null ? null : refs.current[focus.on]?.current;
    if (el != null) {
      store.dreaming.focused();
      // After a closed dialog has given the focus back to what opened it.
      queueMicrotask(() => {
        el.focus();
        el.scrollIntoView({ block: "nearest" });
      });
    }
  });
}

export function Lines({
  lines,
  onGo,
}: {
  lines: readonly DreamLine[];
  onGo: (target: Target, line: DreamLine, index: number) => void;
}) {
  return (
    <ul className="memory-plain dream-lines">
      {lines.map((line, i) => (
        <li key={line.key} className="dream-line">
          <span className="dream-text">
            {line.day !== null && (
              <>
                <span className="memory-note">{line.day}</span>{" "}
              </>
            )}
            <Sentence words={line.words} />
          </span>
          {line.action !== null && (
            <Button
              kind={line.action.isQuiet ? "ghost" : "secondary"}
              aria-label={nameWith(
                line.action.label,
                titleIn(line.words) ?? wordsText(line.words),
              )}
              data-from={line.key}
              onClick={() => {
                if (line.action !== null) {
                  onGo(line.action.target, line, i);
                }
              }}
            >
              {DREAM_COPY[line.action.label]}
            </Button>
          )}
        </li>
      ))}
    </ul>
  );
}

export const kindLabel = (kind: MemoryKind): string => KIND_LABEL[kind];

export function Scope({ store, scope }: { store: AppStore; scope: string }) {
  return <ScopeName store={store} scope={scopeOf(scope)} />;
}

export function Mark({
  isStale = false,
  children,
}: {
  isStale?: boolean;
  children: ReactNode;
}) {
  return (
    <span className={isStale ? "memory-mark stale" : "memory-mark"}>
      {children}
    </span>
  );
}

// A chat that is still in the list, by its title.
// `about` tells two links to the same chat apart (RU2).
export function ChatLink({
  store,
  chat,
  about,
}: {
  store: AppStore;
  chat: string;
  about: string;
}) {
  const info = useAppState(store, (s) => s.sidebar[chat]?.info);
  return info === undefined ? null : (
    <Button
      kind="link"
      aria-label={escapedText(
        `${capText(chatTitle(info))}: ${capText(about)}`,
        true,
      )}
      onClick={() => {
        store.openChat(chat);
      }}
    >
      <Escaped text={capText(chatTitle(info))} oneLine />
    </Button>
  );
}

export function FoldHead({
  isOpen,
  onToggle,
  children,
}: {
  isOpen: boolean;
  onToggle: () => void;
  children: ReactNode;
}) {
  return (
    <Button
      kind="ghost"
      className="dream-fold flush"
      aria-expanded={isOpen}
      onClick={onToggle}
    >
      <Icon name={isOpen ? "chevron-down" : "chevron-right"} />
      <span>{children}</span>
    </Button>
  );
}
