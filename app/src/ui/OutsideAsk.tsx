// The card before a call to an MCP tool, and the one before a program with changed files starts (V2.6 MCP5 5c, pictures "c-").
import {
  type ReactNode,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { OutsideAsk } from "../generated/OutsideAsk";
import type { OutsideWhy } from "../generated/OutsideWhy";
import {
  type Cut,
  type InputRow,
  MAX_INPUTS,
  cutText,
  inputRows,
  oddCount,
} from "../model/outsideInput";
import { type Difference, toolDifferences } from "../model/outsideChange";
import {
  SERVER_COPY,
  type ServerKey,
  countText,
  serverText,
} from "../model/serverCopy";
import { isOnThisPc } from "../model/serverForm";
import { namePieces, nameText, splitPieces } from "../model/escape";
import { Named, Pieces } from "./AskCard";
import { Button } from "./parts/Button";
import { Icon } from "./parts/Icon";
import { Pair } from "./servers/Pair";
import { Say, Theirs } from "./servers/Say";

type Call = Extract<OutsideAsk, { kind: "call" }>;

const MAX_TITLE = 200;
const MAX_CHANGED = 4;
const PLACE_LINES = 2;
const PLACE_NOTE = 46;

const num = (n: number): string => n.toLocaleString();

export function outsideHead(ask: OutsideAsk): ReactNode {
  const server = <Named text={ask.server} />;
  return ask.kind === "start" ? (
    <Say k="start.head" fill={{ server }} />
  ) : (
    <Say
      k="card.head"
      fill={{
        tool: (
          <code>
            <Named text={ask.tool} />
          </code>
        ),
        server,
      }}
    />
  );
}

// Whether the card warns, so that "Allow once" isn't the filled button (B4).
export function isWarning(ask: OutsideAsk): boolean {
  return (
    ask.kind === "start" ||
    ask.changed != null ||
    ask.mayHaveRun ||
    ask.paths.length > 0
  );
}

// How many characters of the code font fit in the lines an address may take.
function useRoom(at: RefObject<HTMLElement | null>): number {
  const [room, setRoom] = useState(160);
  useLayoutEffect(() => {
    const el = at.current;
    if (el === null || typeof ResizeObserver === "undefined") {
      return undefined;
    }
    const measure = () => {
      const pen = document.createElement("canvas").getContext("2d");
      const { font } = getComputedStyle(el);
      if (pen === null || el.clientWidth === 0) {
        return;
      }
      pen.font = font;
      const perLine = Math.floor(el.clientWidth / pen.measureText("0").width);
      setRoom(perLine * PLACE_LINES);
    };
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => {
      watch.disconnect();
    };
  }, [at]);
  return room;
}

// The URL or the command; what is cut says so, and a host is never cut.
function Place({ place }: { place: string }) {
  const line = useRef<HTMLParagraphElement>(null);
  const [isWhole, setIsWhole] = useState(false);
  const room = useRoom(line);
  const chars = Array.from(place);
  const pieces = namePieces(place);
  const host = /^https?:\/\/[^/?]*/.exec(place)?.[0].length ?? 0;
  const isCut = !isWhole && chars.length > room;
  const kept = Math.max(host + 1, room - PLACE_NOTE);
  return (
    <p ref={line} className="out-place">
      <Pieces pieces={isCut ? splitPieces(pieces, kept)[0] : pieces} />
      {isCut && (
        <>
          <span className="out-gone">
            {serverText("card.cutPlace", { rest: num(chars.length - kept) })}
          </span>{" "}
          <Button
            kind="link"
            onClick={() => {
              setIsWhole(true);
            }}
          >
            {SERVER_COPY["card.showAll"]}
          </Button>
        </>
      )}
    </p>
  );
}

const CUT: Record<Cut["unit"], ServerKey> = {
  characters: "card.cut",
  lines: "card.cutLines",
  entries: "card.cutList",
};

function Gone({ cut }: { cut: Cut }) {
  return (
    <span className="out-gone">
      {serverText(CUT[cut.unit], { rest: num(cut.rest), n: num(cut.n) })}
    </span>
  );
}

function Input({ row }: { row: InputRow }) {
  const [isWhole, setIsWhole] = useState(false);
  const { shown, cut } = row.shown;
  return (
    <div>
      <dt>
        <Named text={row.name} />
      </dt>
      <dd>
        {cut === null ? (
          <pre>
            <Pieces pieces={shown} />
          </pre>
        ) : isWhole ? (
          <>
            <div className="out-cut">
              {serverText("card.whole", {
                n: num(Array.from(row.whole).length),
              })}{" "}
              <Button
                kind="link"
                onClick={() => {
                  setIsWhole(false);
                }}
              >
                {SERVER_COPY["card.showLess"]}
              </Button>
            </div>
            <pre className="all" tabIndex={0} aria-label={nameText(row.name)}>
              <Named text={row.whole} lines />
            </pre>
          </>
        ) : (
          <>
            <pre>
              <Pieces pieces={shown} />
              <Gone cut={cut} />
            </pre>
            <div className="out-cut">
              {cut.odd > 0 && `${countText("card.odd", cut.odd)} `}
              <Button
                kind="link"
                onClick={() => {
                  setIsWhole(true);
                }}
              >
                {SERVER_COPY["card.showAll"]}
              </Button>
            </div>
          </>
        )}
      </dd>
    </div>
  );
}

function Inputs({ input }: { input: Readonly<Record<string, unknown>> }) {
  const [isWhole, setIsWhole] = useState(false);
  const rows = inputRows(input);
  if (rows.length === 0) {
    return <p className="ask-reason">{SERVER_COPY["card.nothing"]}</p>;
  }
  const hidden = isWhole ? [] : rows.slice(MAX_INPUTS);
  const odd = hidden.reduce(
    (n, row) => n + oddCount(`${row.name}\n${row.whole}`),
    0,
  );
  return (
    <>
      <div className="ask-label">{SERVER_COPY["card.sent"]}</div>
      <dl className="ask-block out-in">
        {rows.slice(0, rows.length - hidden.length).map((row) => (
          <Input key={row.name} row={row} />
        ))}
        {hidden.length > 0 && (
          <div className="more out-cut">
            {countText("card.moreInputs", hidden.length)}{" "}
            {odd > 0 && `${countText("card.odd", odd)} `}
            <Button
              kind="link"
              onClick={() => {
                setIsWhole(true);
              }}
            >
              {SERVER_COPY["card.showAll"]}
            </Button>
          </div>
        )}
      </dl>
    </>
  );
}

function Claim({ k, text, max }: { k: ServerKey; text: string; max?: number }) {
  const [isWhole, setIsWhole] = useState(false);
  const { shown, cut } = cutText(text, max);
  return (
    <p>
      {SERVER_COPY[k]}{" "}
      {isWhole ? <Named text={text} lines /> : <Pieces pieces={shown} />}
      {cut !== null && !isWhole && (
        <>
          <Gone cut={cut} />{" "}
          <Button
            kind="link"
            onClick={() => {
              setIsWhole(true);
            }}
          >
            {SERVER_COPY["card.showAll"]}
          </Button>
        </>
      )}
    </p>
  );
}

function Claims({
  call,
  differences,
}: {
  call: Call;
  differences: readonly Difference[];
}) {
  // What stands in a comparison above isn't said twice.
  const isAbove = (what: ServerKey) => differences.some((d) => d.what === what);
  const reads =
    call.onlyReads == null
      ? "card.notSaid"
      : call.onlyReads
        ? "card.yes"
        : "card.no";
  const title = isAbove("chg.titleOf") ? null : call.title;
  const does = isAbove("chg.description") ? null : call.description;
  const saysReads = !isAbove("chg.reads");
  if (!title && !does && !saysReads) {
    return null;
  }
  return (
    <Theirs server={call.server} k="card.theirs">
      {title && <Claim k="card.title" text={title} max={MAX_TITLE} />}
      {does && <Claim k="card.does" text={does} />}
      {saysReads && (
        <p>
          {SERVER_COPY["card.reads"]} {SERVER_COPY[reads]}
        </p>
      )}
    </Theirs>
  );
}

function Changes({
  call,
  shown,
}: {
  call: Call;
  shown: readonly Difference[];
}) {
  const [isWhole, setIsWhole] = useState(false);
  const inputs = shown.filter((d) => d.name !== null);
  const hidden = isWhole ? [] : inputs.slice(MAX_CHANGED);
  return (
    <Theirs server={call.server} k="chg.theirs">
      {shown
        .filter((d) => !hidden.includes(d))
        .map((d) => (
          <Pair
            key={`${d.what}:${d.name ?? ""}`}
            what={
              <Say
                k={d.what}
                fill={{
                  name: (
                    <code>
                      <Named text={d.name ?? ""} />
                    </code>
                  ),
                }}
              />
            }
            before={d.before}
            now={d.now}
            whenBefore="chg.then"
            whenNow="chg.now"
          />
        ))}
      {hidden.length > 0 && (
        <div className="out-cut">
          {countText("chg.moreInputs", hidden.length)}{" "}
          <Button
            kind="link"
            onClick={() => {
              setIsWhole(true);
            }}
          >
            {SERVER_COPY["card.showAll"]}
          </Button>
        </div>
      )}
    </Theirs>
  );
}

const WHY: Record<OutsideWhy, ServerKey> = {
  readOnly: "why.readOnly",
  auto: "why.auto",
  plan: "why.plan",
  rulesUnreadable: "why.rulesBad",
  rulesHeld: "why.rulesHeld",
  alwaysAsk: "why.always",
};

function changeKey({ changed }: Call): ServerKey | null {
  if (changed == null) {
    return null;
  }
  if (changed.record) {
    return "chg.record";
  }
  return changed.server && changed.tool
    ? "chg.both"
    : changed.server
      ? "chg.server"
      : "chg.tool";
}

function CallBody({ call }: { call: Call }) {
  const differences = toolDifferences(call);
  const change = changeKey(call);
  const reasons: ServerKey[] = [
    ...(change === null ? [] : [change]),
    ...(differences?.isPartHidden === true ? ["chg.same" as const] : []),
    ...(call.mayHaveRun ? ["why.mayHaveRun" as const] : []),
    ...(call.mayHaveRun && call.isAllowed && call.why.length === 0
      ? ["why.askOnce" as const]
      : []),
    ...call.why.map((why) => WHY[why]),
  ];
  const server = <Named text={call.server} />;
  return (
    <>
      {reasons.map((k) => (
        <p key={k} className="ask-reason">
          <Say k={k} fill={{ server }} />
        </p>
      ))}
      {call.paths.length > 0 && (
        <>
          <p className="ask-reason">{SERVER_COPY["why.paths"]}</p>
          <ul className="out-paths">
            {call.paths.map((path) => (
              <li key={path}>
                <Named text={path} />
              </li>
            ))}
          </ul>
        </>
      )}
      {differences !== null && differences.shown.length > 0 && (
        <Changes call={call} shown={differences.shown} />
      )}
      <Inputs input={call.input} />
      <Claims call={call} differences={differences?.shown ?? []} />
    </>
  );
}

function kindKey(ask: OutsideAsk): ServerKey {
  if (ask.kind === "start" || ask.isProgram) {
    return "risk.program";
  }
  return isOnThisPc(ask.place) ? "risk.local" : "card.service";
}

export function OutsideBody({
  ask,
  covers,
  children,
}: {
  ask: OutsideAsk;
  // What the longer "yes" holds for; in a low window it scrolls with the card.
  covers: ReactNode;
  children: ReactNode;
}) {
  return (
    <>
      <p className="out-head">{outsideHead(ask)}</p>
      <Place place={ask.kind === "start" ? ask.command : ask.place} />
      <p className="out-kind">{SERVER_COPY[kindKey(ask)]}</p>
      {ask.kind === "start" ? (
        <>
          <p className="ask-reason">{SERVER_COPY["start.why"]}</p>
          {children}
          <p className="ask-reason">{SERVER_COPY["start.risk"]}</p>
        </>
      ) : (
        <CallBody call={ask} />
      )}
      {covers !== null && <p className="ask-reason out-cover-low">{covers}</p>}
    </>
  );
}

// The foot's ground begins a little above it, and covers the card from there.
const aboveOf = (foot: HTMLElement): number =>
  parseFloat(getComputedStyle(foot, "::before").top) || 0;

// "More below", while the card goes on under its pinned buttons.
export function MoreBelow({
  card,
  foot,
  isPinned,
}: {
  card: RefObject<HTMLElement | null>;
  foot: RefObject<HTMLElement | null>;
  isPinned: boolean;
}) {
  const [hasMore, setHasMore] = useState(false);
  useEffect(() => {
    const pane = card.current?.closest(".rows");
    if (!isPinned || pane == null) {
      setHasMore(false);
      return undefined;
    }
    const look = () => {
      const [cardEl, footEl] = [card.current, foot.current];
      const last = [...(cardEl?.children ?? [])].findLast(
        (el) => el !== footEl && (el as HTMLElement).offsetHeight > 0,
      );
      setHasMore(
        footEl !== null &&
          last !== undefined &&
          last.getBoundingClientRect().bottom >
            footEl.getBoundingClientRect().top + aboveOf(footEl) + 1,
      );
    };
    look();
    pane.addEventListener("scroll", look, { passive: true });
    const watch = new ResizeObserver(look);
    if (card.current !== null) {
      watch.observe(card.current);
    }
    return () => {
      pane.removeEventListener("scroll", look);
      watch.disconnect();
    };
  }, [card, foot, isPinned]);
  return (
    <div className="out-more" hidden={!hasMore}>
      <Button
        kind="link"
        onClick={() => {
          const pane = card.current?.closest(".rows");
          const room =
            (pane?.clientHeight ?? 0) - (foot.current?.offsetHeight ?? 0);
          pane?.scrollBy({ top: Math.max(room * 0.8, 40) });
        }}
      >
        <Icon name="chevron-down" /> {SERVER_COPY["card.more"]}
      </Button>
    </div>
  );
}

export function coversText(
  ask: OutsideAsk,
  canRemember: boolean,
  project: ReactNode,
): ReactNode {
  if (ask.kind === "start") {
    return SERVER_COPY["start.covers"];
  }
  return canRemember ? <Say k="card.covers" fill={{ project }} /> : null;
}

// The folded line of an answer that says more than the app's own.
export function foldedText(
  ask: OutsideAsk,
  answer: "remembered" | "start",
): ReactNode {
  const server = <Named text={ask.server} />;
  return answer === "start" || ask.kind === "start" ? (
    <Say k="fold.start" fill={{ server }} />
  ) : (
    <Say
      k="fold.remembered"
      fill={{
        tool: (
          <code>
            <Named text={ask.tool} />
          </code>
        ),
        server,
      }}
    />
  );
}
