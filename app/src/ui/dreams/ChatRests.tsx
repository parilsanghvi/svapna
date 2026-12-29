// What a chat's delete dialog says of the memories and items that rest on the chat (V2.5 D10b DD1).
import { type ReactNode, useState } from "react";
import type { ChatDeletePreviewResult } from "../../generated/ChatDeletePreviewResult";
import { DREAM_COPY, type DreamKey, counted } from "../../model/dreamCopy";
import type { AppStore, DeleteAsk } from "../../model/store";
import { wordsText } from "../../model/memoryCopy";
import { Escaped } from "../AskCard";
import { Title } from "../memory/Bits";
import { Tick } from "../parts/Field";
import { Failed, FoldHead, Loading, Mark, Scope } from "./parts";

const IN_VIEW: readonly string[] = ["notTicked", "history"];

const staysKey = (word: string): DreamKey | null => {
  const key = `DD1.stays.${word}`;
  return key in DREAM_COPY ? (key as DreamKey) : null;
};

function Boxes<T extends { id: string }>({
  store,
  title,
  list,
  ask,
  rows,
  row,
}: {
  store: AppStore;
  title: DreamKey;
  list: "memories" | "items";
  ask: DeleteAsk;
  rows: readonly T[];
  row: (one: T) => ReactNode;
}) {
  return rows.length === 0 ? null : (
    <>
      <h3>{DREAM_COPY[title]}</h3>
      <ul className="memory-plain dream-ticks">
        {rows.map((one) => {
          const isOn = ask[list].has(one.id);
          return (
            <li key={one.id}>
              <Tick
                checked={isOn}
                disabled={ask.busy}
                onChange={() => {
                  store.tickDelete(list, one.id, !isOn);
                }}
              >
                <span>{row(one)}</span>
              </Tick>
            </li>
          );
        })}
      </ul>
    </>
  );
}

function Rests({
  store,
  ask,
  preview,
}: {
  store: AppStore;
  ask: DeleteAsk;
  preview: ChatDeletePreviewResult;
}) {
  const [isOpen, setOpen] = useState(false);
  const { memories, items, goes, left } = preview;
  const hasList = memories.length + items.length > 0;
  if (!hasList && goes.benched + goes.candidates === 0) {
    return null;
  }
  const stays = preview.stays.filter((word) => word !== "notTicked" || hasList);
  const words = (isInView: boolean): string[] =>
    stays.flatMap((word) => {
      const key = staysKey(word);
      return key !== null && IN_VIEW.includes(word) === isInView
        ? [DREAM_COPY[key]]
        : [];
    });
  const [shown, folded] = [words(true), words(false)];
  const going = [
    ...(goes.benched > 0 ? [counted("DD1.goes.checked", goes.benched)] : []),
    ...(goes.candidates > 0
      ? [counted("DD1.goes.collected", goes.candidates)]
      : []),
  ].map(wordsText);
  return (
    <>
      {hasList && <p>{DREAM_COPY["DD1.lead"]}</p>}
      <Boxes
        store={store}
        title="DD1.memories"
        list="memories"
        ask={ask}
        rows={memories}
        row={({ title, scope, stale }) => (
          <>
            {title === null ? (
              DREAM_COPY["NT2.untitled"]
            ) : (
              <Title text={title} />
            )}{" "}
            <span className="memory-note">
              · <Scope store={store} scope={scope} />
            </span>
            {stale && (
              <>
                {" "}
                <Mark isStale>{DREAM_COPY["MP3.stale"]}</Mark>
              </>
            )}
          </>
        )}
      />
      {left > 0 && (
        <p className="memory-note">
          {wordsText(counted("DD1.notListed", left))}
        </p>
      )}
      <Boxes
        store={store}
        title="DD1.items"
        list="items"
        ask={ask}
        rows={items}
        row={({ text }) => <Escaped text={text} />}
      />
      {going.length > 0 && <p>{going.join(" ")}</p>}
      {shown.length > 0 && <p>{shown.join(" ")}</p>}
      {folded.length > 0 && (
        <FoldHead
          isOpen={isOpen}
          onToggle={() => {
            setOpen(!isOpen);
          }}
        >
          {DREAM_COPY["DD1.stays.title"]}
        </FoldHead>
      )}
      {isOpen && (
        <ul className="memory-plain memory-dots">
          {folded.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      )}
    </>
  );
}

export function ChatRests({ store, ask }: { store: AppStore; ask: DeleteAsk }) {
  switch (ask.phase) {
    case "reading":
      return <Loading />;
    case "missing":
      return <p>{DREAM_COPY["DD1.listMissing"]}</p>;
    case "failed":
      return (
        <Failed
          store={store}
          words={DREAM_COPY["DD1.listFailed"]}
          onAgain={() => {
            void store.readDeletePreview();
          }}
        />
      );
    case "ready":
      return ask.preview === null ? null : (
        <Rests store={store} ask={ask} preview={ask.preview} />
      );
  }
}
