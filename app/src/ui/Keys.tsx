// The keys that work anywhere in the window, and the list of every key (pol5 KY).
import { useEffect, useRef } from "react";
import { flushSync } from "react-dom";
import { cutQuery } from "../model/finds";
import { KEYS_COPY, KEY_LIST, type AppKey, appKeyOf } from "../model/keys";
import { type AppStore } from "../model/store";
import { Card } from "./Cards";
import { chatOrder } from "./Chrome";
import { Button } from "./parts/Button";

// KY6: what is open here takes the keys.
export function keysStandDown(): boolean {
  return (
    document.querySelector(
      'dialog[open], [role="menu"], [role="alertdialog"], .sidebar.over, .chat-rename:focus-within',
    ) !== null
  );
}

// KY1: the chat before or after the open one, round at both ends; with none open, the last or first.
function step(
  store: AppStore,
  collapsed: ReadonlySet<string>,
  by: 1 | -1,
): void {
  const { sidebar, openChatId } = store.getSnapshot();
  const order = chatOrder(sidebar, collapsed, openChatId);
  const at = openChatId === null ? -1 : order.indexOf(openChatId);
  const next =
    at < 0
      ? order.at(by === 1 ? 0 : -1)
      : order[(at + by + order.length) % order.length];
  if (next !== undefined) {
    flushSync(() => {
      store.openChat(next);
    });
    document
      .querySelector(".sidebar .chat-row.open")
      ?.scrollIntoView({ block: "nearest" });
    focusMessageBox();
  }
}

// KY4, B2 K2: the chat's rows take these themselves, since they keep their place.
type KeptByChat = "tools" | "findNext" | "findPrevious";

const isKeptByChat = (key: AppKey): key is KeptByChat =>
  key === "tools" || key === "findNext" || key === "findPrevious";

// B2 Q4: the text marked in the chat, its first line.
function markedText(): string {
  const marked = window.getSelection();
  const from = marked?.anchorNode;
  const rows = document.querySelector(".rows");
  return marked === null || from == null || rows?.contains(from) !== true
    ? ""
    : cutQuery(marked.toString());
}

// KY1, KY2: also while a card waits, so a letter typed on never answers it.
function focusMessageBox(): void {
  document.querySelector<HTMLElement>(".composer textarea")?.focus();
}

function toMessageBox(store: AppStore): void {
  const { openChatId } = store.getSnapshot();
  if (openChatId !== null) {
    flushSync(() => {
      store.openChat(openChatId);
    });
    focusMessageBox();
  }
}

export function useAppKeys(
  store: AppStore,
  collapsed: ReadonlySet<string>,
  onList: () => void,
  onPalette: () => void,
): void {
  const latest = useRef({ collapsed, onList, onPalette });
  latest.current = { collapsed, onList, onPalette };
  useEffect(() => {
    const press: Record<Exclude<AppKey, KeptByChat>, () => void> = {
      next: () => {
        step(store, latest.current.collapsed, 1);
      },
      previous: () => {
        step(store, latest.current.collapsed, -1);
      },
      message: () => {
        toMessageBox(store);
      },
      settings: () => {
        const { openChatId, sidebar } = store.getSnapshot();
        const info =
          openChatId === null ? undefined : sidebar[openChatId]?.info;
        if (info?.kind === "chat") {
          store.openSettings(info.projectId);
        }
      },
      list: () => {
        latest.current.onList();
      },
      palette: () => {
        latest.current.onPalette();
      },
      find: () => {
        store.openFind(markedText());
      },
    };
    const onKey = (e: KeyboardEvent) => {
      const key = appKeyOf(e);
      if (key === null) {
        return;
      }
      e.preventDefault();
      const isHeld = e.repeat && key !== "next" && key !== "previous";
      if (!isHeld && !isKeptByChat(key) && !keysStandDown()) {
        press[key]();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [store]);
}

// KY5, B2 PA1: the key that opens a card closes it.
export function useClosingKey(key: AppKey, onClose: () => void): void {
  const latest = useRef(onClose);
  latest.current = onClose;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (appKeyOf(e) === key && !e.repeat) {
        e.preventDefault();
        e.stopImmediatePropagation();
        latest.current();
      }
    };
    window.addEventListener("keydown", onKey, { capture: true });
    return () => {
      window.removeEventListener("keydown", onKey, { capture: true });
    };
  }, [key]);
}

export function KeysCard({ onClose }: { onClose: () => void }) {
  useClosingKey("list", onClose);
  return (
    <Card title={KEYS_COPY.title} onClose={onClose}>
      <div className="memory-dialog-body key-groups">
        {KEY_LIST.map((group) => (
          <table key={group.title} className="key-list">
            <caption>{group.title}</caption>
            <thead className="sr-only">
              <tr>
                <th scope="col">{KEYS_COPY.key}</th>
                <th scope="col">{KEYS_COPY.does}</th>
              </tr>
            </thead>
            <tbody>
              {group.keys.map(([key, does]) => (
                <tr key={key}>
                  <th scope="row">{key}</th>
                  <td>{does}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ))}
      </div>
      <div className="memory-dialog-foot">
        <div className="actions">
          <Button onClick={onClose}>{KEYS_COPY.close}</Button>
        </div>
      </div>
    </Card>
  );
}
