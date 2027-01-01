// The deleted memories, each opening on its history (M5 DL).
import { useEffect, useRef } from "react";
import type { MemoryDeletedItem } from "../../generated/MemoryDeletedItem";
import { type MemoryVisit, type PageData, formPage } from "../../model/memory";
import { DELETED_COPY, LOAD_COPY, dateCopy } from "../../model/memoryCopy";
import { WRITE_COPY } from "../../model/memoryFormCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { Button } from "../parts/Button";
import { Fold } from "../parts/Fold";
import { StopList } from "../parts/StopList";
import { type Go, Sentence, Title } from "./Bits";
import { HistoryList } from "./One";
import { UnsavedMark, useDraft, useOffline, useWriteOff } from "./Writes";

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
  const offline = useOffline(store);
  const entry = visit.entries.get(item.id);
  const page = formPage("restore", item.id);
  const draft = useDraft(store, visit, page);
  const { off, about } = useWriteOff(store);
  const waits = off && draft === null;
  return (
    <Fold
      line={
        <span className="memory-entry-line">
          <Title text={item.title} />{" "}
          <span className="memory-marks">
            {draft !== null && <UnsavedMark />}
            <span className="memory-mark">
              <Escaped
                text={DELETED_COPY.deleted(dateCopy(item.deleted))}
                oneLine
              />
            </span>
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
              aria-describedby={offline}
              onClick={() => {
                void store.memory.readEntry(item.id);
              }}
            >
              {LOAD_COPY.again}
            </Button>
          </div>
        )}
        <div className="memory-bar">
          <Button
            data-from={`restore:${item.id}`}
            disabled={waits}
            aria-describedby={waits ? about : undefined}
            onClick={() => {
              go(visit.scope, page, `restore:${item.id}`, item.title);
            }}
          >
            {WRITE_COPY.restore}
          </Button>
        </div>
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
        <StopList list={list} className="memory-plain memory-deleted">
          {deleted.items.map((item) => (
            <li key={item.id}>
              <Entry store={store} visit={visit} item={item} go={go} />
            </li>
          ))}
        </StopList>
      )}
      {deleted.more && <p className="memory-note">{DELETED_COPY.cut}</p>}
    </>
  );
}
