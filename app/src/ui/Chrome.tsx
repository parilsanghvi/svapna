// The sidebar of chats grouped by project and the status line with its notices (P1.6 S1, S2, S11, S12, C28; sidebar T1 to T5).
import {
  memo,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { ProviderId } from "../generated/ProviderId";
import type { RulesStatusParams } from "../generated/RulesStatusParams";
import { liveAsk } from "../model/chat";
import {
  AUTO_COPY,
  CARD_COPY,
  DELETE_COPY,
  ONBOARDING_COPY,
  RULES_COPY,
  SETTINGS_COPY,
  SIDEBAR_COPY,
  SUMMARY_COPY,
  providerUsageCopy,
} from "../model/copy";
import { escapedText } from "../model/escape";
import { DREAM_COPY, counted } from "../model/dreamCopy";
import { needsCount } from "../model/dreamNote";
import { PAGE_COPY, SIGN_COPY, wordsText } from "../model/memoryCopy";
import { PROVIDERS, PROVIDER_NAME, providerOf } from "../model/models";
import { isWaiting } from "../model/review";
import { SERVER_COPY } from "../model/serverCopy";
import {
  type AppStore,
  type SidebarEntry,
  sameFolder,
  useAppState,
} from "../model/store";
import { Escaped } from "./AskCard";
import { sidebarPlace } from "./Cards";
import { HeldConfigLine } from "./HeldConfig";
import { RowOrName, beginRename } from "./Rename";
import { Button } from "./parts/Button";
import { Icon } from "./parts/Icon";
import { Menu } from "./parts/Menu";
import { Notice } from "./parts/Notice";
import { StopList } from "./parts/StopList";

// TB1: where Tab enters the list while a chat is open.
const SIDEBAR_HOME = [".chat-row.open", ".holds-open .group-toggle"];

const STATE_LABEL: Record<string, string> = {
  running: "working",
  stopped: "stopped",
  interrupted: "resuming",
};

export function folderName(folder: string): string {
  const parts = folder.split(/[\\/]/).filter((p) => p !== "");
  return parts[parts.length - 1] ?? folder;
}

export function chatTitle(info: SidebarEntry["info"] | undefined): string {
  return info?.kind === "onboarding"
    ? ONBOARDING_COPY.chat
    : (info?.title ?? folderName(info?.folder ?? ""));
}

type MenuFrom = "row" | "button";
interface OpenMenu {
  chatId: string;
  from: MenuFrom;
}

// X1, U5, UI-1 LY5: a chat row's menu, from right-click or its More button.
function RowMenu({
  store,
  chatId,
  folder,
  title,
  from,
  onClose,
}: {
  store: AppStore;
  chatId: string;
  folder: string;
  title: string;
  from: MenuFrom;
  onClose: () => void;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const canRename = useAppState(store, (s) =>
    s.sidebar[chatId]?.info.kind === "chat" ? store.canRename(chatId) : null,
  );
  return (
    <Menu
      className="row-menu"
      label={SIDEBAR_COPY.more(escapedText(title, true))}
      opener={() =>
        document.querySelector<HTMLElement>(
          `.chat-item[data-chat="${CSS.escape(chatId)}"] ${from === "row" ? ".chat-row" : ".row-more"}`,
        )
      }
      onClose={onClose}
      items={[
        ...(canRename === null
          ? []
          : [
              {
                id: "rename",
                label: SIDEBAR_COPY.rename,
                hint: "F2",
                disabled: !canRename,
                onChoose: () => {
                  beginRename(store, chatId);
                },
              },
            ]),
        {
          id: "newHere",
          label: SIDEBAR_COPY.newHere,
          disabled: !connected,
          onChoose: () => {
            void store.newChatIn(folder);
          },
        },
        {
          id: "delete",
          label: DELETE_COPY.menu,
          disabled: !connected,
          onChoose: () => {
            store.askDelete(chatId);
          },
        },
      ]}
    />
  );
}

// Sidebar T2: when the chat was last active, falling back to its creation for an older daemon.
export function activityOf(info: SidebarEntry["info"]): string {
  return info.lastActivityAt ?? info.createdAt;
}

// Sidebar T4: "now", minutes, hours, a weekday within the week, then the date.
export function ago(at: string, now: number): string {
  const t = new Date(at).getTime();
  if (Number.isNaN(t)) {
    return at;
  }
  const minutes = Math.floor((now - t) / 60_000);
  if (minutes < 1) {
    return "now";
  }
  if (minutes < 60) {
    return `${String(minutes)}m`;
  }
  if (minutes < 24 * 60) {
    return `${String(Math.floor(minutes / 60))}h`;
  }
  if (minutes < 7 * 24 * 60) {
    return new Date(t).toLocaleDateString(undefined, { weekday: "short" });
  }
  return new Date(t).toLocaleDateString(undefined, { dateStyle: "medium" });
}

// pol6 RN3: the whole title, which the row may cut, above the folder.
function rowTip(info: SidebarEntry["info"]): string {
  const folder = escapedText(info.folder, true);
  return info.title == null
    ? folder
    : `${escapedText(info.title, true)}\n${folder}`;
}

function isRenameKey(e: React.KeyboardEvent): boolean {
  return (
    e.key === "F2" &&
    !e.repeat &&
    !e.ctrlKey &&
    !e.altKey &&
    !e.shiftKey &&
    !e.metaKey
  );
}

interface Group {
  projectId: string;
  path: string;
  latest: string;
  entries: SidebarEntry[];
}

// Sidebar T3: chats grouped by project, newest activity first, inside and across groups.
function groupsOf(sidebar: Record<string, SidebarEntry>): Group[] {
  const byProject = new Map<string, SidebarEntry[]>();
  for (const entry of Object.values(sidebar)) {
    const list = byProject.get(entry.info.projectId) ?? [];
    list.push(entry);
    byProject.set(entry.info.projectId, list);
  }
  const groups: Group[] = [];
  for (const [projectId, entries] of byProject) {
    entries.sort((a, b) =>
      activityOf(b.info).localeCompare(activityOf(a.info)),
    );
    const newest = entries[0];
    if (newest === undefined) {
      continue;
    }
    const path =
      entries.find((e) => e.info.projectPath != null)?.info.projectPath ??
      newest.info.folder;
    groups.push({ projectId, path, latest: activityOf(newest.info), entries });
  }
  return groups.sort((a, b) => b.latest.localeCompare(a.latest));
}

// pol5 KY1: the chats as the sidebar lists them, a closed group's passed over but for the open chat.
export function chatOrder(
  sidebar: Record<string, SidebarEntry>,
  collapsed: ReadonlySet<string>,
  open: string | null,
): string[] {
  return groupsOf(sidebar).flatMap((group) =>
    group.entries
      .map((entry) => entry.info.chatId)
      .filter((id) => id === open || !collapsed.has(group.projectId)),
  );
}

// UI-3 NL2a: the page under a slid-over sidebar is off, so Tab goes round inside it.
function wrapTab(e: React.KeyboardEvent<HTMLElement>): void {
  if (e.key !== "Tab" || e.ctrlKey) {
    return;
  }
  const stops = [
    ...e.currentTarget.querySelectorAll<HTMLElement>(
      'button:enabled:not([tabindex="-1"])',
    ),
  ];
  const [from, to] = e.shiftKey
    ? [stops[0], stops.at(-1)]
    : [stops.at(-1), stops[0]];
  if (document.activeElement === from) {
    e.preventDefault();
    to?.focus();
  }
}

// UI-4 SP7c: a group is drawn again only when something it shows has changed, not at every click.
const ChatGroup = memo(
  function ChatGroup({
    store,
    group,
    shut,
    open,
    settings,
    memory,
    connected,
    finished,
    unsent,
    now,
    menu,
    setMenu,
    onToggle,
    onChosen,
  }: {
    store: AppStore;
    group: Group;
    shut: boolean;
    open: string | null;
    settings: boolean;
    memory: boolean;
    connected: boolean;
    finished: Readonly<Record<string, true>>;
    unsent: Readonly<Record<string, number>>;
    now: number;
    menu: OpenMenu | null;
    setMenu: (menu: OpenMenu | null) => void;
    onToggle: (projectId: string) => void;
    onChosen: () => void;
  }) {
    const name = folderName(group.path);
    const newestFolder = group.entries[0]?.info.folder ?? group.path;
    return (
      <li
        className={open !== null ? "chat-group holds-open" : "chat-group"}
        data-project={group.projectId}
      >
        <div className="group-head">
          <Button
            kind="ghost"
            className="group-toggle"
            title={escapedText(group.path, true)}
            aria-expanded={!shut}
            onClick={(e) => {
              e.currentTarget.focus();
              onToggle(group.projectId);
            }}
          >
            <Icon name={shut ? "chevron-right" : "chevron-down"} />
            <span className="group-name">
              <Escaped text={name} />
            </span>
          </Button>
          <Button
            kind="ghost"
            className="group-memory"
            aria-label={`${PAGE_COPY.memoryFor}${escapedText(name, true)}`}
            title={`${PAGE_COPY.memoryFor}${escapedText(name, true)}`}
            aria-current={memory ? "page" : undefined}
            onClick={() => {
              onChosen();
              store.openMemory({
                kind: "project",
                projectId: group.projectId,
              });
            }}
          >
            <Icon name="book-open" />
          </Button>
          <Button
            kind="ghost"
            className="group-settings"
            aria-label={`${SETTINGS_COPY.title}${escapedText(name)}`}
            title={`${SETTINGS_COPY.title}${escapedText(name)}`}
            aria-current={settings ? "page" : undefined}
            onClick={() => {
              onChosen();
              store.openSettings(group.projectId);
            }}
          >
            <Icon name="settings" />
          </Button>
          <Button
            kind="ghost"
            className="new-here"
            aria-label={`New chat in ${escapedText(name, true)}`}
            title={`New chat in ${escapedText(folderName(newestFolder), true)}`}
            disabled={!connected}
            onClick={() => {
              void store.newChatIn(newestFolder);
            }}
          >
            <Icon name="plus" />
          </Button>
        </div>
        {!shut && (
          <ul className="group-chats">
            {group.entries.map(({ info }) => {
              const isOpen = info.chatId === open;
              const folder = folderName(info.folder);
              const title = chatTitle(info);
              const elsewhere = !sameFolder(info.folder, group.path);
              return (
                <li
                  key={info.chatId}
                  className={isOpen ? "chat-item open" : "chat-item"}
                  data-chat={info.chatId}
                  onKeyDown={(e) => {
                    if (isRenameKey(e)) {
                      e.preventDefault();
                      beginRename(store, info.chatId);
                    }
                  }}
                  onContextMenu={(e) => {
                    if (
                      e.target instanceof Element &&
                      e.target.closest('input, [role="menu"]') === null
                    ) {
                      e.preventDefault();
                      setMenu({ chatId: info.chatId, from: "row" });
                    }
                  }}
                >
                  <RowOrName
                    store={store}
                    chatId={info.chatId}
                    placeholder={escapedText(folder, true)}
                  >
                    <Button
                      className={isOpen ? "chat-row open" : "chat-row"}
                      title={rowTip(info)}
                      aria-current={isOpen ? "page" : undefined}
                      onClick={() => {
                        onChosen();
                        store.openChat(info.chatId);
                      }}
                    >
                      <span className="chat-line">
                        {finished[info.chatId] === true && (
                          <>
                            <span className="finished-dot">
                              <span className="sr-only">
                                {SIDEBAR_COPY.finished}
                              </span>
                            </span>{" "}
                          </>
                        )}
                        <span className="chat-folder chat-title">
                          <Escaped text={title} />
                        </span>
                      </span>
                      <span className="chat-meta">
                        <span className="chat-created">
                          {ago(activityOf(info), now)}
                          {elsewhere && (
                            <>
                              {" · "}
                              <span className="chat-where">
                                <Escaped text={folder} />
                              </span>
                            </>
                          )}
                        </span>
                        {isWaiting(info) ? (
                          <span className="state waiting">
                            {CARD_COPY.badge}
                          </span>
                        ) : unsent[info.chatId] !== undefined ? (
                          <span className="state waiting">
                            {CARD_COPY.unsent}
                          </span>
                        ) : (
                          info.state !== "idle" && (
                            <span className={`state ${info.state}`}>
                              {STATE_LABEL[info.state] ?? info.state}
                            </span>
                          )
                        )}
                      </span>
                    </Button>
                  </RowOrName>
                  <span className="row-actions">
                    <Button
                      kind="ghost"
                      className="row-more"
                      aria-label={SIDEBAR_COPY.more(escapedText(title, true))}
                      aria-haspopup="menu"
                      aria-expanded={menu?.chatId === info.chatId}
                      onClick={() => {
                        setMenu(
                          menu?.chatId === info.chatId
                            ? null
                            : { chatId: info.chatId, from: "button" },
                        );
                      }}
                    >
                      <Icon name="ellipsis" />
                    </Button>
                  </span>
                  {menu?.chatId === info.chatId && (
                    <RowMenu
                      store={store}
                      chatId={info.chatId}
                      folder={info.folder}
                      title={title}
                      from={menu.from}
                      onClose={() => {
                        setMenu(null);
                      }}
                    />
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </li>
    );
  },
  (
    { group: was, finished: had, unsent: marked, ...before },
    { group: is, finished: has, unsent: marks, ...after },
  ) =>
    was.path === is.path &&
    was.entries.length === is.entries.length &&
    was.entries.every(
      (e, i) =>
        e === is.entries[i] &&
        had[e.info.chatId] === has[e.info.chatId] &&
        marked[e.info.chatId] === marks[e.info.chatId],
    ) &&
    Object.entries(after).every(
      ([key, value]) => before[key as keyof typeof before] === value,
    ),
);

export function Sidebar({
  ref,
  store,
  over,
  onClose,
  onChosen,
  collapsed,
  setCollapsed,
}: {
  ref: (el: HTMLElement) => () => void;
  store: AppStore;
  over: boolean;
  onClose: () => void;
  onChosen: () => void;
  collapsed: ReadonlySet<string>;
  setCollapsed: (collapsed: ReadonlySet<string>) => void;
}) {
  const sidebar = useAppState(store, (s) => s.sidebar);
  const finished = useAppState(store, (s) => s.finished);
  const unsent = useAppState(store, (s) => s.unsent);
  const open = useAppState(store, (s) =>
    s.mainView.kind === "chat" || s.mainView.kind === "changes"
      ? s.openChatId
      : null,
  );
  const settings = useAppState(
    store,
    () => store.settingsProject() ?? store.serversProject(),
  );
  const memory = useAppState(store, ({ mainView: v }) =>
    v.kind !== "memory"
      ? null
      : v.scope.kind === "user"
        ? "user"
        : v.scope.projectId,
  );
  const sign = useAppState(store, ({ memory: { status } }) =>
    status?.state === "held" || status?.state === "unavailable"
      ? SIGN_COPY[status.state]
      : null,
  );
  const hasDreams = useAppState(store, (s) => s.dreams.on);
  const dreams = useAppState(store, (s) => s.mainView.kind === "dreams");
  const needs = useAppState(store, (s) =>
    needsCount(s.dreams.notes?.value.needsYou ?? []),
  );
  const connected = useAppState(store, (s) => s.connection === "connected");
  const [menu, setMenu] = useState<OpenMenu | null>(null);
  const [now, setNow] = useState(() => Date.now());
  // T4, U6: the one minute timer runs only while the window is visible, and showing it refreshes the times at once.
  useEffect(() => {
    let timer: number | undefined;
    const sync = () => {
      window.clearInterval(timer);
      timer = undefined;
      if (document.visibilityState !== "hidden") {
        setNow(Date.now());
        timer = window.setInterval(() => {
          setNow(Date.now());
        }, 60_000);
      }
    };
    sync();
    document.addEventListener("visibilitychange", sync);
    return () => {
      document.removeEventListener("visibilitychange", sync);
      window.clearInterval(timer);
    };
  }, []);
  const groups = useMemo(() => groupsOf(sidebar), [sidebar]);
  const latest = useRef({ collapsed, setCollapsed, onChosen });
  useLayoutEffect(() => {
    latest.current = { collapsed, setCollapsed, onChosen };
  });
  const toggle = useCallback((projectId: string) => {
    const next = new Set(latest.current.collapsed);
    if (!next.delete(projectId)) {
      next.add(projectId);
    }
    latest.current.setCollapsed(next);
  }, []);
  const chosen = useCallback(() => {
    latest.current.onChosen();
  }, []);
  return (
    <nav
      ref={ref}
      className={over ? "sidebar over" : "sidebar"}
      aria-label="Chats"
      onKeyDown={over ? wrapTab : undefined}
    >
      <div className="sidebar-head">
        <Button
          className="new-chat"
          disabled={!connected}
          onClick={() => {
            void store.newChat();
          }}
        >
          New chat <span className="hint">Ctrl+N</span>
        </Button>
        {over && (
          <Button
            kind="ghost"
            className="sidebar-close"
            aria-label={SIDEBAR_COPY.close}
            title={SIDEBAR_COPY.close}
            onClick={onClose}
          >
            <Icon name="x" />
          </Button>
        )}
      </div>
      <StopList
        rows=".group-head, .chat-item"
        home={SIDEBAR_HOME}
        empty={sidebarPlace}
      >
        {groups.map((group) => {
          const holds = (chatId: string | null | undefined) =>
            group.entries.some((e) => e.info.chatId === chatId);
          return (
            <ChatGroup
              key={group.projectId}
              store={store}
              group={group}
              shut={collapsed.has(group.projectId)}
              open={holds(open) ? open : null}
              settings={settings === group.projectId}
              memory={memory === group.projectId}
              connected={connected}
              finished={finished}
              unsent={unsent}
              now={now}
              menu={holds(menu?.chatId) ? menu : null}
              setMenu={setMenu}
              onToggle={toggle}
              onChosen={chosen}
            />
          );
        })}
      </StopList>
      <div className="sidebar-foot">
        <Button
          kind="ghost"
          className="memory-open"
          aria-current={memory === "user" ? "page" : undefined}
          onClick={() => {
            onChosen();
            store.openMemory({ kind: "user" });
          }}
        >
          {PAGE_COPY.memory}
          {sign !== null && (
            <>
              {" "}
              <span className="badge">{sign}</span>
            </>
          )}
        </Button>
        {hasDreams && (
          <Button
            kind="ghost"
            className="memory-open dream-open"
            aria-current={dreams ? "page" : undefined}
            onClick={() => {
              onChosen();
              store.openDreams();
            }}
          >
            {DREAM_COPY["NT7.entry"]}
            {needs > 0 && (
              <>
                {" "}
                <span className="badge">
                  {wordsText(counted("NT7.needsYou", needs))}
                </span>
              </>
            )}
          </Button>
        )}
      </div>
    </nav>
  );
}

// P2.6 Q17: a project's display name, its newest chat's folder name.
export function folderOf(store: AppStore, projectId: string): string {
  const path = projectPathOf(store, projectId);
  return path === null ? RULES_COPY.someProject : folderName(path);
}

export function projectPathOf(
  store: AppStore,
  projectId: string,
): string | null {
  return (
    groupsOf(store.getSnapshot().sidebar).find((g) => g.projectId === projectId)
      ?.path ?? null
  );
}

// A4 B4: P2.1 R6's display form starts with the rule's verdict.
function isAllowRule(rule: string): boolean {
  return rule.startsWith("allow ");
}

// R1, R2, Q17 to Q20, A4 B4: one line per project whose rules aren't ok, with the changes and Acknowledge, and C1's sentence.
export function RulesLine({
  store,
  status,
}: {
  store: AppStore;
  status: RulesStatusParams;
}) {
  const ack = useAppState(store, (s) => s.rulesAck[status.projectId]);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const project = useAppState(store, () => folderOf(store, status.projectId));
  const evidence = useAppState(store, (s) => s.autoAvailability !== "off");
  if (status.state === "unreadable") {
    return (
      <Notice kind="problem" stacked className="rules">
        {RULES_COPY.unreadableBefore}
        <code>
          <Escaped text={status.file} />
        </code>
        {RULES_COPY.unreadableAfter}
      </Notice>
    );
  }
  const stale = ack?.phase === "stale";
  return (
    <Notice kind="needs" stacked className="rules">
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
            {evidence && c.change !== "removed" && isAllowRule(c.rule) && (
              <> {AUTO_COPY.evidence}</>
            )}
          </li>
        ))}
      </ul>
      {stale && <div>{RULES_COPY.again}</div>}
      <Button
        disabled={!connected || (ack !== undefined && ack.phase !== "idle")}
        onClick={() => {
          void store.acknowledge(status.projectId);
        }}
      >
        {RULES_COPY.acknowledge}
      </Button>
      {ack?.error != null && <div className="rules-error">{ack.error}</div>}
    </Notice>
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

const LOW_CHAT_REM = 20.5;

// In a low window the card for an MCP tool takes the room of the notice above the message box (V2.6 MCP5 B4); the height is the one of the styles.
function useIsChatLow(isAsked: boolean): boolean {
  const [isLow, setIsLow] = useState(false);
  useEffect(() => {
    const chat = document.querySelector(".chat");
    if (!isAsked || chat === null || typeof ResizeObserver === "undefined") {
      return undefined;
    }
    const watch = new ResizeObserver(() => {
      const rem = parseFloat(
        getComputedStyle(document.documentElement).fontSize,
      );
      setIsLow(chat.clientHeight < LOW_CHAT_REM * rem);
    });
    watch.observe(chat);
    return () => {
      watch.disconnect();
    };
  }, [isAsked]);
  return isAsked && isLow;
}

// B5 FL1, FL2: how full the open chat is, once that matters.
function FullLabel({ store }: { store: AppStore }) {
  const full = useAppState(store, (s) =>
    s.mainView.kind !== "chat" || s.openChatId === null
      ? null
      : (s.fullness[s.openChatId] ?? null),
  );
  if (full === null) {
    return null;
  }
  const { percent, canSummarise } = full;
  return (
    <span
      className="chat-full"
      title={canSummarise ? SUMMARY_COPY.tip : SUMMARY_COPY.tipEnds}
    >
      {!canSummarise && percent >= 90
        ? SUMMARY_COPY.fullSoon(percent)
        : SUMMARY_COPY.full(percent)}
    </span>
  );
}

export function StatusLine({
  store,
  hidden,
  covered,
  narrow,
  onToggle,
}: {
  store: AppStore;
  hidden: boolean;
  covered: boolean;
  narrow: boolean;
  onToggle: () => void;
}) {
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
  const configs = useAppState(store, (s) => s.projectConfigs);
  const needs = useAppState(store, () => store.needsElsewhere());
  const hasUnsent = useAppState(store, () => store.hasUnsentElsewhere());
  const named = useAppState(store, () => store.heldShown());
  const isUnreadable = useAppState(
    store,
    (s) => s.servers.status?.state === "unreadable",
  );
  const waitsUnseen = useIsChatLow(
    useAppState(
      store,
      (s) =>
        (s.servers.status?.state === "changedOutside" ||
          s.servers.status?.state === "unreadable") &&
        s.mainView.kind === "chat" &&
        s.openChatId !== null &&
        (liveAsk(s.views[s.openChatId])?.outside ?? null) !== null,
    ),
  );
  // Claude C5 U1: the open chat's provider first.
  const provider = useAppState(store, (s) => {
    const model =
      s.openChatId === null ? null : store.picks.modelOf(s.openChatId);
    return model === null ? "gemini" : providerOf(model);
  });
  const all = PROVIDERS.flatMap(
    (id) => usage?.providers.filter((p) => p.provider === id) ?? [],
  );
  const used = all.some((p) => p.calls > 0)
    ? all.filter((p) => p.calls > 0)
    : all.slice(0, 1);
  const calls = used
    .toSorted(
      (a, b) =>
        Number(b.provider === provider) - Number(a.provider === provider),
    )
    .map((p) =>
      providerUsageCopy(
        p,
        used.length > 1 ? PROVIDER_NAME[p.provider as ProviderId] : null,
      ),
    );
  const version =
    daemon === null ? null : `daemon ${daemon.daemonVersion.semver}`;
  const folder =
    dataFolder === null || dataFolder.isDefault
      ? null
      : escapedText(dataFolder.path);
  // UI-3 NL5: what a narrow line drops or cuts stays in its tooltip.
  const whole = [
    ...calls,
    version !== null && `${version} (${daemon?.daemonVersion.buildId ?? ""})`,
    folder !== null && `Data folder: ${folder}`,
  ].filter((part) => typeof part === "string");
  return (
    <footer className="statusbar" inert={covered}>
      <div
        className={narrow ? "status-line narrow" : "status-line"}
        title={narrow ? whole.join("\n") : undefined}
      >
        <Button
          kind="ghost"
          className="sidebar-toggle"
          aria-label={hidden ? SIDEBAR_COPY.show : SIDEBAR_COPY.hide}
          title={hidden ? SIDEBAR_COPY.show : SIDEBAR_COPY.hide}
          onClick={onToggle}
        >
          <Icon name="panel-left" />
        </Button>
        {hidden && needs > 0 && (
          <Button
            kind="ghost"
            className="waiting-chats"
            onClick={() => {
              store.openNeedsElsewhere();
            }}
          >
            {hasUnsent
              ? SIDEBAR_COPY.needs(needs)
              : SIDEBAR_COPY.waiting(needs)}
          </Button>
        )}
        {waitsUnseen && (
          <Button
            kind="link"
            className="held-small"
            onClick={() => {
              store.openHeldServers();
            }}
          >
            {SERVER_COPY[isUnreadable ? "bad.lineCard" : "held.lineCard"]}
          </Button>
        )}
        <span className={`conn ${connection}`}>
          {CONNECTION_LABEL[connection] ?? connection}
        </span>
        {version !== null && (
          <span
            className="version"
            title={narrow ? undefined : daemon?.daemonVersion.buildId}
          >
            {version}
          </span>
        )}
        <FullLabel store={store} />
        {calls.length === 1 && <span className="usage">{calls[0]}</span>}
        {calls.length > 1 && (
          <span className="usage" title={narrow ? undefined : calls.join("\n")}>
            {calls.map((text) => (
              <span key={text}>{text}</span>
            ))}
          </span>
        )}
        {folder !== null && (
          <span className="badge" title={narrow ? undefined : folder}>
            Data folder: {folder}
          </span>
        )}
      </div>
      <div className="status-notices">
        {Object.values(rules).map((r) => (
          <RulesLine key={r.projectId} store={store} status={r} />
        ))}
        {Object.keys(rules).length > 0 && (
          <div className="rules-hardening">{RULES_COPY.hardening}</div>
        )}
        {Object.keys(configs)
          .filter((projectId) => projectId !== named)
          .map((projectId) => (
            <HeldConfigLine
              key={projectId}
              store={store}
              projectId={projectId}
              place="status"
            />
          ))}
        {notice === "olderDaemonBusy" && (
          <Notice
            onDismiss={() => {
              store.dismissNotice();
            }}
          >
            An older svapna daemon is busy, so the app uses it as is until its
            answers finish.
          </Notice>
        )}
        {notice === "daemonClosesWithApp" && (
          <Notice
            onDismiss={() => {
              store.dismissNotice();
            }}
          >
            Windows kept svapna's daemon tied to this app, so it will close when
            the app closes.
          </Notice>
        )}
        {warning !== null && (
          <Notice
            onDismiss={() => {
              store.dismissConfigWarning();
            }}
          >
            {warning.unreadable
              ? "config.toml couldn't be read, so every setting uses its default."
              : `Some settings in config.toml were invalid and use their defaults: ${warning.keys.join(", ")}.`}
          </Notice>
        )}
      </div>
    </footer>
  );
}
