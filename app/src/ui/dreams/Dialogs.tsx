// The three questions of the dream screens: undoing a night, saying that something is wrong, and starting fresh (V2.5 D10b NT4, NT5, RU6).
import { type ReactNode, useEffect, useId, useRef } from "react";
import type { MemoryRef } from "../../generated/MemoryRef";
import { DREAM_COPY, type DreamKey, say, tell } from "../../model/dreamCopy";
import { nightCopy } from "../../model/dreamNote";
import type { DreamDialog, DreamsState } from "../../model/dreams";
import { NODE_COPY, type Words } from "../../model/memoryCopy";
import { ROOT } from "../../model/memoryDrafts";
import { REMOVE_COPY } from "../../model/memoryFormCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Card } from "../Cards";
import { CutList, Sentence, Title } from "../memory/Bits";
import { DIALOG_CUT, RefName } from "../memory/DeleteDialog";
import { Button } from "../parts/Button";
import { Choice } from "../parts/Field";
import { Act, Failed, Loading } from "./parts";

type Of<K extends DreamDialog["kind"]> = Extract<DreamDialog, { kind: K }>;

const ROWS = 200;

function Question({
  store,
  title,
  press,
  off = false,
  why,
  changed = 0,
  error,
  isShut = false,
  onPress,
  children,
}: {
  store: AppStore;
  title: string;
  press: DreamKey;
  off?: boolean;
  why?: DreamKey | undefined;
  changed?: number;
  error: DreamKey | null;
  // RU6: neither button works while the answer is on its way.
  isShut?: boolean;
  onPress: () => void;
  children: ReactNode;
}) {
  const cancel = useRef<HTMLButtonElement>(null);
  const whyId = useId();
  const seen = useRef(changed);
  useEffect(() => {
    if (seen.current !== changed) {
      seen.current = changed;
      cancel.current?.focus();
    }
  }, [changed]);
  const close = () => {
    if (!isShut) {
      store.dreaming.closeDialog();
    }
  };
  return (
    <Card title={title} initialFocus={cancel} onClose={close}>
      <div className="memory-dialog-body">
        {changed > 0 && (
          <div className="ask-error">{DREAM_COPY["NT4.changed"]}</div>
        )}
        {children}
        {error !== null && <div className="ask-error">{DREAM_COPY[error]}</div>}
      </div>
      <div className="memory-dialog-foot">
        {why !== undefined && (
          <p id={whyId} className="memory-note">
            {DREAM_COPY[why]}
          </p>
        )}
        <div className="actions">
          <Button ref={cancel} aria-disabled={isShut} onClick={close}>
            {REMOVE_COPY.cancel}
          </Button>
          <Act
            store={store}
            kind="danger"
            off={off}
            about={why === undefined ? undefined : whyId}
            onClick={onPress}
          >
            {DREAM_COPY[press]}
          </Act>
        </div>
      </div>
    </Card>
  );
}

// NT4: at most 200 rows of a list, and how many more there are.
function UndoList<T extends { id: string; title?: string | null }>({
  title,
  items,
  beside,
}: {
  title: DreamKey;
  items: readonly T[];
  beside?: (item: T) => Words;
}) {
  return items.length === 0 ? null : (
    <section>
      <h3>{DREAM_COPY[title]}</h3>
      <ul className="memory-plain memory-dots">
        {items.slice(0, ROWS).map((item) => (
          <li key={item.id}>
            {item.title == null ? (
              DREAM_COPY["NT2.untitled"]
            ) : (
              <Title text={item.title} />
            )}
            {beside !== undefined && (
              <span className="memory-note">
                {" · "}
                <Sentence words={beside(item)} />
              </span>
            )}
          </li>
        ))}
      </ul>
      {items.length > ROWS && (
        <p className="memory-note">{tell("NT4.more", items.length - ROWS)}</p>
      )}
    </section>
  );
}

const whyStays = (why: string): Words => {
  const key = `NT4.why.${why}`;
  return say(key in DREAM_COPY ? (key as DreamKey) : "NT4.why.other");
};

export const timeOf = (d: DreamsState, run: string): string | null =>
  d.notes?.value.notes.find((n) => n.run === run)?.at ??
  d.runs?.entries.find((r) => r.run === run)?.at ??
  d.trail.find((v) => v.night?.run === run)?.night?.at ??
  null;

