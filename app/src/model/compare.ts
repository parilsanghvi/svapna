// Two versions of a text side by side: what is the same at both ends, and what differs between (V2.6 MCP5).
import { type Piece, namePieces } from "./escape";

export type ComparePart =
  | { kind: "same" | "changed"; pieces: readonly Piece[] }
  | { kind: "gap"; n: number };

export interface Compared {
  before: readonly ComparePart[];
  now: readonly ComparePart[];
}

// An equal end longer than this is shortened to what stands beside the change.
const LONG_END = 400;
const KEPT_END = 60;

// One character, or the code that stands for it; a letter that passes for another is told by its whole word, so before any cut.
const cellsOf = (text: string): Piece[] =>
  namePieces(text, true).flatMap((piece): Piece[] =>
    "text" in piece
      ? Array.from(piece.text, (char) => ({ text: char }))
      : [piece],
  );

const isSame = (a: Piece | undefined, b: Piece | undefined): boolean =>
  JSON.stringify(a) === JSON.stringify(b);

function sameStart(a: readonly Piece[], b: readonly Piece[]): number {
  let n = 0;
  while (n < a.length && n < b.length && isSame(a[n], b[n])) {
    n += 1;
  }
  return n;
}

// Neighbouring characters go together, so that a long text isn't thousands of parts.
function joined(cells: readonly Piece[]): Piece[] {
  const pieces: Piece[] = [];
  let plain = "";
  for (const cell of cells) {
    if ("text" in cell) {
      plain += cell.text;
    } else {
      pieces.push(...(plain === "" ? [] : [{ text: plain }]), cell);
      plain = "";
    }
  }
  return plain === "" ? pieces : [...pieces, { text: plain }];
}

const same = (cells: readonly Piece[]): ComparePart[] =>
  cells.length === 0 ? [] : [{ kind: "same", pieces: joined(cells) }];

const changed = (cells: readonly Piece[]): ComparePart[] =>
  cells.length === 0 ? [] : [{ kind: "changed", pieces: joined(cells) }];

const gap = (n: number): ComparePart => ({ kind: "gap", n });

export function compared(before: string, now: string): Compared {
  const [a, b] = [cellsOf(before), cellsOf(now)];
  const start = sameStart(a, b);
  const end = sameStart(
    a.slice(start).toReversed(),
    b.slice(start).toReversed(),
  );
  const head = a.slice(0, start);
  const tail = a.slice(a.length - end);
  const shownHead =
    head.length > LONG_END
      ? [gap(head.length - KEPT_END), ...same(head.slice(-KEPT_END))]
      : same(head);
  const shownTail =
    tail.length > LONG_END
      ? [...same(tail.slice(0, KEPT_END)), gap(tail.length - KEPT_END)]
      : same(tail);
  const side = (cells: readonly Piece[]) => [
    ...shownHead,
    ...changed(cells.slice(start, cells.length - end)),
    ...shownTail,
  ];
  return { before: side(a), now: side(b) };
}
