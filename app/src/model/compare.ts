// Two versions of a text side by side: what is the same at both ends, and what differs between (V2.6 MCP5).
export type ComparePart =
  { kind: "same" | "changed"; text: string } | { kind: "gap"; n: number };

export interface Compared {
  before: readonly ComparePart[];
  now: readonly ComparePart[];
}

// An equal end longer than this is shortened to what stands beside the change.
const LONG_END = 400;
const KEPT_END = 60;

function sameStart(a: readonly string[], b: readonly string[]): number {
  let n = 0;
  while (n < a.length && n < b.length && a[n] === b[n]) {
    n += 1;
  }
  return n;
}

const same = (chars: readonly string[]): ComparePart[] =>
  chars.length === 0 ? [] : [{ kind: "same", text: chars.join("") }];

const changed = (chars: readonly string[]): ComparePart[] =>
  chars.length === 0 ? [] : [{ kind: "changed", text: chars.join("") }];

const gap = (n: number): ComparePart => ({ kind: "gap", n });

export function compared(before: string, now: string): Compared {
  const [a, b] = [Array.from(before), Array.from(now)];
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
  const side = (chars: readonly string[]) => [
    ...shownHead,
    ...changed(chars.slice(start, chars.length - end)),
    ...shownTail,
  ];
  return { before: side(a), now: side(b) };
}
