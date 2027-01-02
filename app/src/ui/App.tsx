// The window: sidebar, the open chat, the status line, and the cards (P1.6 S1).
import { useEffect, useRef, useState } from "react";
import { type AppStore, useAppState } from "../model/store";
import {
  DELETE_COPY,
  DROP_COPY,
  ONBOARDING_COPY,
  START_COPY,
} from "../model/copy";
import { escapedText } from "../model/escape";
import { visitNow } from "../model/dreams";
import { liveAsk } from "../model/chat";
import { visitOf } from "../model/memory";
import { ConnectionCards, DeleteCard, ProjectAskCard } from "./Cards";
import { ApiKeysCard, KeyCard } from "./KeyCards";
import { Escaped } from "./AskCard";
import { AutoNoticeCard } from "./AutoNotice";
import { useFadeOnArrival, useLiveSpan } from "./arrivals";
import { CopyButton, WorkspaceLine } from "./Workspace";
import { Sidebar, StatusLine, chatTitle } from "./Chrome";
import { Composer, QueuedList } from "./Composer";
import { DraftForm } from "./DraftForm";
import { HeldConfigLine } from "./HeldConfig";
import { OnboardingBar, SetupCard } from "./Onboarding";
import { Button } from "./parts/Button";
import { Icon } from "./parts/Icon";
import { Notice } from "./parts/Notice";
import { Palette } from "./Palette";
import { ChangesPage } from "./ChangesPage";
import { SearchPage } from "./SearchPage";
import { KeysCard, useAppKeys } from "./Keys";
import { HeldServersLine } from "./servers/HeldLine";
import { ServersPage } from "./servers/Page";
import { SettingsPage } from "./Settings";
import { UsagePage } from "./usage/Page";
import { ChatRows } from "./Rows";
import { ChatConsent, DreamPickCard } from "./dreams/Consent";
import { DreamDialogs } from "./dreams/Dialogs";
import { DreamNote } from "./dreams/Note";
import { DreamsPage } from "./dreams/Page";
import { MemoryChatNotice } from "./memory/ChatNotice";
import { MemoryPage } from "./memory/Page";
import { OFFLINE_ID } from "./memory/Writes";
import { useSidebarFrame } from "./slide";
import { Announcer } from "./Live";

const GIT_WARNING: Record<string, string> = {
  gitMissing:
    "git isn't installed, so svapna treats this folder as a plain folder.",
  gitRefused: "git refused this folder, so svapna treats it as a plain folder.",
  notLocal:
    "This project's git data leads somewhere svapna doesn't follow, so svapna treats it as a plain folder.",
};

// pol3 CE6: a path too long for its place loses its middle, never its drive or the folder's name.
function ChatPath({ path }: { path: string }) {
  const at = Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"), 0);
  const first = Math.min(Math.max(path.search(/[\\/]/), 0), at);
  return (
    <span className="mono chat-path" title={escapedText(path)}>
      <span className="path-drive">
        <Escaped text={path.slice(0, first)} oneLine />
      </span>
      <span className="path-middle">
        <bdi dir="ltr">
          <Escaped text={path.slice(first, at)} oneLine />
        </bdi>
      </span>
      <span className="path-end">
        <Escaped text={path.slice(at)} oneLine />
      </span>
    </span>
  );
}

