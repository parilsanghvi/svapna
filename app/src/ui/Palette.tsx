// The command palette: actions and chats by their words (B2 PA).
import { useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import {
  ACTION_KEY,
  ACTION_LABEL,
  PALETTE_COPY,
  type PaletteChat,
  needsDaemon,
  paletteRows,
} from "../model/palette";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { Card } from "./Cards";
import { activityOf, ago, chatTitle, folderName } from "./Chrome";
import { useClosingKey } from "./Keys";

interface PaletteRow {
  id: string;
  isOff: boolean;
  body: React.ReactNode;
  choose: () => void;
}

interface PaletteGroup {
  title: string;
  rows: PaletteRow[];
}

function chatsOf(store: AppStore): PaletteChat[] {
  const { sidebar, openChatId } = store.getSnapshot();
  return Object.values(sidebar)
    .filter(({ info }) => info.chatId !== openChatId)
    .map(({ info }) => ({
      chatId: info.chatId,
      title: chatTitle(info),
      folder: folderName(info.folder),
      at: activityOf(info),
    }))
    .toSorted((a, b) => b.at.localeCompare(a.at));
}

export function Palette({
  store,
  onClose,
  toggleSidebar,
}: {
  store: AppStore;
  onClose: () => void;
  toggleSidebar: () => void;
}) {
  const [text, setText] = useState("");
  const [marked, setMarked] = useState(0);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const sidebar = useAppState(store, (s) => s.sidebar);
  const actions = useAppState(store, () => store.actionsNow().join(" "));
  const chats = useMemo(() => chatsOf(store), [store, sidebar]);
  const list = useRef<HTMLDivElement>(null);
  const id = useId();
  useClosingKey("palette", onClose);
  // The palette goes first, so what is chosen finds the focus where it was.
  const leave = (then: () => void) => () => {
    flushSync(onClose);
    queueMicrotask(then);
  };

  const now = Date.now();
  const found = paletteRows(text, chats, store.actionsNow());
  const groups: Record<typeof found.first, PaletteGroup> = {
    chats: {
      title: PALETTE_COPY.chats,
      rows: found.chats.map((c) => ({
        id: c.chatId,
        isOff: !connected,
        body: (
          <>
            <span className="palette-name">
              <Escaped text={c.title} oneLine />
            </span>
            <span className="palette-more">
              <span className="palette-folder">
                <Escaped text={c.folder} oneLine />
              </span>
              <span>{ago(c.at, now)}</span>
            </span>
          </>
        ),
        choose: leave(() => {
          store.openChat(c.chatId);
        }),
      })),
    },
    actions: {
      title: PALETTE_COPY.actions,
      rows: found.actions.map((action) => ({
        id: action,
        isOff: !connected && needsDaemon(action),
        body: (
          <>
            <span className="palette-name">{ACTION_LABEL[action]}</span>
            {ACTION_KEY[action] !== undefined && (
              <span className="palette-more">{ACTION_KEY[action]}</span>
            )}
          </>
        ),
        choose: leave(() => {
          store.act(action, toggleSidebar);
        }),
      })),
    },
  };
  const shown = (
    found.first === "chats"
      ? [groups.chats, groups.actions]
      : [groups.actions, groups.chats]
  ).filter(({ rows }) => rows.length > 0);
  const rows = shown.flatMap((group) => group.rows);
  const at = Math.min(marked, rows.length - 1);
  const optionId = (row: PaletteRow) => `${id}-${row.id}`;

  useLayoutEffect(() => {
    list.current
      ?.querySelector('[aria-selected="true"]')
      ?.scrollIntoView({ block: "nearest" });
  }, [at, text, actions]);

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing || e.altKey || e.metaKey || e.shiftKey) {
      return;
    }
    const last = rows.length - 1;
    const to =
      e.ctrlKey && e.key === "Home"
        ? 0
        : e.ctrlKey && e.key === "End"
          ? last
          : e.ctrlKey
            ? null
            : e.key === "ArrowDown"
              ? Math.min(at + 1, last)
              : e.key === "ArrowUp"
                ? Math.max(at - 1, 0)
                : null;
    if (to !== null) {
      e.preventDefault();
      setMarked(Math.max(to, 0));
    } else if (e.key === "Enter" && !e.ctrlKey) {
      e.preventDefault();
      const row = rows[at];
      if (row !== undefined && !row.isOff && !e.repeat) {
        row.choose();
      }
    }
  };

  return (
    <Card title={PALETTE_COPY.title} onClose={onClose}>
      <div className="palette" onKeyDown={onKeyDown}>
        <input
          type="text"
          role="combobox"
          value={text}
          maxLength={200}
          placeholder={PALETTE_COPY.search}
          aria-label={PALETTE_COPY.search}
          aria-expanded={rows.length > 0}
          aria-controls={`${id}-list`}
          aria-autocomplete="list"
          aria-activedescendant={
            rows[at] === undefined ? undefined : optionId(rows[at])
          }
          onChange={(e) => {
            setText(e.target.value);
            setMarked(0);
          }}
        />
        {!connected && (
          <p className="palette-note" role="status">
            {PALETTE_COPY.offline}
          </p>
        )}
        {rows.length === 0 && (
          <p className="palette-title" role="status">
            {PALETTE_COPY.none}
          </p>
        )}
        <div
          ref={list}
          id={`${id}-list`}
          className="palette-list"
          role="listbox"
          tabIndex={-1}
          hidden={rows.length === 0}
          aria-label={PALETTE_COPY.title}
        >
          {shown.map((group) => (
            <div key={group.title} role="group" aria-label={group.title}>
              <div className="palette-title" aria-hidden="true">
                {group.title}
              </div>
              {group.rows.map((row) => (
                <div
                  key={row.id}
                  id={optionId(row)}
                  className="palette-row"
                  role="option"
                  aria-selected={row === rows[at]}
                  aria-disabled={row.isOff || undefined}
                  onMouseDown={(e) => {
                    e.preventDefault();
                  }}
                  onClick={() => {
                    if (!row.isOff) {
                      row.choose();
                    }
                  }}
                >
                  {row.body}
                </div>
              ))}
            </div>
          ))}
        </div>
      </div>
    </Card>
  );
}
