// A change made outside svapna: what changed, whether it can be accepted, and the two ways out (M5 HC).
import {
  type RefObject,
  memo,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { MemoryOutsideEntry } from "../../generated/MemoryOutsideEntry";
import type { MemoryProblem } from "../../generated/MemoryProblem";
import type { MemoryStatus } from "../../generated/MemoryStatus";
import { capText } from "../../model/copy";
import { escapedText } from "../../model/escape";
import {
  type CheckButton,
  type FileDiff,
  type OutsideCard,
  type OutsideCheck,
  PROBLEM_CUT,
  UNREAD,
  acceptLine,
  changeGroups,
  hasUnexpected,
} from "../../model/memory";
import {
  CHANGE_LABEL,
  FILE_LABEL,
  LOAD_COPY,
  NODE_COPY,
  OUTSIDE_COPY,
  REFUSED_COPY,
  problemAbout,
  problemCopy,
  problemLabel,
} from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { DiffRows, Escaped } from "../AskCard";
import { Card } from "../Cards";
import { Button } from "../parts/Button";
import { Fold } from "../parts/Fold";
import { Panel } from "../parts/Panel";
import { StopList } from "../parts/StopList";
import { CutList, Path, ScopeName, Sentence, StandIn, Title } from "./Bits";
import { FreshButton, FreshRefused } from "./Broken";
import { HELD_ID, refersTo, useOffline } from "./Writes";

// PB1: what a problem is about, its field, then PB's words.
export function Problems({
  problems,
  more,
  card,
  beside,
  focusAt = 0,
  className = "",
}: {
  problems: readonly MemoryProblem[];
  more: number;
  card: boolean;
  beside?: React.ReactNode;
  focusAt?: number;
  className?: string;
}) {
  return (
    <CutList
      items={problems}
      cut={PROBLEM_CUT}
      left={more}
      count={REFUSED_COPY.moreProblems}
      beside={beside}
      focusAt={focusAt}
      className={className}
      row={(p) => {
        const about = problemAbout(p);
        const label = problemLabel(p);
        return (
          <>
            <div>
              {"title" in about ? (
                <Sentence words={[{ title: about.title }]} />
              ) : "root" in about ? (
                <StandIn>{NODE_COPY.topLevel}</StandIn>
              ) : (
                <Path text={about.path} />
              )}
            </div>
            {p.pathCut === true && (
              <div className="memory-note">{OUTSIDE_COPY.pathCut}</div>
            )}
            <div className="memory-problem">
              {label !== null && `${label}. `}
              <Sentence words={problemCopy(p, card)} />
            </div>
          </>
        );
      }}
    />
  );
}

function Diff({
  store,
  at,
  diff,
  connected,
  offline,
}: {
  store: AppStore;
  at: number;
  diff: FileDiff;
  connected: boolean;
  offline: string | undefined;
}) {
  const again = (words: string, press: () => void) => (
    <div className="memory-bar">
      {LOAD_COPY.notNow}
      <Button disabled={!connected} aria-describedby={offline} onClick={press}>
        {words}
      </Button>
    </div>
  );
  return (
    <div className="memory-under">
      {diff.entries.length > 0 && (
        <pre className="ask-block ask-diff ask-script-text memory-diff">
          <DiffRows entries={diff.entries} />
        </pre>
      )}
      {(diff.state === "waiting" || diff.state === "reading") && (
        <p className="memory-note">{OUTSIDE_COPY.reading}</p>
      )}
      {diff.state === "failed" &&
        again(LOAD_COPY.again, () => {
          store.memory.readChangeAt(at);
        })}
      {diff.state === "unreadable" && diff.words !== null && (
        <p>
          <Sentence words={diff.words} />
        </p>
      )}
      {diff.state === "done" && (
        <>
          {diff.binary && <p className="memory-note">{OUTSIDE_COPY.binary}</p>}
          {diff.lineEndingsOnly && (
            <p className="memory-note">{OUTSIDE_COPY.lineEndings}</p>
          )}
          {diff.cut && (
            <>
              <p className="memory-note">{OUTSIDE_COPY.cut}</p>
              <div className="memory-bar">
                {diff.part === "failed" && LOAD_COPY.notNow}
                <Button
                  disabled={
                    !connected ||
                    diff.part === "reading" ||
                    diff.part === "waiting"
                  }
                  aria-describedby={offline}
                  onClick={() => {
                    store.memory.moreOfChange(at);
                  }}
                >
                  {OUTSIDE_COPY.showMoreOfChange}
                </Button>
              </div>
            </>
          )}
        </>
      )}
    </div>
  );
}

function FileName({ file }: { file: MemoryOutsideEntry }) {
  if (file.what === "root") {
    return <StandIn>{NODE_COPY.topLevel}</StandIn>;
  }
  return file.title != null ? (
    <Title text={file.title} />
  ) : (
    <span title={escapedText(file.path, true)}>
      <Path text={file.path} />
    </span>
  );
}

// ES3: a path cut in the change's row is whole above its diff.
function WholePath({ file }: { file: MemoryOutsideEntry }) {
  if (
    file.what === "root" ||
    file.title != null ||
    capText(file.path) === file.path
  ) {
    return null;
  }
  return (
    <p className="memory-note memory-whole">
      <code className="memory-path">
        <Escaped text={file.path} oneLine />
      </code>
    </p>
  );
}

// The diffs come one by one, and each draws only its own change again.
const Change = memo(function Change({
  store,
  at,
  file,
  diff,
  connected,
  offline,
}: {
  store: AppStore;
  at: number;
  file: MemoryOutsideEntry;
  diff: FileDiff;
  connected: boolean;
  offline: string | undefined;
}) {
  return (
    <div className="memory-change">
      <Fold
        line={<FileName file={file} />}
        open={diff.open}
        onToggle={() => {
          store.memory.toggleChange(at);
        }}
        between={
          <div className="memory-note memory-what">
            {CHANGE_LABEL[file.change]} · {FILE_LABEL[file.what]}
          </div>
        }
      >
        <WholePath file={file} />
        <Diff
          store={store}
          at={at}
          diff={diff}
          connected={connected}
          offline={offline}
        />
      </Fold>
    </div>
  );
});

function Changes({ store, card }: { store: AppStore; card: OutsideCard }) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  return (
    <>
      <StopList rows=".memory-change" className="memory-plain">
        {changeGroups(card.files).map((group, i) => (
          <li key={i} className="memory-change-group">
            {group.scope !== null && (
              <h3>
                <ScopeName store={store} scope={group.scope} />
              </h3>
            )}
            {group.rows.map(({ at, file }) => (
              <Change
                key={at}
                store={store}
                at={at}
                file={file}
                diff={card.diffs.get(at) ?? UNREAD}
                connected={connected}
                offline={offline}
              />
            ))}
          </li>
        ))}
      </StopList>
      {card.more > 0 && (
        <div className="memory-bar">
          {card.part === "failed" && LOAD_COPY.notNow}
          <Button
            disabled={!connected || card.part === "reading"}
            aria-describedby={offline}
            onClick={() => {
              void store.memory.moreChanges();
            }}
          >
            {OUTSIDE_COPY.showMore}
          </Button>
          <span className="memory-note">
            {OUTSIDE_COPY.moreChanges(card.more)}
          </span>
        </div>
      )}
    </>
  );
}