function Undo({ store, dialog }: { store: AppStore; dialog: Of<"undo"> }) {
  const { lists, changed, busy, error } = dialog;
  const at = useAppState(store, (s) => timeOf(s.dreams, lists.run));
  const { goes, back, stays } = lists;
  const isNothing = goes.length + back.length === 0;
  return (
    <Question
      store={store}
      title={tell("NT4.title", at === null ? "" : nightCopy(at))}
      press="NT4.press"
      off={busy || isNothing}
      why={isNothing ? "NT4.nothing" : undefined}
      changed={changed}
      error={error}
      onPress={() => {
        void store.dreaming.undoNight();
      }}
    >
      {goes.length > 0 && <p>{DREAM_COPY["NT4.counts"]}</p>}
      <UndoList title="NT4.goes" items={goes} />
      <UndoList title="NT4.back" items={back} />
      <UndoList
        title="NT4.stays"
        items={stays}
        beside={({ why }) => whyStays(why)}
      />
    </Question>
  );
}

function Refs({
  store,
  dialog,
  refs,
  left,
}: {
  store: AppStore;
  dialog: Of<"wrong">;
  refs: MemoryRef[];
  left: number;
}) {
  return (
    <CutList
      items={refs}
      cut={DIALOG_CUT}
      left={left}
      count={NODE_COPY.more}
      className="memory-dots"
      row={(to) => <RefName store={store} scope={dialog.scope} to={to} />}
    />
  );
}

// NT5: the memories that only this one leads to, and the links that go with it.
function Under({ store, dialog }: { store: AppStore; dialog: Of<"wrong"> }) {
  const { preview, choice, busy } = dialog;
  if (preview === null) {
    return null;
  }
  const { orphans, orphansMore, keepUnder, linkedFrom, linkedFromMore } =
    preview;
  const count = orphans.length + orphansMore;
  const under =
    keepUnder == null || keepUnder === ROOT
      ? null
      : (linkedFrom.find((l) => l.from.id === keepUnder)?.from.title ??
        keepUnder);
  return (
    <>
      {count > 0 && (
        <>
          <p>{DREAM_COPY["NT5.leads"]}</p>
          <Refs
            store={store}
            dialog={dialog}
            refs={orphans}
            left={orphansMore}
          />
          <Choice
            label={DREAM_COPY["NT5.leads"]}
            hideLabel
            className="stacked"
            options={[
              {
                value: "keep",
                label: (
                  <span>
                    <Sentence
                      words={
                        under === null
                          ? say("NT5.keep")
                          : say("NT5.keepUnder", { value: under })
                      }
                    />
                  </span>
                ),
              },
              { value: "delete", label: tell("NT5.deleteToo", count) },
            ]}
            value={choice}
            locked={busy}
            help={choice === "delete" ? DREAM_COPY["NT5.each"] : undefined}
            onPick={(picked) => {
              store.dreaming.choose(picked);
            }}
          />
        </>
      )}
      {linkedFrom.length + linkedFromMore > 0 && (
        <>
          <p>{REMOVE_COPY.links}</p>
          <Refs
            store={store}
            dialog={dialog}
            refs={linkedFrom.map(({ from }) => from)}
            left={linkedFromMore}
          />
        </>
      )}
    </>
  );
}

function Wrong({ store, dialog }: { store: AppStore; dialog: Of<"wrong"> }) {
  const { title, inUse, phase, preview, changed, busy, error } = dialog;
  return (
    <Question
      store={store}
      title={DREAM_COPY["NT5.title"]}
      press="NT5.press"
      off={busy || phase !== "ready"}
      changed={changed}
      error={error}
      onPress={() => {
        void store.dreaming.reject();
      }}
    >
      <p className="memory-deleting">
        <Sentence words={title === null ? say("NT2.untitled") : [{ title }]} />
      </p>
      <p>{DREAM_COPY[inUse ? "MP2.means" : "MP2.means.notInUse"]}</p>
      {phase === "reading" && preview === null && <Loading />}
      {phase === "failed" ? (
        <Failed
          store={store}
          onAgain={() => {
            store.dreaming.previewWrongAgain();
          }}
        />
      ) : (
        <Under store={store} dialog={dialog} />
      )}
    </Question>
  );
}

const FRESH = ["RU6.goes", "RU6.stays", "RU6.files", "RU6.tonight"] as const;

function Fresh({ store, dialog }: { store: AppStore; dialog: Of<"fresh"> }) {
  const { busy, error } = dialog;
  return (
    <Question
      store={store}
      title={DREAM_COPY["RU6.title"]}
      press="RU6.press"
      off={busy}
      isShut={busy}
      error={error}
      onPress={() => {
        void store.dreaming.startFresh();
      }}
    >
      {FRESH.map((key) => (
        <p key={key}>{DREAM_COPY[key]}</p>
      ))}
    </Question>
  );
}

export function DreamDialogs({ store }: { store: AppStore }) {
  const dialog = useAppState(store, (s) => s.dreams.dialog);
  switch (dialog?.kind) {
    case "undo":
      return <Undo store={store} dialog={dialog} />;
    case "wrong":
      return <Wrong store={store} dialog={dialog} />;
    case "fresh":
      return <Fresh store={store} dialog={dialog} />;
    default:
      return null;
  }
}
