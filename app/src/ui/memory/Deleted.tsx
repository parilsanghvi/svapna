// The deleted memories, each opening on its history (M5 DL).
import { useEffect, useRef } from "react";
import type { MemoryDeletedItem } from "../../generated/MemoryDeletedItem";
import type { MemoryVisit, PageData } from "../../model/memory";
import { DELETED_COPY, LOAD_COPY, dateCopy } from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { Button } from "../parts/Button";
import { Fold } from "../parts/Fold";
import { type Go, Sentence, Title } from "./Bits";
import { HistoryList } from "./One";

function Entry({
  store,
  visit,
  item,
  go,
}: {
  store: AppStore;
  visit: MemoryVisit;
  item: MemoryDeletedItem;
  go: Go;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const entry = visit.entries.get(item.id);
  return (
    <Fold
      line={
        <span className="memory-entry-line">
          <Title text={item.title} />{" "}
          <span className="memory-note">
            <Escaped
              text={DELETED_COPY.deleted(dateCopy(item.deleted))}
              oneLine
            />
          </span>
        </span>
      }
      open={visit.opened.has(item.id)}
      onToggle={() => {
        store.memory.toggleEntry(item.id);
      }}
    >
      <div className="memory-under">
        {entry?.history != null ? (
          <HistoryList
            scope={visit.scope}
            id={item.id}
            title={item.title}
            history={entry.history}
            go={go}
          />
        ) : (
          (entry === undefined || entry.phase === "reading") && (
            <p className="memory-note">{LOAD_COPY.loading}</p>
          )
        )}
        {entry?.error != null && (
          <div className="memory-bar">
            <Sentence words={entry.error} />
            <Button
              disabled={!connected}
              onClick={() => {
                void store.memory.readEntry(item.id);
              }}
            >
              {LOAD_COPY.again}
            </Button>
          </div>
        )}
      </div>
    </Fold>
  );
}

export function DeletedList({
  store,
  visit,
  deleted,
  go,
}: {
  store: AppStore;
  visit: MemoryVisit;
  deleted: NonNullable<PageData["deleted"]>;
  go: Go;
}) {
  const list = useRef<HTMLUListElement>(null);
  const wanted = visit.page.kind === "deleted" ? visit.page.id : null;
  const at = deleted.items.findIndex((i) => i.id === wanted);
  const arrive = useRef(visit.from === null);
  // DL3, P-S23: opened by a link, the list opens at that entry.
  useEffect(() => {
    if (arrive.current && at >= 0) {
      arrive.current = false;
      list.current?.children[at]?.querySelector("button")?.focus();
    }
  }, [at]);
  return (
    <>
      {deleted.missing && <p>{LOAD_COPY.gone}</p>}
      <p className="memory-lead">{DELETED_COPY.lead}</p>
      {deleted.items.length === 0 ? (
        <p>{DELETED_COPY.empty}</p>
      ) : (
        <ul ref={list} className="memory-plain memory-deleted">
          {deleted.items.map((item) => (
            <li key={item.id}>
              <Entry store={store} visit={visit} item={item} go={go} />
            </li>
          ))}
        </ul>
      )}
      {deleted.more && <p className="memory-note">{DELETED_COPY.cut}</p>}
    </>
  );
}