function ChatPane({ store, chatId }: { store: AppStore; chatId: string }) {
  const info = useAppState(store, (s) => s.sidebar[chatId]?.info);
  const warning = useAppState(store, (s) =>
    info === undefined ? undefined : s.folderWarnings[info.folder],
  );
  const queueNotice = useAppState(
    store,
    (s) => s.views[chatId]?.queueNotice ?? false,
  );
  const pane = useRef<HTMLElement>(null);
  const span = useLiveSpan(store, chatId);
  const held = useAppState(store, (s) => {
    const config = s.projectConfigs[info?.projectId ?? ""];
    return config !== undefined && config.status.state !== "ok";
  });
  useFadeOnArrival(span, queueNotice, () =>
    pane.current?.querySelector(".before-composer > .notice:not(.held-line)"),
  );
  useFadeOnArrival(span, held, () =>
    pane.current?.querySelector(".held-line:not(.held-servers)"),
  );
  const connected = useAppState(store, (s) => s.connection === "connected");
  const deleted = useAppState(store, (s) => s.views[chatId]?.deleted ?? false);
  const installing = useAppState(store, () => store.installing(chatId));
  const state = info?.state ?? null;
  const onboarding = info?.kind === "onboarding";
  // O7 H7: an onboarding chat can be stopped while its clone is still being made.
  const starting = useAppState(
    store,
    () => onboarding && store.isPreparing(chatId),
  );

  // The card for an MCP tool gets the room of the message box in a low window (V2.6 MCP5).
  const asksOutside = useAppState(
    store,
    (s) => (liveAsk(s.views[chatId])?.outside ?? null) !== null,
  );

  const checking = useAppState(
    store,
    (s) => s.workspaces[chatId]?.catchingUp === true,
  );

  // M5 SN4: a plain chat with no task yet.
  const fresh = useAppState(store, () => store.isNewChat(chatId));

  // S6, O9 I1: Esc anywhere in the chat stops a running answer or install; an open card handles Esc first.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.isComposing || e.repeat) {
        return;
      }
      if (deleted) {
        return;
      }
      if (installing) {
        void store.stopInstall(chatId);
      } else if (
        state === "running" ||
        state === "interrupted" ||
        starting ||
        checking
      ) {
        void store.cancel(chatId);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [store, chatId, state, deleted, installing, starting, checking]);

  if (deleted) {
    return (
      <section className="chat">
        <div className="empty">
          <h1 tabIndex={-1}>{DELETE_COPY.deleted}</h1>
        </div>
      </section>
    );
  }

  return (
    <section ref={pane} className="chat">
      <header className="chat-header">
        <div className="chat-header-inner">
          {onboarding ? (
            <h1 className="chat-name" tabIndex={-1}>
              {ONBOARDING_COPY.chat}
            </h1>
          ) : (
            <h1 className="sr-only" tabIndex={-1}>
              <Escaped text={chatTitle(info)} oneLine />
            </h1>
          )}
          <ChatPath path={info?.folder ?? ""} />
          {info !== undefined && (
            <Button
              className="new-here"
              aria-label="Another chat in this folder"
              title="New chat in this folder (Ctrl+Shift+N)"
              disabled={!connected}
              onClick={() => {
                void store.newChatIn(info.folder);
              }}
            >
              <Icon name="plus" />
            </Button>
          )}
          {warning !== undefined && (
            <span className="header-notice">
              {GIT_WARNING[warning.state] ?? ""}
            </span>
          )}
          <WorkspaceLine store={store} chatId={chatId} />
        </div>
      </header>
      <ChatRows store={store} chatId={chatId} />
      <div className="before-composer">
        {queueNotice && (
          <Notice
            onDismiss={() => {
              store.dismissQueueNotice(chatId);
            }}
          >
            Queued messages for this chat couldn't be read and were set aside.
          </Notice>
        )}
        {info !== undefined && (
          <HeldConfigLine
            store={store}
            projectId={info.projectId}
            place="pane"
          />
        )}
        {info !== undefined && (
          <HeldServersLine store={store} projectId={info.projectId} />
        )}
        {fresh && <MemoryChatNotice store={store} />}
        <SetupCard store={store} chatId={chatId} />
        <ChatConsent store={store} chatId={chatId} />
        {!onboarding && <QueuedList store={store} chatId={chatId} />}
      </div>
      <div className={asksOutside ? "below-rows with-out-card" : "below-rows"}>
        {info !== undefined && onboarding ? (
          <OnboardingBar
            store={store}
            chatId={chatId}
            projectId={info.projectId}
            active={state === "running" || starting}
          />
        ) : (
          <Composer key={chatId} store={store} chatId={chatId} />
        )}
      </div>
      {!onboarding && (
        <div className="note-place">
          <DreamNote store={store} chatId={chatId} />
        </div>
      )}
    </section>
  );
}

