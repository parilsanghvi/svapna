// What a call sends, cut openly for its card (V2.6 MCP5 B2a); nothing is left out without a word.
import { type Piece, namePieces, splitPieces } from "./escape";

const MAX_CHARS = 600;
const MAX_LINES = 10;
export const MAX_INPUTS = 10;

export type CutUnit = "characters" | "lines" | "entries";

export interface Cut {
  unit: CutUnit;
  // All of them, and how many aren't shown.
  n: number;
  rest: number;
  // How many characters of the hidden part can't be seen or pass for others.
  odd: number;
}

export interface CutText {
  shown: readonly Piece[];
  cut: Cut | null;
}

export interface InputRow {
  name: string;
  whole: string;
  shown: CutText;
}

const codesIn = (pieces: readonly Piece[]): number =>
  pieces.filter((piece) => "escape" in piece).length;

export const oddCount = (text: string): number =>
  codesIn(namePieces(text, true));

function cutAt(text: string, at: number, cut: Omit<Cut, "odd">): CutText {
  const [shown, hidden] = splitPieces(namePieces(text, true), at);
  return { shown, cut: { ...cut, odd: codesIn(hidden) } };
}

// The first characters or lines, whichever ends first, so that empty lines can't push text out of sight.
export function cutText(text: string, max = MAX_CHARS): CutText {
  const n = Array.from(text).length;
  const lines = text.split("\n");
  if (lines.length > MAX_LINES) {
    const at = Array.from(lines.slice(0, MAX_LINES).join("\n")).length;
    if (at <= max) {
      const rest = lines.length - MAX_LINES;
      return cutAt(text, at, { unit: "lines", n: lines.length, rest });
    }
  }
  return n > max
    ? cutAt(text, max, { unit: "characters", n, rest: n - max })
    : { shown: namePieces(text, true), cut: null };
}

function cutList(list: readonly string[], whole: string): CutText {
  if (Array.from(whole).length <= MAX_CHARS) {
    return { shown: namePieces(whole, true), cut: null };
  }
  // The bracket, and after each entry a comma and a space.
  let at = 1;
  let used = 0;
  for (const entry of list) {
    const next = at + Array.from(entry).length + 2;
    if (next > MAX_CHARS) {
      break;
    }
    at = next;
    used += 1;
  }
  // One entry that is too long by itself is cut as text.
  return used === 0
    ? cutText(whole)
    : cutAt(whole, at, {
        unit: "entries",
        n: list.length,
        rest: list.length - used,
      });
}

function rowOf(name: string, value: unknown): InputRow {
  if (typeof value === "string") {
    return { name, whole: value, shown: cutText(value) };
  }
  if (Array.isArray(value)) {
    const list = value.map((entry) => JSON.stringify(entry));
    const whole = `[${list.join(", ")}]`;
    return { name, whole, shown: cutList(list, whole) };
  }
  const isPlain = typeof value !== "object" || value === null;
  const whole = isPlain
    ? JSON.stringify(value)
    : JSON.stringify(value, null, 2);
  return { name, whole, shown: cutText(whole) };
}

export const inputRows = (input: Readonly<Record<string, unknown>>) =>
  Object.entries(input).map(([name, value]) => rowOf(name, value));
