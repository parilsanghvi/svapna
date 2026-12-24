// Why memory isn't working, and the ways to get it back (M5 UN).
import { useLayoutEffect, useRef } from "react";
import type { MemoryStatus } from "../../generated/MemoryStatus";
import {
  BROKEN_COPY,
  OUTSIDE_COPY,
  foundCopy,
  reasonCopy,
} from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { Card } from "../Cards";
import { Button } from "../parts/Button";
import { Panel } from "../parts/Panel";
import { CopyButton } from "../Workspace";
import { Sentence } from "./Bits";
import { useOffline } from "./Writes";
import { Problems } from "./Outside";

// UN2: what the press came to, on screen also when the panel is longer than the window.
function Still() {
  const line = useRef<HTMLParagraphElement>(null);
  useLayoutEffect(() => {
    line.current?.scrollIntoView({ block: "nearest" });
  }, []);
  return (
    <p ref={line}>
      <strong>{BROKEN_COPY.still}</strong>
    </p>
  );
}

export function BrokenPanel({
  store,
  status,
}: {
  store: AppStore;
  status: MemoryStatus;
}) {
  const still = useAppState(store, (s) => s.memory.still);
  const refused = useAppState(store, (s) =>
    s.memory.refused?.press === "recheck" ? s.memory.refused.words : null,
  );
  const reason = status.reason ?? null;
  const problems = reason?.problems ?? [];
  const found = foundCopy(reason);
  return (
    <Panel kind="problem">
      <h2>{BROKEN_COPY.title}</h2>
      <p>{BROKEN_COPY.chats}</p>
      <p>{found?.first ?? reasonCopy(reason?.kind ?? null).text}</p>
      {found !== null && (
        <>
          <p className="memory-found">
            <code className="memory-path">
              <Escaped text={found.path} oneLine />
            </code>
            {reason?.pathCut !== true && <CopyButton text={found.path} />}
          </p>
          {found.long && <p className="memory-note">{OUTSIDE_COPY.pathCut}</p>}
          {found.what !== null && <p>{found.what}</p>}
        </>
      )}
      {reason?.kind === "newerFormat" && reason.path != null && (
        <p>
          <code className="memory-path">
            <Escaped text={reason.path} oneLine />
          </code>{" "}
          <CopyButton text={reason.path} />
        </p>
      )}
      {problems.length > 0 && (
        <Problems
          problems={problems}
          more={reason?.more ?? 0}
          card
          className="memory-dots"
        />
      )}
      {refused !== null && (
        <p className="memory-danger">
          <Sentence words={refused} />
        </p>
      )}
      {still && <Still />}
    </Panel>
  );
}

// UN4, HC10: offered whenever memory's status allows it; the dialog asks first.
export function FreshButton({ store }: { store: AppStore }) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const press = useAppState(store, (s) => s.memory.press);
  return (
    <Button
      disabled={!connected || press !== null}
      aria-describedby={offline}
      onClick={() => {
        store.memory.askFresh();
      }}
    >
      {press === "fresh" ? BROKEN_COPY.starting : BROKEN_COPY.startFresh}
    </Button>
  );
}

// LD8, UN4: a fresh start refused after its dialog was closed.
export function FreshRefused({ store }: { store: AppStore }) {
  const refused = useAppState(store, (s) =>
    s.memory.refused?.press === "fresh" && s.memory.dialog === null
      ? s.memory.refused.words
      : null,
  );
  return refused === null ? null : (
    <p className="memory-danger">
      <Sentence words={refused} />
    </p>
  );
}

export function BrokenBar({
  store,
  status,
}: {
  store: AppStore;
  status: MemoryStatus;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const press = useAppState(store, (s) => s.memory.press);
  return (
    <div className="save-bar" role="group" aria-label={BROKEN_COPY.title}>
      <div className="save-bar-inner">
        <FreshRefused store={store} />
        <div className="actions">
          <Button
            kind="primary"
            disabled={!connected || (press !== null && press !== "recheck")}
            aria-describedby={offline}
            aria-disabled={press === "recheck"}
            onClick={() => {
              store.memory.recheck();
            }}
          >
            {press === "recheck"
              ? BROKEN_COPY.checking
              : BROKEN_COPY.checkAgain}
          </Button>
          {status.canStartFresh && <FreshButton store={store} />}
          {reasonCopy(status.reason?.kind ?? null).log && (
            <Button
              onClick={() => {
                store.openLog();
              }}
            >
              {BROKEN_COPY.openLog}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}

export function FreshDialog({ store }: { store: AppStore }) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const press = useAppState(store, (s) => s.memory.press);
  const folder = useAppState(store, (s) => s.memory.status?.dataFolder ?? null);
  const refused = useAppState(store, (s) =>
    s.memory.refused?.press === "fresh" ? s.memory.refused.words : null,
  );
  const cancel = useRef<HTMLButtonElement>(null);
  const close = () => {
    store.memory.closeDialog();
  };
  return (
    <Card title={BROKEN_COPY.freshTitle} initialFocus={cancel} onClose={close}>
      <p>
        <Sentence words={BROKEN_COPY.freshText(folder)} />
      </p>
      <div className="actions">
        <Button ref={cancel} onClick={close}>
          {BROKEN_COPY.cancel}
        </Button>
        <Button
          kind="danger"
          disabled={!connected || (press !== null && press !== "fresh")}
          aria-describedby={offline}
          aria-disabled={press === "fresh"}
          onClick={() => {
            store.memory.startFresh();
          }}
        >
          {press === "fresh" ? BROKEN_COPY.starting : BROKEN_COPY.fresh}
        </Button>
      </div>
      {refused !== null && (
        <div className="ask-error">
          <Sentence words={refused} />
        </div>
      )}
    </Card>
  );
}
