// Old and new side by side, one under the other in a narrow window; what differs is struck out or underlined as well as coloured (V2.6 MCP5).
import type { ReactNode } from "react";
import { type ComparePart, compared } from "../../model/compare";
import {
  SERVER_COPY,
  type ServerKey,
  serverText,
} from "../../model/serverCopy";
import { Pieces } from "../AskCard";

function Side({
  when,
  parts,
  isNew,
}: {
  when: ServerKey;
  parts: readonly ComparePart[] | null;
  isNew: boolean;
}) {
  const Changed = isNew ? "ins" : "del";
  return (
    <div className="col">
      <div className="when">{SERVER_COPY[when]}</div>
      <div className="box">
        {parts === null && (
          <span className="gap">{SERVER_COPY["chg.none"]}</span>
        )}
        {parts?.map((part, i) => {
          if (part.kind === "gap") {
            return (
              <span key={i} className="gap">
                {serverText("chg.skip", { n: part.n.toLocaleString() })}
              </span>
            );
          }
          const text = <Pieces key={i} pieces={part.pieces} />;
          return part.kind === "changed" ? (
            <Changed key={i}>{text}</Changed>
          ) : (
            text
          );
        })}
      </div>
    </div>
  );
}

export function Pair({
  what,
  before,
  now,
  whenBefore = "held.then",
  whenNow = "held.now",
}: {
  what: ReactNode;
  // `null` for a side that isn't there.
  before: string | null;
  now: string | null;
  whenBefore?: ServerKey;
  whenNow?: ServerKey;
}) {
  const sides = compared(before ?? "", now ?? "");
  return (
    <div className="ts-pair">
      <div className="what">{what}</div>
      <Side
        when={whenBefore}
        parts={before === null ? null : sides.before}
        isNew={false}
      />
      <Side when={whenNow} parts={now === null ? null : sides.now} isNew />
    </div>
  );
}
