// Old and new side by side, one under the other in a narrow window; what differs is struck out or underlined as well as coloured (V2.6 MCP5).
import type { ReactNode } from "react";
import { type ComparePart, compared } from "../../model/compare";
import {
  SERVER_COPY,
  type ServerKey,
  serverText,
} from "../../model/serverCopy";
import { Escaped } from "../AskCard";

function Side({
  when,
  parts,
  isNew,
}: {
  when: ServerKey;
  parts: readonly ComparePart[];
  isNew: boolean;
}) {
  const Changed = isNew ? "ins" : "del";
  return (
    <div className="col">
      <div className="when">{SERVER_COPY[when]}</div>
      <div className="box">
        {parts.map((part, i) => {
          if (part.kind === "gap") {
            return (
              <span key={i} className="gap">
                {serverText("chg.skip", { n: part.n.toLocaleString() })}
              </span>
            );
          }
          const text = <Escaped key={i} text={part.text} />;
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
  before: string;
  now: string;
  whenBefore?: ServerKey;
  whenNow?: ServerKey;
}) {
  const sides = compared(before, now);
  return (
    <div className="ts-pair">
      <div className="what">{what}</div>
      <Side when={whenBefore} parts={sides.before} isNew={false} />
      <Side when={whenNow} parts={sides.now} isNew />
    </div>
  );
}
