// Blocking cards: daemon died, connection errors, the key, the project identity question (P1.6 S3, S8, S10, S11).
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { DELETE_COPY, KEY_COPY, connectErrorCopy } from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import type { ErrorDetail } from "../relay/types";
import { Escaped } from "./AskCard";
import { ChatRests } from "./dreams/ChatRests";
import { useOffline } from "./memory/Writes";
import { Button } from "./parts/Button";
import { heirOf } from "./parts/StopList";

const openCards: HTMLDialogElement[] = [];

// UI-3 NL2: the open chat's row, its folded group's head, or New chat.
const SIDEBAR_PLACES = [
  ".chat-row.open",
  ".chat-group.holds-open .group-toggle",
  ".new-chat:enabled",
  ".sidebar-close",
];

export function sidebarPlace(): HTMLElement | null {
  for (const place of SIDEBAR_PLACES) {
    const el = document.querySelector<HTMLElement>(`.sidebar ${place}`);
    if (el !== null) {
      return el;
    }
  }
  return null;
}

// UI-3 NL2a: a dialog, or the sidebar slid over the page, so the page's keys stand down.
export function covered(): boolean {
  return document.querySelector("dialog[open], .sidebar.over") !== null;
}

export function fallbackFocus(): HTMLElement | null {
  if (document.querySelector(".sidebar.over") !== null) {
    return sidebarPlace();
  }
  const waiting = document.querySelector("[data-ask-live]") !== null;
  const composer = document.querySelector<HTMLElement>(".composer textarea");
  const row = document.querySelector<HTMLElement>(".chat-row.open");
  const memory = document.querySelector<HTMLElement>(".memory h1");
  const heading = document.querySelector<HTMLElement>("h1[tabindex]");
  return (waiting ? row : (composer ?? row)) ?? memory ?? heading;
}

// U3: a native modal; React owns whether it is open, so it opens on mount and closes by unmounting.
export function Card({
  title,
  heading,
  children,
  onClose,
  initialFocus,
  messageId,
}: {
  title: string;
  heading?: React.ReactNode;
  children: React.ReactNode;
  onClose?: () => void;
  initialFocus?: React.RefObject<HTMLElement | null>;
  messageId?: string;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const headingId = useId();
  const closable = onClose !== undefined;
  const close = useRef(onClose);
  close.current = onClose;

  useLayoutEffect(() => {
    const dialog = ref.current;
    if (dialog === null) {
      return undefined;
    }
    const opener =
      document.activeElement instanceof HTMLElement &&
      document.activeElement !== document.body
        ? document.activeElement
        : null;
    if (!closable) {
      dialog.setAttribute("closedby", "none");
    }
    dialog.showModal();
    openCards.push(dialog);
    (
      initialFocus?.current ??
      dialog.querySelector<HTMLElement>("input") ??
      dialog.querySelector<HTMLElement>("button")
    )?.focus();
    // Buttons that stay in view need no scrolling, and the question is read from its start.
    if (dialog.querySelector(":scope > .memory-dialog-foot") !== null) {
      dialog.scrollTop = 0;
    }
    let mounted = true;
    const onCancel = (e: Event) => {
      e.preventDefault();
    };
    const onStrayClose = () => {
      if (!mounted || dialog.open) {
        return;
      }
      if (close.current === undefined) {
        dialog.showModal();
      } else {
        close.current();
      }
    };
    dialog.addEventListener("cancel", onCancel);
    dialog.addEventListener("close", onStrayClose);
    return () => {
      mounted = false;
      dialog.removeEventListener("cancel", onCancel);
      dialog.removeEventListener("close", onStrayClose);
      openCards.splice(openCards.indexOf(dialog), 1);
      queueMicrotask(() => {
        if (openCards.length === 0) {
          (opener?.isConnected === true
            ? opener
            : (heirOf(opener) ?? fallbackFocus())
          )?.focus();
        }
      });
    };
  }, [closable, initialFocus]);

  // S6: the top card takes Esc before anything else in the window, wherever focus is; Chromium never closes it on its own.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.isComposing) {
        return;
      }
      if (openCards[openCards.length - 1] !== ref.current) {
        return;
      }
      e.preventDefault();
      e.stopImmediatePropagation();
      onClose?.();
    };
    window.addEventListener("keydown", onKey, { capture: true });
    return () => {
      window.removeEventListener("keydown", onKey, { capture: true });
    };
  }, [onClose]);

  return (
    <dialog
      ref={ref}
      className="card"
      role="dialog"
      aria-label={messageId === undefined ? title : undefined}
      aria-labelledby={
        messageId === undefined ? undefined : `${headingId} ${messageId}`
      }
    >
      <h2 id={headingId}>{heading ?? title}</h2>
      {children}
    </dialog>
  );
}

