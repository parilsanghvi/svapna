// The line of a use of an MCP tool in the chat, and what it sent and got (V2.6 MCP5 5d, pictures "d-line").
import {
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { ToolServerFaultKind } from "../generated/ToolServerFaultKind";
import type { OutsideHow } from "../generated/OutsideHow";
import type { OutsideLeftOut } from "../generated/OutsideLeftOut";
import type { OutsideLine } from "../generated/OutsideLine";
import type { OutsideResult } from "../generated/OutsideResult";
import type { OutsideNow, Row } from "../model/chat";
import { LIVE_COPY, pendingToolLabel } from "../model/copy";
import {
  SERVER_COPY,
  type ServerKey,
  countText,
  serverText,
} from "../model/serverCopy";
import { isUse } from "../model/finds";
import { type AppStore, useAppState } from "../model/store";
import { namePieces, splitPieces } from "../model/escape";
import { Named, Pieces } from "./AskCard";
import { Button } from "./parts/Button";
import { Fold } from "./parts/Fold";
import { RowTime } from "./RowTime";
import { Say, Theirs } from "./servers/Say";
import { useToolLine } from "./toolLine";

type ToolRow = Extract<Row, { kind: "tool" }>;

const WHOLE_NAME = 128;
const LEAST_NAME = 12;
const MAX_KEPT = 20_000;

const LINE: Record<
  Exclude<OutsideHow, "lookup" | "search" | "read">,
  ServerKey
> = {
  done: "line.done",
  failed: "line.failed",
  denied: "line.denied",
  blocked: "line.blocked",
  notSent: "line.notSent",
  notStarted: "line.failed",
  stopped: "line.stopped",
  brokeOff: "line.broke",
  cutByRestart: "line.restart",
};

// A call that the sign-in kept from being done.
const SIGN_LINE: Partial<Record<ToolServerFaultKind, ServerKey>> = {
  needsSignIn: "line.needsSignIn",
  signInAgain: "line.signInAgain",
  needsMoreRights: "line.needsMore",
  notPermitted: "line.notPermitted",
};

const STEP: Record<Exclude<OutsideNow["step"], "refused">, ServerKey> = {
  waiting: "line.waiting",
  startingFirst: "line.starting",
  starting: "line.startingAgain",
  calling: "line.running",
};

// Which endings are a fault; the user's own "no" is none.
const BAD: ReadonlySet<OutsideHow> = new Set([
  "failed",
  "notStarted",
  "stopped",
  "brokeOff",
  "cutByRestart",
]);

// svapna doesn't know what came of these.
const OPEN_END: ReadonlySet<OutsideHow> = new Set([
  "stopped",
  "brokeOff",
  "cutByRestart",
]);

// A name that takes too much room is cut in its middle, since names often differ only at their ends.
function Short({ text, max }: { text: string; max: number }) {
  const n = Array.from(text).length;
  const pieces = namePieces(text);
  if (n <= max) {
    return <Pieces pieces={pieces} />;
  }
  const head = Math.ceil(max * 0.6);
  return (
    <>
      <Pieces pieces={splitPieces(pieces, head)[0]} />
      <span className="gap">…</span>
      <Pieces pieces={splitPieces(pieces, n - (max - head) + 1)[1]} />
    </>
  );
}

function leftOutText(leftOut: OutsideLeftOut): string {
  return [
    ["line.picture", leftOut.pictures] as const,
    ["line.sound", leftOut.sounds] as const,
    ["line.file", leftOut.files] as const,
  ]
    .filter(([, n]) => n > 0)
    .map(([key, n]) => countText(key, n))
    .join(", ");
}

function restOf({ leftOut, cut }: OutsideLine): string[] {
  return [
    leftOut == null ? "" : leftOutText(leftOut),
    cut == null ? "" : SERVER_COPY[cut === "lost" ? "line.lost" : "line.cut"],
  ].filter((text) => text !== "");
}

function signInText(
  { signIn }: OutsideLine,
  name: (text: string) => ReactNode,
): ReactNode {
  const [first, ...more] = signIn ?? [];
  return first === undefined ? null : (
    <span>
      {" · "}
      {more.length === 0 ? (
        <Say k="line.lookupSignIn" fill={{ server: name(first.server) }} />
      ) : (
        serverText("line.lookupSignIns", { n: more.length + 1 })
      )}
    </span>
  );
}

function lineOf(row: ToolRow, max: number): ReactNode {
  const { outside, now } = row;
  const name = (text: string) => <Short text={text} max={max} />;
  if (outside === null) {
    if (row.outcome !== null) {
      return serverText(
        row.outcome === "ok" ? "line.doneAlone" : "line.failedAlone",
        { name: row.name },
      );
    }
    if (now === null || now.step === "refused") {
      return pendingToolLabel(row.name);
    }
    return (
      <Say
        k={STEP[now.step]}
        fill={{
          server: name(now.server),
          tool: <code>{name(now.tool ?? "")}</code>,
        }}
      />
    );
  }
  const { how, server, tool, query, fault } = outside;
  const quoted = query == null || query === "" ? null : <>“{name(query)}”</>;
  switch (how) {
    case "lookup":
      return (
        <>
          {quoted === null ? (
            SERVER_COPY["line.lookupAll"]
          ) : (
            <Say k="line.lookup" fill={{ query: quoted }} />
          )}
          {signInText(outside, name)}
        </>
      );
    case "search":
      return <Say k="line.search" fill={{ query: quoted }} />;
    case "read":
      return SERVER_COPY["line.read"];
    default:
      if (how === "denied" && now?.step === "refused") {
        return <Say k="line.notStarted" fill={{ server: name(now.server) }} />;
      }
      // A call that names no server svapna knows.
      if (server == null || tool == null) {
        return serverText(
          how === "done" ? "line.doneAlone" : "line.failedAlone",
          { name: row.name },
        );
      }
      return (
        <>
          <Say
            k={(fault == null ? undefined : SIGN_LINE[fault]) ?? LINE[how]}
            fill={{ server: name(server), tool: <code>{name(tool)}</code> }}
          />
          {restOf(outside).map((text) => (
            <span key={text}> · {text}</span>
          ))}
        </>
      );
  }
}

const namesOf = ({ outside, now }: ToolRow): number =>
  [
    outside?.server ?? now?.server,
    outside?.tool ?? now?.tool,
    outside?.query,
    outside?.signIn?.[0]?.server,
  ].reduce((n, text) => n + (text?.length ?? 0), 0);

// A line has at most two lines of text; its names give way until it does.
function FittedLine({ row }: { row: ToolRow }) {
  const at = useRef<HTMLSpanElement>(null);
  const [{ max, width }, setFit] = useState({ max: WHOLE_NAME, width: 0 });
  const isLong = namesOf(row) > 2 * LEAST_NAME;
  useLayoutEffect(() => {
    const el = at.current;
    if (el === null || !isLong) {
      return undefined;
    }
    const box = el.parentElement ?? el;
    const two = 2.5 * parseFloat(getComputedStyle(el).lineHeight);
    if (el.offsetHeight > two && max > LEAST_NAME) {
      setFit((was) => ({
        ...was,
        max: Math.max(LEAST_NAME, Math.floor(was.max * 0.85)),
      }));
    }
    if (typeof ResizeObserver === "undefined") {
      return undefined;
    }
    const watch = new ResizeObserver(() => {
      if (box.clientWidth !== width) {
        setFit({ max: WHOLE_NAME, width: box.clientWidth });
      }
    });
    watch.observe(box);
    return () => {
      watch.disconnect();
    };
  }, [isLong, max, width, row]);
  return (
    <span ref={at} className="out-line">
      {lineOf(row, max)}
    </span>
  );
}

// The server's answer, drawn as text; a very long one opens in two steps.
function Kept({ text, isFound }: { text: string; isFound: boolean | null }) {
  const [isAsked, setIsAsked] = useState(false);
  // Whole while find stands in it, and it stays as it is when the bar closes (B2 CB11).
  const [wasFound, setWasFound] = useState(false);
  if (isFound !== null && isFound !== wasFound) {
    setWasFound(isFound);
  }
  const isWhole = isAsked || wasFound;
  const n = useMemo(() => Array.from(text).length, [text]);
  const rest = n - MAX_KEPT;
  const start = useMemo(
    () => splitPieces(namePieces(text, true), MAX_KEPT)[0],
    [text],
  );
  if (isWhole || rest <= 0) {
    return (
      <pre data-tool-result="">
        <Named text={text} lines />
      </pre>
    );
  }
  return (
    <>
      <pre>
        <Pieces pieces={start} />
      </pre>
      <p className="out-cut">
        {serverText("card.cut", {
          rest: rest.toLocaleString(),
          n: n.toLocaleString(),
        })}{" "}
        <Button
          kind="link"
          onClick={() => {
            setIsAsked(true);
          }}
        >
          {SERVER_COPY["card.showAll"]}
        </Button>
      </p>
    </>
  );
}

function Detail({
  line,
  result,
  text,
  isFound,
}: {
  // `null` in an older chat.
  line: OutsideLine | null;
  result: OutsideResult | undefined;
  // What the agent was given.
  text: string;
  // Whether find stands in this result; `null` without a find bar.
  isFound: boolean | null;
}) {
  if (line === null) {
    return (
      <pre data-tool-result="">
        <Named text={text} lines />
      </pre>
    );
  }
  const { how, sent } = line;
  const server = line.server ?? "";
  const { input, fault, serverText: theirs, kept } = result ?? {};
  const named = { server: <Named text={server} /> };
  // Of the calls that failed unsent, only an input that doesn't fit has words besides svapna's sentence.
  const isMisfit = how === "failed" && !sent;
  if (!isUse(how) || result === undefined) {
    return (
      <pre data-tool-result="">
        <Named text={text} lines />
      </pre>
    );
  }
  return (
    <>
      {line.byRule && sent && <p>{SERVER_COPY["line.rule"]}</p>}
      {fault != null && fault !== "" ? (
        <p data-tool-result="">
          <Named text={fault} lines />
        </p>
      ) : (
        how === "notSent" && <p>{SERVER_COPY["line.notSentWhy"]}</p>
      )}
      {OPEN_END.has(how) && (
        <p>
          <Say k="line.look" fill={named} />
        </p>
      )}
      {theirs != null && theirs !== "" && (
        <Theirs server={server} k={isMisfit ? "line.misfit" : "line.wrote"}>
          <pre data-tool-result="">
            <Named text={theirs} lines />
          </pre>
        </Theirs>
      )}
      {input != null && (
        <>
          <p>{SERVER_COPY[sent ? "line.sent" : "line.wouldSend"]}</p>
          <pre data-tool-result="">
            <Named text={JSON.stringify(input, null, 2)} lines />
          </pre>
        </>
      )}
      {line.isEmpty && (
        <p>
          <Say k="line.nothing" fill={named} />
        </p>
      )}
      {!line.isEmpty && kept != null && kept !== "" && (
        <Theirs server={server} k="line.answer">
          <Kept text={kept} isFound={isFound} />
        </Theirs>
      )}
    </>
  );
}

export function OutsideToolLine({
  row,
  chatId,
  store,
}: {
  row: ToolRow;
  chatId: string;
  store: AppStore;
}) {
  const [open, toggle] = useToolLine(store, chatId, row.id);
  const { outside, resultSeq } = row;
  const isFound = useAppState(store, ({ finding }) =>
    finding === null ? null : finding.into === row.id,
  );
  useEffect(() => {
    if (open && resultSeq !== null) {
      void store.fetchToolResult(chatId, resultSeq, true);
    }
  }, [store, chatId, open, resultSeq]);
  const key = resultSeq === null ? "" : `${chatId}:${String(resultSeq)}`;
  const text = useAppState(store, (s) => s.toolResults[key]);
  const result = useAppState(store, (s) => s.outsideResults[key]);
  if (resultSeq === null) {
    return (
      <div className="row tool pending">
        <FittedLine row={row} />
      </div>
    );
  }
  const isBad =
    outside === null
      ? row.outcome === "error"
      : BAD.has(outside.how) || outside.fault != null;
  const needy = outside?.signIn?.[0];
  return (
    <div className={`row tool out-lines ${isBad ? "error" : "ok"}`}>
      <Fold
        open={open}
        onToggle={toggle}
        line={<FittedLine row={row} />}
        between={
          needy !== undefined && (
            <Button
              kind="link"
              className="out-sign"
              onClick={() => {
                store.openHeldServers(needy.serverId);
              }}
            >
              {SERVER_COPY["in.open"]}
            </Button>
          )
        }
      >
        <div className="tool-detail" data-tool-detail="">
          {text === undefined ? (
            <p data-tool-result="">{LIVE_COPY.loading}</p>
          ) : (
            <Detail
              line={outside}
              result={result}
              text={text}
              isFound={isFound}
            />
          )}
        </div>
      </Fold>
      <RowTime at={row.at} onHover />
    </div>
  );
}