// UI-1 NC1; after a page or a form closes to it, its heading takes focus (SP1).
function StartScreen({ store, focus }: { store: AppStore; focus: boolean }) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const deleted = useAppState(store, (s) => s.draftDeleted);
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (focus) {
      heading.current?.focus();
    }
  }, [focus]);
  return (
    <>
      <div className="empty start">
        {deleted && <p role="status">{DELETE_COPY.deleted}</p>}
        <h1 ref={heading} tabIndex={-1}>
          {START_COPY.title}
        </h1>
        <p>{START_COPY.line}</p>
        <Button
          kind="primary"
          disabled={!connected}
          onClick={() => {
            void store.newChat();
          }}
        >
          New chat <span className="hint">Ctrl+N</span>
        </Button>
        <p className="hint">{START_COPY.keys}</p>
      </div>
      <div className="before-composer">
        <MemoryChatNotice store={store} />
        <DreamNote store={store} chatId={null} />
      </div>
    </>
  );
}

// B1 DR3, DR4: seen while a drop would count; a dialog that opens meanwhile ends it.
function DropLayer({ onEnd }: { onEnd: () => void }) {
  const end = useRef(onEnd);
  end.current = onEnd;
  useEffect(() => {
    const look = new MutationObserver(() => {
      if (document.querySelector("dialog[open]") !== null) {
        end.current();
      }
    });
    look.observe(document.body, {
      subtree: true,
      childList: true,
      attributeFilter: ["open"],
    });
    return () => {
      look.disconnect();
    };
  }, []);
  return (
    <div className="drop-layer" aria-hidden="true" onPointerMove={onEnd}>
      <p>{DROP_COPY.layer}</p>
    </div>
  );
}

