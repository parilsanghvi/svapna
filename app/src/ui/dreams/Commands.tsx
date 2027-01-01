// The message box's own commands: the list while typing one, and why one was refused (V2.5 D10b CP1, CP2).
import { useCallback, useReducer, useRef, useState } from "react";
import type { Draft } from "../../model/draft";
import { DREAM_COPY } from "../../model/dreamCopy";
import { COMMANDS, type CommandRow, DREAM_NOW } from "../../model/dreams";
import { type AppStore, useAppState } from "../../model/store";
import { Sentence } from "../memory/Bits";
import { Button } from "../parts/Button";

export interface CommandList {
  rows: readonly CommandRow[];
  marked: number | null;
  // Whether the list took the key.
  onKey: (e: React.KeyboardEvent) => boolean;
  onDraft: () => void;
  setComposing: (on: boolean) => void;
  shut: () => void;
  // The next text keeps the list shut, as Escape does (B1 UP4).
  keepShut: () => void;
  choose: (row: CommandRow) => void;
}

const optionId = (id: string, i: number): string => `${id}-${String(i)}`;

function rowsFor(
  store: AppStore,
  draft: Draft,
  on: boolean,
): readonly CommandRow[] {
  const [only, ...more] = draft.getSegments();
  if (
    only?.kind !== "text" ||
    only.origin !== "typed" ||
    more.length > 0 ||
    !only.text.startsWith("/")
  ) {
    return [];
  }
  const now = store.actionsNow();
  return COMMANDS.filter(
    ({ name, action }) =>
      name.startsWith(only.text) &&
      (on || name !== DREAM_NOW) &&
      (action === null || now.includes(action)),
  );
}

export function useCommands(
  store: AppStore,
  draft: Draft,
  fill: (letters: string) => void,
): CommandList {
  const on = useAppState(store, (s) => s.dreams.on);
  const [marked, setMarked] = useState<number | null>(null);
  const isShut = useRef(false);
  const composing = useRef(false);
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  const found = rowsFor(store, draft, on);
  const rows = isShut.current || composing.current ? [] : found;
  const onDraft = useCallback(() => {
    if (rowsFor(store, draft, on).length === 0) {
      isShut.current = false;
    }
    setMarked(null);
  }, [store, draft, on]);
  const shut = () => {
    isShut.current = found.length > 0;
    setMarked(null);
    redraw();
  };
  const choose = (row: CommandRow) => {
    fill(row.fills);
  };
  return {
    rows,
    marked,
    onDraft,
    setComposing: (is) => {
      composing.current = is;
      redraw();
    },
    shut,
    keepShut: () => {
      isShut.current = true;
    },
    choose,
    onKey: (e) => {
      if (
        rows.length === 0 ||
        e.shiftKey ||
        e.ctrlKey ||
        e.altKey ||
        e.metaKey
      ) {
        return false;
      }
      if (e.key === "ArrowDown") {
        setMarked(marked === null ? 0 : (marked + 1) % rows.length);
      } else if (e.key === "ArrowUp") {
        setMarked(
          (marked ?? rows.length) === 0
            ? rows.length - 1
            : (marked ?? rows.length) - 1,
        );
      } else if (e.key === "Escape") {
        shut();
      } else {
        const row = marked === null ? undefined : rows[marked];
        if (row === undefined || (e.key !== "Enter" && e.key !== "Tab")) {
          return false;
        }
        choose(row);
      }
      e.preventDefault();
      e.stopPropagation();
      return true;
    },
  };
}

export const markedId = (id: string, list: CommandList): string | undefined =>
  list.marked === null || list.rows.length === 0
    ? undefined
    : optionId(id, list.marked);

export function CommandMenu({
  id,
  labelledBy,
  list,
}: {
  id: string;
  labelledBy: string;
  list: CommandList;
}) {
  if (list.rows.length === 0) {
    return null;
  }
  return (
    <div
      id={id}
      className="menu dream-commands"
      role="listbox"
      aria-labelledby={labelledBy}
      onMouseDown={(e) => {
        e.preventDefault();
      }}
    >
      {list.rows.map((row, i) => (
        <div
          key={row.name}
          id={optionId(id, i)}
          className={i === list.marked ? "dream-command on" : "dream-command"}
          role="option"
          aria-selected={i === list.marked}
          onClick={() => {
            list.choose(row);
          }}
        >
          <span className="mono">{row.name}</span>{" "}
          <span className="memory-note">{row.line}</span>
        </div>
      ))}
    </div>
  );
}

export function CommandRefused({
  store,
  chatId,
  id,
}: {
  store: AppStore;
  chatId: string;
  id: string;
}) {
  const refusal = useAppState(store, (s) => s.dreams.refusals[chatId]);
  if (refusal === undefined) {
    return null;
  }
  return (
    <div className="dream-boxerr">
      <span id={id}>
        <Sentence words={refusal.words} />
      </span>
      {refusal.see && (
        <>
          {" "}
          <Button
            kind="link"
            onClick={() => {
              store.seeNoted(chatId, null, null);
            }}
          >
            {DREAM_COPY["CP2.see"]}
          </Button>
        </>
      )}
    </div>
  );
}
