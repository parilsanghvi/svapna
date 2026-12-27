// Deleting a memory: what goes with it, read from the daemon first, and what becomes of what only it leads to (M5 DR2, DR3, DR6).
import { useLayoutEffect, useRef } from "react";
import type { MemoryRef } from "../../generated/MemoryRef";
import type { MemoryScope } from "../../generated/MemoryScope";
import {
  type DeleteDialog as Dialog,
  sameScope,
  visitOf,
} from "../../model/memory";
import { LOAD_COPY, NODE_COPY } from "../../model/memoryCopy";
import { ROOT } from "../../model/memoryDrafts";
import { mayDelete, refusedTitles } from "../../model/memoryEdits";
import { REMOVE_COPY } from "../../model/memoryFormCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Card } from "../Cards";
import { Button } from "../parts/Button";
import { Choice } from "../parts/Field";
import { CutList, ScopeName, Sentence, StandIn, Title } from "./Bits";
import { Problems } from "./Outside";
import { useOffline } from "./Writes";

// LO5: so the choice under the lists stays in view.
export const DIALOG_CUT = 3;

export function RefName({
  store,
  scope,
  to,
}: {
  store: AppStore;
  scope: MemoryScope;
  to: MemoryRef;
}) {
  return (
    <>
      {to.id === ROOT ? (
        <StandIn>{NODE_COPY.topLevel}</StandIn>
      ) : (
        <Title text={to.title ?? to.id} />
      )}
      {!sameScope(to.scope, scope) && (
        <span className="memory-note">
          {"\u00a0· "}
          <ScopeName
            store={store}
            scope={to.scope}
            path={to.projectPath ?? null}
          />
        </span>
      )}
    </>
  );
}

// DR3: what only this memory leads to, and the two ways for it.
function Orphans({ store, dialog }: { store: AppStore; dialog: Dialog }) {
  const press = useAppState(store, (s) => s.memory.press);
  const graph = useAppState(store, (s) => visitOf(s.memory)?.data?.graph);
  const { preview } = dialog;
  if (preview === null || preview.orphans.length + preview.orphansMore === 0) {
    return null;
  }
  const { orphans, orphansMore, keepUnder, linkedFrom } = preview;
  const under =
    keepUnder == null || keepUnder === ROOT
      ? null
      : (linkedFrom.find((l) => l.from.id === keepUnder)?.from.title ??
        graph?.items.find((i) => i.id === keepUnder)?.title ??
        keepUnder);
  return (
    <>
      <p>{REMOVE_COPY.orphans}</p>
      <CutList
        items={orphans}
        cut={DIALOG_CUT}
        left={orphansMore}
        count={NODE_COPY.more}
        className="memory-dots"
        row={(to) => <RefName store={store} scope={dialog.scope} to={to} />}
      />
      <Choice
        label={REMOVE_COPY.orphans}
        hideLabel
        className="stacked"
        options={[
          {
            value: "keep",
            label: (
              <span>
                <Sentence words={REMOVE_COPY.keep(under)} />
              </span>
            ),
          },
          {
            value: "delete",
            label: REMOVE_COPY.deleteToo(orphans.length + orphansMore),
          },
        ]}
        value={dialog.choice}
        locked={press === "delete"}
        help={dialog.choice === "delete" ? REMOVE_COPY.each : undefined}
        onPick={(choice) => {
          store.memory.edits.choose(choice);
        }}
      />
    </>
  );
}

function Links({ store, dialog }: { store: AppStore; dialog: Dialog }) {
  const { linkedFrom = [], linkedFromMore = 0 } = dialog.preview ?? {};
  return linkedFrom.length + linkedFromMore === 0 ? null : (
    <>
      <p>{REMOVE_COPY.links}</p>
      <CutList
        items={linkedFrom}
        cut={DIALOG_CUT}
        left={linkedFromMore}
        count={NODE_COPY.more}
        className="memory-dots"
        row={({ from }) => (
          <RefName store={store} scope={dialog.scope} to={from} />
        )}
      />
    </>
  );
}

