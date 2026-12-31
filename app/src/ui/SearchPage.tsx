// The search over all chats and its results, grouped by chat (B2 SE1, SE3, SE6).
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { FoundChat } from "../generated/FoundChat";
import type { FoundLine } from "../generated/FoundLine";
import { DELETE_COPY } from "../model/copy";
import { MOST_QUERY } from "../model/finds";
import { SEARCH_COPY, chatsCopy, lineParts } from "../model/search";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { covered } from "./Cards";
import { activityOf, ago, chatTitle, folderName } from "./Chrome";
import { isPlainEsc } from "./memory/keep";
import { TextBox } from "./parts/Field";
import { Button } from "./parts/Button";
import { StopList } from "./parts/StopList";

const keyOf = (chatId: string, seq: number | null) =>
  `${chatId}:${seq === null ? "" : String(seq)}`;

function Line({ line, onChoose }: { line: FoundLine; onChoose: () => void }) {
  return (
    <Button kind="ghost" className="search-line" onClick={onChoose}>
      {line.byUser ? SEARCH_COPY.you : SEARCH_COPY.svapna}
      {lineParts(line).map(({ text, isFind }, i) =>
        isFind ? (
          <mark key={i}>
            <Escaped text={text} oneLine />
          </mark>
        ) : (
          <Escaped key={i} text={text} oneLine />
        ),
      )}
    </Button>
  );
}

function Chat({
  store,
  chat,
  now,
  onChoose,
}: {
  store: AppStore;
  chat: FoundChat;
  now: number;
  onChoose: (hit: FoundLine | null) => void;
}) {
  const info = useAppState(store, (s) => s.sidebar[chat.chatId]?.info);
  if (info === undefined) {
    return (
      <li>
        <p className="search-gone">{DELETE_COPY.deleted}</p>
      </li>
    );
  }
  return (
    <li>
      <h2 data-from={keyOf(chat.chatId, null)}>
        <Button
          kind="ghost"
          className="search-chat"
          onClick={() => {
            onChoose(null);
          }}
        >
          <Escaped text={chatTitle(info)} oneLine />
        </Button>
      </h2>
      <p className="search-where">
        <Escaped text={folderName(info.folder)} oneLine />
        {" \u00b7 "}
        {ago(activityOf(info), now)}
      </p>
      {chat.hits.map((hit) => (
        <div key={hit.seq} data-from={keyOf(chat.chatId, hit.seq)}>
          <Line
            line={hit}
            onChoose={() => {
              onChoose(hit);
            }}
          />
        </div>
      ))}
      {chat.more && <p className="search-where">{SEARCH_COPY.more}</p>}
    </li>
  );
}

export function SearchPage({ store }: { store: AppStore }) {
  const search = useAppState(store, (s) => s.search);
  const page = useRef<HTMLElement>(null);
  const box = useRef<HTMLInputElement>(null);
  const [now] = useState(() => Date.now());
  const arrival = useRef(search);
  useLayoutEffect(() => {
    const { from = null, scroll = 0 } = arrival.current ?? {};
    const line = [
      ...(page.current?.querySelectorAll<HTMLElement>("[data-from]") ?? []),
    ].find((el) => el.dataset.from === from);
    if (from !== null && line !== undefined && page.current !== null) {
      page.current.scrollTop = scroll;
      line.querySelector("button")?.focus({ preventScroll: true });
    } else {
      box.current?.focus();
    }
  }, []);
  // SE3: the first Esc stops a search, the next one leaves.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!isPlainEsc(e) || covered()) {
        return;
      }
      e.preventDefault();
      e.stopImmediatePropagation();
      if (store.getSnapshot().search?.phase === "running") {
        store.stopSearch();
      } else {
        store.leaveSearch();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [store]);
  if (search === null) {
    return null;
  }
  const { text, phase, result, error } = search;
  const isRunning = phase === "running";
  return (
    <section ref={page} className="search-page">
      <div className="search-inner">
        <Button
          kind="ghost"
          className="back flush"
          onClick={() => {
            store.leaveSearch();
          }}
        >
          {SEARCH_COPY.back}
        </Button>
        <div className="search-top">
          <h1>{SEARCH_COPY.title}</h1>
          <span role="status">
            {isRunning
              ? SEARCH_COPY.searching
              : result !== null &&
                (result.chats.length > 0 || result.stopped) &&
                chatsCopy(result)}
          </span>
          {isRunning && (
            <Button
              onClick={() => {
                store.stopSearch();
              }}
            >
              {SEARCH_COPY.stop}
            </Button>
          )}
        </div>
        <form
          role="search"
          className="search-box"
          onSubmit={(e) => {
            e.preventDefault();
            void store.runSearch();
          }}
        >
          <TextBox
            ref={box}
            value={text}
            maxLength={MOST_QUERY}
            aria-label={SEARCH_COPY.words}
            onChange={(e) => {
              store.setSearchText(e.target.value);
            }}
          />
          <Button kind="primary" submit>
            {SEARCH_COPY.search}
          </Button>
        </form>
        {error !== null && (
          <p role="alert" className="search-wrong">
            {error}
          </p>
        )}
        {result !== null && (
          <>
            {result.chats.length === 0 && !result.stopped && (
              <p role="status">{SEARCH_COPY.none}</p>
            )}
            <StopList rows="[data-from]" className="search-found">
              {result.chats.map((chat) => (
                <Chat
                  key={chat.chatId}
                  store={store}
                  chat={chat}
                  now={now}
                  onChoose={(hit) => {
                    store.openFound(
                      chat.chatId,
                      hit,
                      keyOf(chat.chatId, hit?.seq ?? null),
                      page.current?.scrollTop ?? 0,
                    );
                  }}
                />
              ))}
            </StopList>
            {result.unread > 0 && (
              <p className="search-where">
                {SEARCH_COPY.unread(result.unread)}
              </p>
            )}
            <p className="search-where">{SEARCH_COPY.tools}</p>
          </>
        )}
      </div>
    </section>
  );
}
