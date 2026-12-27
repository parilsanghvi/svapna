// What svapna did in the night, above the message box until the user has seen it (V2.5 D10b NT).
import { useEffect, useId, useLayoutEffect, useMemo, useRef } from "react";
import { liveAsk } from "../../model/chat";
import { DREAM_COPY, say, tell } from "../../model/dreamCopy";
import { type NoteCard, nightCopy, noteCard } from "../../model/dreamNote";
import { wordsText } from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { fallbackFocus } from "../Cards";
import { Sentence } from "../memory/Bits";
import { useFocusKept } from "../memory/keep";
import { Button } from "../parts/Button";
import { Icon } from "../parts/Icon";
import { Act, Lines, useAsked } from "./parts";

function Card({
  store,
  card,
  chatId,
}: {
  store: AppStore;
  card: NoteCard;
  chatId: string | null;
}) {
  const undo = useAppState(store, (s) => s.dreams.undo);
  const back = useAppState(store, (s) => s.dreams.noteFocus);
  const notes = useAppState(store, (s) => s.dreams.notes?.value.notes);
  const said = useAppState(store, (s) => s.dreams.undoSaid);
  const heading = useRef<HTMLHeadingElement>(null);
  const place = useRef<HTMLElement>(null);
  const titleId = useId();
  const kept = useFocusKept(heading, true);
  const { newest, runs, announce } = card;
  const spoken = wordsText(announce);
  useAsked(store, { heading });

  useEffect(() => {
    store.dreaming.noteShown(newest.run, spoken);
  }, [store, newest.run, spoken]);

  // NT2: back from what a line opened, to that line, else the one after it.
  useEffect(() => {
    if (back === null) {
      return;
    }
    const all = [
      ...(place.current?.querySelectorAll<HTMLElement>("[data-from]") ?? []),
    ];
    const rows = [...(place.current?.querySelectorAll("li") ?? [])];
    const next = rows
      .slice(back.index)
      .map((li) => li.querySelector("button"))
      .find((b) => b !== null);
    (
      all.find((el) => el.dataset.from === back.key) ??
      next ??
      heading.current
    )?.focus();
    store.dreaming.noteFocused();
  }, [store, back]);

  // NT1: when it steps aside for another card, the focus isn't lost with it.
  useLayoutEffect(() => {
    const el = place.current;
    return () => {
      if (el?.contains(document.activeElement) === true) {
        queueMicrotask(() => {
          if (document.activeElement === document.body) {
            fallbackFocus()?.focus();
          }
        });
      }
    };
  }, []);

  const undone =
    undo !== null && runs.includes(undo.run)
      ? notes?.find((n) => n.run === undo.run)
      : undefined;
  return (
    <section
      ref={place}
      className="panel needs dream-card dream-note"
      aria-labelledby={titleId}
      {...kept}
    >
      <div className="dream-note-head">
        <h2 ref={heading} id={titleId} className="panel-title" tabIndex={-1}>
          <Sentence words={card.title} />
        </h2>
      </div>
      {said !== null && <p className="memory-note">{DREAM_COPY[said]}</p>}
      <Lines
        lines={card.lines}
        onGo={(target, line, index) => {
          store.fromNote(target, line.key, index);
        }}
      />
      {card.more > 0 && (
        <p className="memory-note">{tell("NT2.more", card.more)}</p>
      )}
      <div className="actions">
        <Button
          onClick={() => {
            store.dreaming.closeNote(newest);
            store.openDreams();
          }}
        >
          {DREAM_COPY["NT2.seeAll"]}
        </Button>
        {undone !== undefined && (
          <Act
            store={store}
            kind="ghost"
            onClick={() => {
              store.dreaming.askUndo();
            }}
          >
            <Sentence words={say("NT4.undo", nightCopy(undone.at))} />
          </Act>
        )}
      </div>
      {card.cost.map((words, i) => (
        <p key={i} className="memory-note">
          <Sentence words={words} />
        </p>
      ))}
      <Button
        kind="ghost"
        className="dream-x"
        aria-label={DREAM_COPY["NT2.close"]}
        onClick={() => {
          store.dreaming.closeNote(newest);
          if (chatId === null) {
            fallbackFocus()?.focus();
          } else {
            store.dreaming.toMessageBox();
          }
        }}
      >
        <Icon name="x" />
      </Button>
    </section>
  );
}

// `chatId` is null on the start screen.
export function DreamNote({
  store,
  chatId,
}: {
  store: AppStore;
  chatId: string | null;
}) {
  const isOn = useAppState(store, (s) => s.dreams.on);
  const notes = useAppState(store, (s) => s.dreams.notes);
  const closed = useAppState(store, (s) => s.dreams.closed);
  // NT1: one card at a time, and this one comes last.
  const waits = useAppState(
    store,
    (s) =>
      chatId !== null &&
      (liveAsk(s.views[chatId]) !== null ||
        store.setupCard(chatId) !== null ||
        store.asksForDreams(chatId)),
  );
  const card = useMemo(
    () => (notes === null ? null : noteCard(notes.value, notes.readAt, closed)),
    [notes, closed],
  );
  return !isOn || waits || card === null ? null : (
    <Card store={store} card={card} chatId={chatId} />
  );
}
