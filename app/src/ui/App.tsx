// The window: sidebar, the open chat, the status line, and the cards (P1.6 S1).
import { useEffect } from "react";
import { type AppStore, useAppState } from "../model/store";
import { DELETE_COPY } from "../model/copy";
import { ConnectionCards, DeleteCard, KeyCard, ProjectAskCard } from "./Cards";
import { Escaped } from "./AskCard";
import { TaskActions } from "./Tasks";
import { WorkspaceLine } from "./Workspace";
import { Sidebar, StatusLine } from "./Chrome";
import { Composer } from "./Composer";
import { ChatRows } from "./Rows";

const GIT_WARNING: Record<string, string> = {
  gitMissing:
    "git isn't installed, so svapna treats this folder as a plain folder.",
  gitRefused: "git refused this folder, so svapna treats it as a plain folder.",
};

function ChatPane({ store, chatId }: { store: AppStore; chatId: string }) {
  const info = useAppState(store, (s) => s.sidebar[chatId]?.info);
  const warning = useAppState(store, (s) =>
    info === undefined ? undefined : s.folderWarnings[info.folder],
  );
  const queueNotice = useAppState(
    store,
    (s) => s.views[chatId]?.queueNotice ?? false,
  );
  const connected = useAppState(store, (s) => s.connection === "connected");
  const deleted = useAppState(store, (s) => s.views[chatId]?.deleted ?? false);
  const state = info?.state ?? null;

  // S6: Esc anywhere in the chat stops a running answer; an open card handles Esc first.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.isComposing) {
        return;
      }
      if (!deleted && (state === "running" || state === "interrupted")) {
        void store.cancel(chatId);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [store, chatId, state, deleted]);

  if (deleted) {
    return (
      <section className="chat">
        <div className="empty">
          <p>{DELETE_COPY.deleted}</p>
        </div>
      </section>
    );
  }

  return (
    <section className="chat">
      <header className="chat-header">
        <span className="mono">{info?.folder ?? ""}</span>
        {info !== undefined && (
          <button
            type="button"
            className="new-here"
            aria-label="Another chat in this folder"
            title="New chat in this folder (Ctrl+Shift+N)"
            disabled={!connected}
            onClick={() => {
              void store.newChatIn(info.folder);
            }}
          >
            +
          </button>
        )}
        {warning !== undefined && (
          <span className="header-notice">
            {GIT_WARNING[warning.state] ?? ""}
          </span>
        )}
        <WorkspaceLine store={store} chatId={chatId} />
      </header>
      {queueNotice && (
        <div className="notice">
          Queued messages for this chat couldn't be read and were set aside.
          <button
            type="button"
            aria-label="Dismiss"
            onClick={() => {
              store.dismissQueueNotice(chatId);
            }}
          >
            ×
          </button>
        </div>
      )}
      <ChatRows store={store} chatId={chatId} />
      <TaskActions store={store} chatId={chatId} />
      <Composer key={chatId} store={store} chatId={chatId} />
    </section>
  );
}

export function App({ store }: { store: AppStore }) {
  const open = useAppState(store, (s) => s.openChatId);
  const connection = useAppState(store, (s) => s.connection);
  const banner = useAppState(store, (s) => s.banner);
  const deleteNotice = useAppState(store, (s) => s.deleteNotice);

  useEffect(() => {
    void store.start();
  }, [store]);

  // Ctrl+N starts a new chat (S2), Ctrl+Shift+N one in the open chat's folder (F3); the store ignores both while not connected. Ctrl+J opens the chat waiting longest (P2.6 P7), never WebView2's downloads.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        e.ctrlKey &&
        !e.altKey &&
        !e.shiftKey &&
        !e.metaKey &&
        e.key.toLowerCase() === "j"
      ) {
        e.preventDefault();
        store.openLongestWaiting();
        return;
      }
      if (!e.ctrlKey || e.altKey || e.key.toLowerCase() !== "n") {
        return;
      }
      e.preventDefault();
      if (e.shiftKey) {
        void store.newChatHere();
      } else {
        void store.newChat();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [store]);

  return (
    <div className="app">
      <Sidebar store={store} />
      <main className="main">
        {connection === "reconnecting" && (
          <div className="banner">Reconnecting…</div>
        )}
        {banner !== null && (
          <div className="banner error">
            {banner}
            <button
              type="button"
              aria-label="Dismiss"
              onClick={() => {
                store.dismissBanner();
              }}
            >
              ×
            </button>
          </div>
        )}
        {deleteNotice !== null && (
          <div className="banner">
            {deleteNotice.path === null ? (
              DELETE_COPY.later
            ) : (
              <>
                {DELETE_COPY.keptBefore}
                <code>
                  <Escaped text={deleteNotice.path} />
                </code>
                {deleteNotice.unbrought
                  ? DELETE_COPY.keptUnbrought
                  : DELETE_COPY.keptUnchecked}
                <button
                  type="button"
                  className="copy"
                  onClick={() => {
                    const path = deleteNotice.path ?? "";
                    void navigator.clipboard
                      .writeText(path)
                      .catch(() => undefined);
                  }}
                >
                  Copy
                </button>
              </>
            )}
            <button
              type="button"
              aria-label="Dismiss"
              onClick={() => {
                store.dismissDeleteNotice();
              }}
            >
              ×
            </button>
          </div>
        )}
        {open === null ? (
          <div className="empty">
            <p>Pick a folder to start a chat about it.</p>
            <button
              type="button"
              className="primary"
              disabled={connection !== "connected"}
              onClick={() => {
                void store.newChat();
              }}
            >
              New chat
            </button>
          </div>
        ) : (
          <ChatPane store={store} chatId={open} />
        )}
      </main>
      <StatusLine store={store} />
      <ConnectionCards store={store} />
      <KeyCard store={store} />
      <ProjectAskCard store={store} />
      <DeleteCard store={store} />
    </div>
  );
}
