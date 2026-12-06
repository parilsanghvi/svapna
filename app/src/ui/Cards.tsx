// Blocking cards: daemon died, connection errors, the key, the project identity question (P1.6 S3, S8, S10, S11).
import { useEffect, useLayoutEffect, useRef } from "react";
import { DELETE_COPY, connectErrorCopy } from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import type { ErrorDetail } from "../relay/types";

function Card({
  title,
  children,
  onClose,
}: {
  title: string;
  children: React.ReactNode;
  onClose?: () => void;
}) {
  // S6: an open card takes Esc before anything else in the window, wherever focus is.
  useEffect(() => {
    if (onClose === undefined) {
      return undefined;
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.isComposing) {
        return;
      }
      e.stopImmediatePropagation();
      onClose();
    };
    window.addEventListener("keydown", onKey, { capture: true });
    return () => {
      window.removeEventListener("keydown", onKey, { capture: true });
    };
  }, [onClose]);

  return (
    <div className="overlay">
      <div className="card" role="dialog" aria-label={title}>
        <h2>{title}</h2>
        {children}
      </div>
    </div>
  );
}

export function ConnectionCards({ store }: { store: AppStore }) {
  const connection = useAppState(store, (s) => s.connection);
  const detail = useAppState(store, (s) => s.connectionDetail);

  useEffect(() => {
    if (connection !== "died") {
      return undefined;
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.altKey || e.metaKey) {
        return;
      }
      if (e.key.toLowerCase() === "r") {
        e.preventDefault();
        void store.restart();
      } else if (e.key.toLowerCase() === "l") {
        e.preventDefault();
        store.openLog();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [connection, store]);

  if (connection === "died") {
    return (
      <Card title="svapna's daemon stopped">
        <p>
          The background service that runs your chats isn't running any more.
        </p>
        <div className="actions">
          <button
            type="button"
            className="primary"
            onClick={() => {
              void store.restart();
            }}
          >
            <u>R</u>estart
          </button>
          <button
            type="button"
            onClick={() => {
              store.openLog();
            }}
          >
            Open the <u>l</u>og
          </button>
        </div>
      </Card>
    );
  }
  if (connection === "error") {
    const error = detail as ErrorDetail | null;
    const kind = error?.error ?? "";
    return (
      <Card title="Can't connect to svapna">
        <p>{connectErrorCopy(kind)}</p>
        <div className="actions">
          <button
            type="button"
            className="primary"
            onClick={() => {
              void store.restart();
            }}
          >
            Try again
          </button>
          {kind === "olderDaemonBusyIncompatible" && (
            <button
              type="button"
              onClick={() => {
                void store.quitOldDaemon();
              }}
            >
              Quit old daemon
            </button>
          )}
        </div>
      </Card>
    );
  }
  return null;
}

// S8, N3: an uncontrolled password field; the value goes to set_key and the field is cleared at once.
export function KeyCard({ store }: { store: AppStore }) {
  const open = useAppState(store, () => store.keyCardOpen());
  const saved = useAppState(store, (s) => s.keySaved);
  const input = useRef<HTMLInputElement>(null);
  if (!open) {
    return null;
  }
  const save = () => {
    const el = input.current;
    if (el === null || el.value.trim() === "") {
      return;
    }
    const key = el.value;
    el.value = "";
    void store.setKey(key);
  };
  return (
    <Card
      title="Gemini key"
      onClose={() => {
        store.closeKeyCard();
      }}
    >
      {saved ? (
        <>
          <p>The key is saved.</p>
          <div className="actions">
            <button
              type="button"
              className="primary"
              onClick={() => {
                void store.continueAfterKey();
              }}
            >
              Continue
            </button>
          </div>
        </>
      ) : (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            save();
          }}
        >
          <p>
            svapna needs a Gemini API key. It is kept in Windows Credential
            Manager.
          </p>
          <input
            ref={input}
            type="password"
            autoComplete="off"
            aria-label="Gemini API key"
            spellCheck={false}
          />
          <div className="actions">
            <button type="submit" className="primary">
              Save key
            </button>
            <button
              type="button"
              onClick={() => {
                store.closeKeyCard();
              }}
            >
              Not now
            </button>
          </div>
        </form>
      )}
    </Card>
  );
}

// X1, Q22: Delete chat confirms once; Esc closes it; the confirm button waits while disconnected.
export function DeleteCard({ store }: { store: AppStore }) {
  const chatId = useAppState(store, (s) => s.deleteConfirm);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const cancel = useRef<HTMLButtonElement>(null);
  // U2: Cancel comes first and takes focus, so Enter on a fresh card cancels.
  useLayoutEffect(() => {
    if (chatId !== null) {
      cancel.current?.focus();
    }
  }, [chatId]);
  if (chatId === null) {
    return null;
  }
  return (
    <Card
      title={DELETE_COPY.title}
      onClose={() => {
        store.closeDelete();
      }}
    >
      <p>{DELETE_COPY.confirm}</p>
      <div className="actions">
        <button
          ref={cancel}
          type="button"
          className="ghost"
          onClick={() => {
            store.closeDelete();
          }}
        >
          {DELETE_COPY.cancel}
        </button>
        <button
          type="button"
          className="danger"
          disabled={!connected}
          onClick={() => {
            void store.confirmDelete();
          }}
        >
          {DELETE_COPY.delete}
        </button>
      </div>
    </Card>
  );
}

export function ProjectAskCard({ store }: { store: AppStore }) {
  const pending = useAppState(store, (s) => s.pendingAsk);
  const ask = useAppState(store, (s) =>
    s.pendingAsk === null ? undefined : s.asks[s.pendingAsk.askId],
  );
  if (pending === null || ask === undefined) {
    return null;
  }
  return (
    <Card
      title="Which project is this folder?"
      onClose={() => {
        store.closeAsk();
      }}
    >
      <p className="mono">{ask.folder}</p>
      <p>
        svapna knows this folder by more than one project. Pick the one it
        belongs to.
      </p>
      <div className="choices">
        {ask.candidates.map((c) => (
          <button
            key={c.projectId}
            type="button"
            onClick={() => {
              void store.answerAsk(c.projectId);
            }}
          >
            Same project as <span className="mono">{c.lastKnownPath}</span>
          </button>
        ))}
        <button
          type="button"
          onClick={() => {
            void store.answerAsk("new");
          }}
        >
          New project
        </button>
      </div>
    </Card>
  );
}