// DR-14: the title that can't be kept, named by its own row when it is another memory's.
function Secrets({
  store,
  dialog,
  scrolled,
}: {
  store: AppStore;
  dialog: Dialog;
  scrolled: () => number;
}) {
  const titles = refusedTitles(dialog);
  return titles.map(({ id, name }) => {
    const row = dialog.preview?.orphans.find((o) => o.id === id);
    return (
      <div key={id} tabIndex={-1} data-problem="" className="memory-secret">
        {id !== dialog.id && row !== undefined && (
          <div>
            <Sentence words={[{ title: row.title ?? id }]} />
          </div>
        )}
        <p className="memory-danger">
          <Sentence words={REMOVE_COPY.secret(name)} />
        </p>
        <Button
          className="memory-edit-title"
          onClick={() => {
            store.memory.edits.editTitle(id, {
              from: "more",
              scroll: scrolled(),
              title: null,
            });
          }}
        >
          {REMOVE_COPY.editTitle}
        </Button>
      </div>
    );
  });
}

export function DeleteDialog({
  store,
  dialog,
  scrolled,
}: {
  store: AppStore;
  dialog: Dialog;
  scrolled: () => number;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const press = useAppState(store, (s) => s.memory.press);
  const refused = useAppState(store, (s) =>
    s.memory.refused?.press === "delete" ? s.memory.refused.words : null,
  );
  const cancel = useRef<HTMLButtonElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const off = !connected || press !== null || !mayDelete(dialog);
  const { problems, secrets, preview } = dialog;
  const seen = useRef(problems);
  // KB5: after the user's own press, to the first thing in the way.
  useLayoutEffect(() => {
    if (seen.current !== problems) {
      seen.current = problems;
      const first = body.current?.querySelector<HTMLElement>("[data-problem]");
      first?.focus({ preventScroll: true });
      first?.scrollIntoView({ block: "nearest" });
    }
  }, [problems]);
  useLayoutEffect(() => {
    if (refused !== null) {
      body.current?.lastElementChild?.scrollIntoView({ block: "nearest" });
    }
  }, [refused]);
  // LD4: a new preview can take the choice away while it has the focus.
  useLayoutEffect(() => {
    if (document.activeElement === document.body) {
      cancel.current?.focus();
    }
  }, [preview]);
  const close = () => {
    store.memory.closeDialog();
  };
  return (
    <Card title={REMOVE_COPY.title} initialFocus={cancel} onClose={close}>
      <div ref={body} className="memory-dialog-body">
        {!secrets.has(dialog.id) && (
          <p className="memory-deleting">
            <Sentence words={[{ title: dialog.title }]} />
          </p>
        )}
        <p>{REMOVE_COPY.text}</p>
        {dialog.phase === "reading" && preview === null && (
          <p className="memory-note">{LOAD_COPY.loading}</p>
        )}
        {dialog.phase === "failed" && (
          <div className="memory-bar">
            <Sentence words={dialog.words ?? [LOAD_COPY.notNow]} />
            <Button
              disabled={!connected}
              aria-describedby={offline}
              onClick={() => {
                void store.memory.edits.readPreview(dialog.again);
              }}
            >
              {LOAD_COPY.again}
            </Button>
          </div>
        )}
        {dialog.phase !== "failed" && (
          <>
            <Orphans store={store} dialog={dialog} />
            <Links store={store} dialog={dialog} />
          </>
        )}
        <Secrets store={store} dialog={dialog} scrolled={scrolled} />
        {(problems.length > 0 || dialog.more > 0) && (
          <div tabIndex={-1} data-problem="">
            <Problems problems={problems} more={dialog.more} card={false} />
          </div>
        )}
        {refused !== null && (
          <div className="ask-error">
            <Sentence words={refused} />
          </div>
        )}
      </div>
      <div className="memory-dialog-foot">
        {dialog.again && <p className="memory-danger">{REMOVE_COPY.again}</p>}
        <div className="actions">
          <Button ref={cancel} onClick={close}>
            {REMOVE_COPY.cancel}
          </Button>
          <Button
            kind="danger"
            aria-disabled={off}
            aria-describedby={offline}
            onClick={() => {
              if (!off) {
                void store.memory.edits.remove();
              }
            }}
          >
            {REMOVE_COPY.delete}
          </Button>
        </div>
      </div>
    </Card>
  );
}