export function ConnectionCards({ store }: { store: AppStore }) {
  const connection = useAppState(store, (s) => s.connection);
  const detail = useAppState(store, (s) => s.connectionDetail);
  const message = useId();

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
      <Card title="svapna's daemon stopped" messageId={message}>
        <p id={message}>
          The background service that runs your chats isn't running any more.
        </p>
        <div className="actions">
          <Button
            kind="primary"
            onClick={() => {
              void store.restart();
            }}
          >
            <u>R</u>estart
          </Button>
          <Button
            onClick={() => {
              store.openLog();
            }}
          >
            Open the <u>l</u>og
          </Button>
        </div>
      </Card>
    );
  }
  if (connection === "error") {
    const error = detail as ErrorDetail | null;
    const kind = error?.error ?? "";
    return (
      <Card title="Can't connect to svapna" messageId={message}>
        <p id={message}>{connectErrorCopy(kind)}</p>
        <div className="actions">
          <Button
            kind="primary"
            onClick={() => {
              void store.restart();
            }}
          >
            Try again
          </Button>
          {kind === "olderDaemonBusyIncompatible" && (
            <Button
              onClick={() => {
                void store.quitOldDaemon();
              }}
            >
              Quit old daemon
            </Button>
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
  const field = useId();
  const [empty, setEmpty] = useState(false);
  if (!open) {
    return null;
  }
  const save = () => {
    const el = input.current;
    if (el === null || el.value.trim() === "") {
      setEmpty(true);
      el?.focus();
      return;
    }
    setEmpty(false);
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
            <Button
              kind="primary"
              onClick={() => {
                void store.continueAfterKey();
              }}
            >
              Continue
            </Button>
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
            Manager.{" "}
            <a
              className="md-link"
              role="link"
              tabIndex={0}
              title={KEY_COPY.getKeyUrl}
              onClick={(e) => {
                e.preventDefault();
                store.openUrl(KEY_COPY.getKeyUrl);
              }}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  store.openUrl(KEY_COPY.getKeyUrl);
                }
              }}
            >
              {KEY_COPY.getKey}
            </a>
          </p>
          <label className="field-label" htmlFor={field}>
            {KEY_COPY.label}
          </label>
          <input
            ref={input}
            id={field}
            className="key-input"
            type="password"
            autoComplete="off"
            spellCheck={false}
            aria-invalid={empty}
            onInput={() => {
              setEmpty(false);
            }}
          />
          {empty && <div className="field-error">{KEY_COPY.empty}</div>}
          <div className="actions">
            <Button submit kind="primary">
              Save key
            </Button>
            <Button
              onClick={() => {
                store.closeKeyCard();
              }}
            >
              Not now
            </Button>
          </div>
        </form>
      )}
    </Card>
  );
}

// X1, Q22: Delete chat confirms once; Esc closes it; the confirm button waits while disconnected.
export function DeleteCard({ store }: { store: AppStore }) {
  const chatId = useAppState(store, (s) => s.deleteConfirm);
  const ask = useAppState(store, (s) => s.deleteAsk);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const cancel = useRef<HTMLButtonElement>(null);
  const waits = ask.phase === "reading" || ask.busy;
  if (chatId === null) {
    return null;
  }
  return (
    <Card
      title={DELETE_COPY.title}
      initialFocus={cancel}
      onClose={() => {
        store.closeDelete();
      }}
    >
      <div className="memory-dialog-body">
        <p>{DELETE_COPY.confirm}</p>
        <ChatRests store={store} ask={ask} />
        {ask.error !== null && <div className="ask-error">{ask.error}</div>}
      </div>
      <div className="memory-dialog-foot">
        <div className="actions">
          <Button
            ref={cancel}
            onClick={() => {
              store.closeDelete();
            }}
          >
            {DELETE_COPY.cancel}
          </Button>
          <Button
            kind="danger"
            disabled={!connected}
            aria-disabled={waits || undefined}
            aria-describedby={offline}
            onClick={() => {
              if (!waits) {
                void store.confirmDelete();
              }
            }}
          >
            {DELETE_COPY.delete}
          </Button>
        </div>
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
      <p className="mono">
        <Escaped text={ask.folder} oneLine />
      </p>
      <p>
        svapna knows this folder by more than one project. Pick the one it
        belongs to.
      </p>
      <div className="choices">
        {ask.candidates.map((c) => (
          <Button
            key={c.projectId}
            onClick={() => {
              void store.answerAsk(c.projectId);
            }}
          >
            Same project as{" "}
            <span className="mono">
              <Escaped text={c.lastKnownPath} oneLine />
            </span>
          </Button>
        ))}
        <Button
          onClick={() => {
            void store.answerAsk("new");
          }}
        >
          New project
        </Button>
      </div>
    </Card>
  );
}