export function App({ store }: { store: AppStore }) {
  const open = useAppState(store, (s) => s.openChatId);
  const settings = useAppState(store, () => store.settingsProject());
  const form = useAppState(store, (s) =>
    s.mainView.kind === "onboardingForm" ? s.onboardingForm : null,
  );
  const servers = useAppState(store, () => store.serversProject());
  const memory = useAppState(store, (s) => s.mainView.kind === "memory");
  const dreams = useAppState(store, (s) => s.mainView.kind === "dreams");
  const search = useAppState(store, (s) => s.mainView.kind === "search");
  const changes = useAppState(store, (s) => s.mainView.kind === "changes");
  const usage = useAppState(store, (s) => s.mainView.kind === "usage");
  const connection = useAppState(store, (s) => s.connection);
  const banner = useAppState(store, (s) => s.banner);
  const deleteNotice = useAppState(store, (s) => s.deleteNotice);
  const dragged = useAppState(store, (s) => s.folderDrag);

  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(new Set());
  const view = useAppState(store, (s) =>
    s.mainView.kind === "chat"
      ? `chat:${s.openChatId ?? ""}:${String(s.composerFocus)}`
      : s.mainView.kind === "memory"
        ? `memory:${String(visitOf(s.memory)?.key)}`
        : s.mainView.kind === "dreams"
          ? `dreams:${String(visitNow(s.dreams)?.key)}`
          : s.mainView.kind === "search" ||
              s.mainView.kind === "changes" ||
              s.mainView.kind === "usage"
            ? s.mainView.kind
            : `${s.mainView.kind}:${s.mainView.projectId}`,
  );
  const side = useSidebarFrame(view);
  const [isListOpen, setIsListOpen] = useState(false);
  const [isPaletteOpen, setIsPaletteOpen] = useState(false);
  useAppKeys(
    store,
    collapsed,
    () => {
      setIsListOpen(true);
    },
    () => {
      setIsPaletteOpen(true);
    },
  );
  const toggleSidebar = useRef(side.toggle);
  toggleSidebar.current = side.toggle;

  const fromPage = useRef(false);
  const page =
    settings !== null ||
    servers !== null ||
    form !== null ||
    memory ||
    dreams ||
    search ||
    changes ||
    usage;
  useEffect(() => {
    fromPage.current = page;
  }, [page]);

  useEffect(() => {
    void store.start();
  }, [store]);

  // V2.5 D10b NT1: the note is read again when the window comes to the front.
  useEffect(() => {
    const onFocus = () => {
      store.dreaming.onFront();
    };
    window.addEventListener("focus", onFocus);
    return () => {
      window.removeEventListener("focus", onFocus);
    };
  }, [store]);

  // Ctrl+N starts a new chat (S2), Ctrl+Shift+N one in the open chat's folder (F3); the store ignores both while not connected. Ctrl+J opens the chat waiting longest (P2.6 P7), never WebView2's downloads. Ctrl+S never opens the browser's own save (UI-1 SP4). Ctrl+B hides or shows the sidebar (UI-1 SB1).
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
      if (
        e.ctrlKey &&
        !e.altKey &&
        !e.shiftKey &&
        !e.metaKey &&
        e.key.toLowerCase() === "b" &&
        !e.isComposing
      ) {
        e.preventDefault();
        if (!e.repeat && document.querySelector("dialog[open]") === null) {
          toggleSidebar.current();
        }
        return;
      }
      if (e.ctrlKey && !e.altKey && e.key.toLowerCase() === "s") {
        e.preventDefault();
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
    <div className={side.shown && !side.over ? "app" : "app no-sidebar"}>
      <div ref={side.mark} className="rem-mark" aria-hidden="true" />
      <Announcer store={store} />
      {dragged && connection === "connected" && (
        <DropLayer
          onEnd={() => {
            store.endDrag();
          }}
        />
      )}
      {side.over && (
        <div ref={side.layer} className="under-sidebar" onClick={side.close} />
      )}
      {side.shown && (
        <Sidebar
          ref={side.nav}
          store={store}
          over={side.over}
          onClose={side.close}
          onChosen={side.chosen}
          collapsed={collapsed}
          setCollapsed={setCollapsed}
        />
      )}
      <main className="main" inert={side.over}>
        {connection === "reconnecting" && (
          <Notice textId={OFFLINE_ID}>Reconnecting…</Notice>
        )}
        {banner !== null && (
          <Notice
            kind="problem"
            onDismiss={() => {
              store.dismissBanner();
            }}
          >
            {banner}
          </Notice>
        )}
        {deleteNotice !== null && (
          <Notice
            onDismiss={() => {
              store.dismissDeleteNotice();
            }}
          >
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
                <CopyButton text={deleteNotice.path} />
              </>
            )}
          </Notice>
        )}
        {settings !== null ? (
          <SettingsPage key={settings} store={store} projectId={settings} />
        ) : servers !== null ? (
          <ServersPage key={servers} store={store} projectId={servers} />
        ) : form !== null ? (
          <DraftForm
            key={`${form.draft.chatId}:${String(form.draft.seq)}`}
            store={store}
            form={form}
          />
        ) : memory ? (
          <MemoryPage store={store} />
        ) : dreams ? (
          <DreamsPage store={store} />
        ) : search ? (
          <SearchPage store={store} />
        ) : changes ? (
          <ChangesPage store={store} />
        ) : usage ? (
          <UsagePage store={store} />
        ) : open === null ? (
          <StartScreen store={store} focus={fromPage.current} />
        ) : (
          <ChatPane store={store} chatId={open} />
        )}
      </main>
      <StatusLine
        store={store}
        hidden={!side.shown}
        covered={side.over}
        narrow={side.narrow}
        onToggle={side.toggle}
      />
      <ConnectionCards store={store} />
      <KeyCard store={store} />
      <ApiKeysCard store={store} />
      <DreamPickCard store={store} />
      <ProjectAskCard store={store} />
      <DeleteCard store={store} />
      <DreamDialogs store={store} />
      <AutoNoticeCard store={store} />
      {isListOpen && (
        <KeysCard
          onClose={() => {
            setIsListOpen(false);
          }}
        />
      )}
      {isPaletteOpen && (
        <Palette
          store={store}
          onClose={() => {
            setIsPaletteOpen(false);
          }}
          toggleSidebar={side.toggle}
        />
      )}
    </div>
  );
}
