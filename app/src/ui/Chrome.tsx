// The sidebar of chats and the status line with its notices (P1.6 S1, S2, S11, S12, C28).
import { useEffect, useState } from "react";
import type { RulesStatusParams } from "../generated/RulesStatusParams";
import { CARD_COPY, DELETE_COPY, RULES_COPY, compact } from "../model/copy";
import { type AppStore, type SidebarEntry, useAppState } from "../model/store";
import { Escaped } from "./AskCard";

const STATE_LABEL: Record<string, string> = {
  idle: "idle",
  running: "working",
  stopped: "stopped",
  interrupted: "resuming",
};

function folderName(folder: string): string {
  const parts = folder.split(/[\\/]/).filter((p) => p !== "");
  return parts[parts.length - 1] ?? folder;
}

function created(at: string): string {
  const d = new Date(at);
  return Number.isNaN(d.getTime())
    ? at
    : d.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

// X1: a chat row's context menu; Esc or a click elsewhere closes it.
function RowMenu({
  store,
  chatId,
  onClose,
}: {
  store: AppStore;
  chatId: string;
  onClose: () => void;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopImmediatePropagation();
        onClose();
      }
    };
    const onDown = (e: MouseEvent) => {
      if (
        !(e.target instanceof Element) ||
        e.target.closest(".row-menu") === null
      ) {
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, { capture: true });
    window.addEventListener("mousedown", onDown);
    return () => {
      window.removeEventListener("keydown", onKey, { capture: true });
      window.removeEventListener("mousedown", onDown);
    };
  }, [onClose]);
  return (
    <div className="row-menu" role="menu">
      <button
        type="button"
        role="menuitem"
        disabled={!connected}
        onClick={() => {
          onClose();
          store.askDelete(chatId);
        }}
      >
        {DELETE_COPY.menu}
      </button>
    </div>
  );
}

export function Sidebar({ store }: { store: AppStore }) {
  const sidebar = useAppState(store, (s) => s.sidebar);
  const open = useAppState(store, (s) => s.openChatId);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const [menu, setMenu] = useState<string | null>(null);
  const entries: SidebarEntry[] = Object.values(sidebar).sort((a, b) =>
    b.info.createdAt.localeCompare(a.info.createdAt),
  );
  return (
    <nav className="sidebar" aria-label="Chats">
      <button
        type="button"
        className="new-chat"
        disabled={!connected}
        onClick={() => {
          void store.newChat();
        }}
      >
        New chat <span className="hint">Ctrl+N</span>
      </button>
      <ul>
        {entries.map(({ info }) => (
          <li key={info.chatId} className="chat-item">
            <button
              type="button"
              className={info.chatId === open ? "chat-row open" : "chat-row"}
              title={info.folder}
              onClick={() => {
                store.openChat(info.chatId);
              }}
              onContextMenu={(e) => {
                e.preventDefault();
                setMenu(info.chatId);
              }}
            >
              <span className="chat-folder">{folderName(info.folder)}</span>
              <span className="chat-meta">
                {created(info.createdAt)}
                {info.pendingAsk ? (
                  <span className="state waiting">{CARD_COPY.badge}</span>
                ) : (
                  <span className={`state ${info.state}`}>
                    {STATE_LABEL[info.state] ?? info.state}
                  </span>
                )}
              </span>
            </button>
            <button
              type="button"
              className="new-here"
              aria-label={`Another chat in ${folderName(info.folder)}`}
              title="New chat in this folder"
              disabled={!connected}
              onClick={() => {
                void store.newChatIn(info.folder);
              }}
            >
              +
            </button>
            {menu === info.chatId && (
              <RowMenu
                store={store}
                chatId={info.chatId}
                onClose={() => {
                  setMenu(null);
                }}
              />
            )}
          </li>
        ))}
      </ul>
    </nav>
  );
}

function folderOf(store: AppStore, projectId: string): string {
  const newest = Object.values(store.getSnapshot().sidebar)
    .filter((e) => e.info.projectId === projectId)
    .sort((a, b) => b.info.createdAt.localeCompare(a.info.createdAt))[0];
  return newest === undefined
    ? RULES_COPY.someProject
    : folderName(newest.info.folder);
}