// KB5: it takes the focus back from the one the check's own lines took away.
function CheckAgain({
  store,
  check,
  at,
}: {
  store: AppStore;
  check: OutsideCheck;
  at: CheckButton;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const press = useAppState(store, (s) => s.memory.press);
  const button = useRef<HTMLButtonElement>(null);
  const pressed = useRef(check.asked === at);
  useLayoutEffect(() => {
    if (pressed.current && document.activeElement === document.body) {
      button.current?.focus({ preventScroll: true });
    }
  }, []);
  return (
    <Button
      ref={button}
      disabled={!connected || press !== null}
      aria-describedby={offline}
      aria-disabled={check.phase === "running"}
      onClick={() => {
        store.memory.recheckChange(at);
      }}
    >
      {OUTSIDE_COPY.checkAgain}
    </Button>
  );
}

// HC5, HC8: what stands at the top of the card, above every change.
function CardTop({ store, card }: { store: AppStore; card: OutsideCard }) {
  const { check } = card;
  const again = <CheckAgain store={store} check={check} at="top" />;
  const asked = check.asked === "top";
  return (
    <>
      {hasUnexpected(card) && (
        <section className="memory-block">
          <h3 className="memory-danger">{OUTSIDE_COPY.unexpected}</h3>
          <CutList
            items={card.unexpected}
            cut={PROBLEM_CUT}
            left={card.unexpectedMore}
            count={OUTSIDE_COPY.moreFiles}
            row={(file) => (
              <>
                <Path text={file.path} />
                {file.cut && (
                  <div className="memory-note">{OUTSIDE_COPY.pathCut}</div>
                )}
              </>
            )}
          />
        </section>
      )}
      {(check.phase === "due" || check.phase === "running") && (
        <div className="memory-bar">
          <span className="memory-note">{OUTSIDE_COPY.checking}</span>
          {asked && again}
        </div>
      )}
      {check.phase === "passed" && asked && (
        <div className="memory-bar">{again}</div>
      )}
      {check.phase === "failed" && (
        <div className="memory-bar">
          <strong>{OUTSIDE_COPY.checkFailed}</strong>
          {again}
        </div>
      )}
      {check.phase === "refused" && check.words !== null && (
        <div className="memory-bar">
          <strong>
            <Sentence words={check.words} />
          </strong>
          {again}
        </div>
      )}
      {check.phase === "problems" && (
        <section className="memory-block">
          <h3 className="memory-danger">{OUTSIDE_COPY.problems}</h3>
          <Problems
            problems={check.problems}
            more={check.more}
            card
            beside={again}
            focusAt={card.toProblem}
          />
        </section>
      )}
    </>
  );
}

function Accept({
  store,
  card,
  status,
  end,
}: {
  store: AppStore;
  card: OutsideCard;
  status: MemoryStatus;
  end: RefObject<HTMLDivElement | null>;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const press = useAppState(store, (s) => s.memory.press);
  const refused = useAppState(store, (s) =>
    s.memory.refused?.press === "accept" ? s.memory.refused.words : null,
  );
  const why = useId();
  const line = acceptLine(card, status.canAcknowledge);
  const pressed = press === "accept";
  const on = line.on && connected && (press === null || pressed);
  const button = useRef<HTMLButtonElement>(null);
  const was = useRef(pressed);
  const [held, setHeld] = useState(0);
  // KB2: a refusal that turns Accept off leaves the focus on the line that says why.
  useLayoutEffect(() => {
    const el = document.activeElement;
    if (
      was.current &&
      !pressed &&
      !line.on &&
      (el === button.current || el === document.body)
    ) {
      end.current?.focus({ preventScroll: true });
    }
    was.current = pressed;
  }, [pressed, line.on, end]);
  const { check } = card;
  const kept =
    check.asked === "end" &&
    (check.phase === "running" || check.phase === "passed");
  return (
    <div className="memory-decide">
      <div
        ref={end}
        id={why}
        tabIndex={-1}
        className="memory-end"
        style={pressed || refused !== null ? { minHeight: held } : undefined}
      >
        {card.moved && (
          <p>
            <strong>{OUTSIDE_COPY.moved}</strong>
          </p>
        )}
        {line.words !== null && (!line.on || (on && refused === null)) && (
          <p>
            <Sentence words={line.words} />
          </p>
        )}
        {refused !== null && (
          <p className="memory-danger">
            <Sentence words={refused} />
          </p>
        )}
      </div>
      <div className="memory-bar">
        <Button
          ref={button}
          data-accept
          disabled={!on}
          aria-disabled={pressed}
          aria-describedby={refersTo(offline, why)}
          onClick={() => {
            setHeld(end.current?.offsetHeight ?? 0);
            store.memory.accept();
          }}
        >
          {press === "accept" ? OUTSIDE_COPY.accepting : OUTSIDE_COPY.accept}
        </Button>
        {line.again === "files" && (
          <Button
            disabled={!connected}
            aria-describedby={offline}
            onClick={() => {
              store.memory.retryFailed();
            }}
          >
            {LOAD_COPY.again}
          </Button>
        )}
        {((line.again === "check" && on) || kept) && (
          <CheckAgain store={store} check={check} at="end" />
        )}
      </div>
    </div>
  );
}

export function OutsidePanel({
  store,
  card,
  status,
  end,
}: {
  store: AppStore;
  card: OutsideCard;
  status: MemoryStatus;
  end: RefObject<HTMLDivElement | null>;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const { phase, live } = card;
  // HC5: the check and the first changes are asked for once the list is on screen.
  useEffect(() => {
    if (phase === "ready" && connected) {
      store.memory.cardShown();
    }
  }, [store, phase, connected, status.canAcknowledge]);
  return (
    <Panel kind="needs" className="memory-outside">
      <h2>{OUTSIDE_COPY.title}</h2>
      {card.moved && (
        <p>
          <strong>{OUTSIDE_COPY.moved}</strong>
        </p>
      )}
      <p>
        {live.kind === "at" || phase !== "nothing"
          ? OUTSIDE_COPY.notOurs
          : live.kind === "absent"
            ? OUTSIDE_COPY.absent
            : OUTSIDE_COPY.foreign}
      </p>
      <p id={HELD_ID}>
        {card.last === null ? OUTSIDE_COPY.untilNoLast : OUTSIDE_COPY.until}
      </p>
      {phase === "reading" && (
        <p className="memory-note">{OUTSIDE_COPY.reading}</p>
      )}
      {phase === "failed" && (
        <div className="memory-bar">
          <Sentence words={card.words ?? [LOAD_COPY.notNow]} />
          <Button
            disabled={!connected}
            aria-describedby={offline}
            onClick={() => {
              store.memory.retryChange();
            }}
          >
            {LOAD_COPY.again}
          </Button>
        </div>
      )}
      {phase === "ready" && (
        <>
          {card.capped && <p>{OUTSIDE_COPY.capped}</p>}
          <CardTop store={store} card={card} />
          <Changes store={store} card={card} />
        </>
      )}
      {phase !== "nothing" && (
        <Accept store={store} card={card} status={status} end={end} />
      )}
    </Panel>
  );
}

// HC7: whether an Accept button is on the card and below what is on screen.
function useAcceptAway(
  scroller: RefObject<HTMLElement | null>,
  on: boolean,
): boolean {
  const [away, setAway] = useState(false);
  const look = useRef(() => {
    const page = scroller.current;
    const accept = page
      ?.querySelector("[data-accept]")
      ?.getBoundingClientRect();
    const ends = Array.from(
      page?.querySelectorAll(".settings-scroll, .settings-body") ?? [],
      (e) => e.getBoundingClientRect(),
    ).flatMap((r) => (r.height > 0 ? [r.bottom] : []));
    setAway(accept !== undefined && accept.top >= Math.min(...ends));
  }).current;
  useLayoutEffect(() => {
    look();
  });
  useEffect(() => {
    if (!on) {
      return undefined;
    }
    window.addEventListener("scroll", look, { capture: true, passive: true });
    window.addEventListener("resize", look);
    return () => {
      window.removeEventListener("scroll", look, { capture: true });
      window.removeEventListener("resize", look);
    };
  }, [on, look]);
  return away;
}

export function OutsideBar({
  store,
  status,
  end,
  scroller,
}: {
  store: AppStore;
  status: MemoryStatus;
  end: RefObject<HTMLDivElement | null>;
  scroller: RefObject<HTMLElement | null>;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const press = useAppState(store, (s) => s.memory.press);
  const refused = useAppState(store, (s) =>
    s.memory.refused?.press === "undo" && s.memory.dialog === null
      ? s.memory.refused.words
      : null,
  );
  const away = useAcceptAway(scroller, true);
  const about = useId();
  const { canRevert, canStartFresh } = status;
  if (!canRevert && !canStartFresh && !away) {
    return null;
  }
  return (
    <div className="save-bar" role="group" aria-label={OUTSIDE_COPY.title}>
      <div className="save-bar-inner">
        {canRevert && (
          <p id={about} className="help memory-above-undo">
            {OUTSIDE_COPY.aboveUndo}
          </p>
        )}
        {refused !== null && (
          <p className="memory-danger">
            <Sentence words={refused} />
          </p>
        )}
        <FreshRefused store={store} />
        <div className="actions">
          {canRevert ? (
            <Button
              disabled={!connected || press !== null}
              aria-describedby={refersTo(offline, about)}
              onClick={() => {
                store.memory.askUndo();
              }}
            >
              {press === "undo" ? OUTSIDE_COPY.undoing : OUTSIDE_COPY.undo}
            </Button>
          ) : (
            canStartFresh && <FreshButton store={store} />
          )}
          {away && (
            <Button
              onMouseDown={(e) => {
                e.preventDefault();
              }}
              onClick={(e) => {
                end.current?.parentElement?.scrollIntoView({ block: "end" });
                if (e.detail === 0) {
                  end.current?.focus({ preventScroll: true });
                }
              }}
            >
              {OUTSIDE_COPY.toEnd}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}

// HC7, LO1: Undo asks once, with the safe button first.
export function UndoDialog({ store }: { store: AppStore }) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const press = useAppState(store, (s) => s.memory.press);
  const refused = useAppState(store, (s) =>
    s.memory.refused?.press === "undo" ? s.memory.refused.words : null,
  );
  const cancel = useRef<HTMLButtonElement>(null);
  const close = () => {
    store.memory.closeDialog();
  };
  return (
    <Card title={OUTSIDE_COPY.undoTitle} initialFocus={cancel} onClose={close}>
      <p>{OUTSIDE_COPY.undoText}</p>
      <div className="actions">
        <Button ref={cancel} onClick={close}>
          {OUTSIDE_COPY.cancel}
        </Button>
        <Button
          kind="primary"
          disabled={!connected || (press !== null && press !== "undo")}
          aria-describedby={offline}
          aria-disabled={press === "undo"}
          onClick={() => {
            store.memory.undo();
          }}
        >
          {press === "undo" ? OUTSIDE_COPY.undoing : OUTSIDE_COPY.undo}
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