// R1, R2, Q17 to Q20: one line per project whose rules aren't ok, with the changes and Acknowledge, and C1's sentence.
function RulesLine({
  store,
  status,
}: {
  store: AppStore;
  status: RulesStatusParams;
}) {
  const ack = useAppState(store, (s) => s.rulesAck[status.projectId]);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const project = useAppState(store, () => folderOf(store, status.projectId));
  if (status.state === "unreadable") {
    return (
      <div className="notice rules">
        {RULES_COPY.unreadableBefore}
        <code>
          <Escaped text={status.file} />
        </code>
        {RULES_COPY.unreadableAfter}
        <div className="rules-hardening">{RULES_COPY.hardening}</div>
      </div>
    );
  }
  const stale = ack?.phase === "stale";
  return (
    <div className="notice rules">
      {RULES_COPY.changedBefore}
      <code>
        <Escaped text={project} />
      </code>
      {RULES_COPY.changedAfter}
      <ul className="rules-changes">
        {(status.changes ?? []).map((c) => (
          <li key={`${c.change}:${c.ruleId}`}>
            {c.change === "added"
              ? RULES_COPY.added
              : c.change === "removed"
                ? RULES_COPY.removed
                : RULES_COPY.changed}{" "}
            {c.change === "changed" &&
              c.previous !== undefined &&
              c.previous !== null && (
                <>
                  <code>
                    <Escaped text={c.previous} />
                  </code>
                  {" → "}
                </>
              )}
            <code>
              <Escaped text={c.rule} />
            </code>
          </li>
        ))}
      </ul>
      {stale && <div>{RULES_COPY.again}</div>}
      <button
        type="button"
        disabled={!connected || (ack !== undefined && ack.phase !== "idle")}
        onClick={() => {
          void store.acknowledge(status.projectId);
        }}
      >
        {RULES_COPY.acknowledge}
      </button>
      {ack?.error != null && <div className="rules-error">{ack.error}</div>}
      <div className="rules-hardening">{RULES_COPY.hardening}</div>
    </div>
  );
}

const CONNECTION_LABEL: Record<string, string> = {
  connecting: "Connecting…",
  connected: "Connected",
  reconnecting: "Reconnecting…",
  died: "Daemon stopped",
  error: "Not connected",
  quit: "Quitting",
};

export function StatusLine({ store }: { store: AppStore }) {
  const connection = useAppState(store, (s) => s.connection);
  const daemon = useAppState(store, (s) => s.daemon);
  const usage = useAppState(store, (s) => s.usage);
  const dataFolder = useAppState(store, (s) => s.dataFolder);
  const notice = useAppState(store, (s) =>
    s.noticeDismissed ? null : s.notice,
  );
  const warning = useAppState(store, (s) =>
    s.configWarningDismissed ? null : s.configWarning,
  );
  const rules = useAppState(store, (s) => s.rules);
  const gemini = usage?.providers.find((p) => p.provider === "gemini");
  const version =
    daemon === null
      ? null
      : `daemon ${daemon.daemonVersion.semver} (${daemon.daemonVersion.buildId.slice(0, 7)})`;
  return (
    <footer className="statusbar">
      <div className="status-line">
        <span className={`conn ${connection}`}>
          {CONNECTION_LABEL[connection] ?? connection}
        </span>
        {version !== null && <span>{version}</span>}
        {gemini !== undefined && (
          <span>
            {`${compact(gemini.calls)} calls · ${compact(gemini.inputTokens)} in (${compact(gemini.cachedInputTokens)} cached) · ${compact(gemini.outputTokens)} out`}
          </span>
        )}
        {dataFolder !== null && !dataFolder.isDefault && (
          <span className="badge" title={dataFolder.path}>
            Data folder: {dataFolder.path}
          </span>
        )}
      </div>
      {Object.values(rules).map((r) => (
        <RulesLine key={r.projectId} store={store} status={r} />
      ))}
      {notice === "olderDaemonBusy" && (
        <div className="notice">
          An older svapna daemon is busy, so the app uses it as is until its
          answers finish.
          <button
            type="button"
            aria-label="Dismiss"
            onClick={() => {
              store.dismissNotice();
            }}
          >
            ×
          </button>
        </div>
      )}
      {notice === "daemonClosesWithApp" && (
        <div className="notice">
          Windows kept svapna's daemon tied to this app, so it will close when
          the app closes.
          <button
            type="button"
            aria-label="Dismiss"
            onClick={() => {
              store.dismissNotice();
            }}
          >
            ×
          </button>
        </div>
      )}
      {warning !== null && (
        <div className="notice">
          {warning.unreadable
            ? "config.toml couldn't be read, so every setting uses its default."
            : `Some settings in config.toml were invalid and use their defaults: ${warning.keys.join(", ")}.`}
          <button
            type="button"
            aria-label="Dismiss"
            onClick={() => {
              store.dismissConfigWarning();
            }}
          >
            ×
          </button>
        </div>
      )}
    </footer>
  );
}
