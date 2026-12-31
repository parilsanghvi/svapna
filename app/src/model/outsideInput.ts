// What a call sends, cut openly for its card (V2.6 MCP5 B2a); nothing is left out without a word.
import { namePieces } from "./escape";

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
  shown: string;
  cut: Cut | null;
}

export interface InputRow {
  name: string;
  whole: string;
  shown: CutText;
}

export function oddCount(text: string): number {
  return text
    .split("\n")
    .flatMap((line) => namePieces(line.replaceAll("\t", " ")))
    .filter((piece) => "escape" in piece).length;
}

// The first characters or lines, whichever ends first, so that empty lines can't push text out of sight.
export function cutText(text: string, max = MAX_CHARS): CutText {
  const chars = Array.from(text);
  const lines = text.split("\n");
  const isLong = chars.length > max;
  const byLines =
    lines.length > MAX_LINES ? lines.slice(0, MAX_LINES).join("\n") : null;
  if (byLines !== null && Array.from(byLines).length <= max) {
    const rest = lines.length - MAX_LINES;
    return {
      shown: byLines,
      cut: {
        unit: "lines",
        n: lines.length,
        rest,
        odd: oddCount(text.slice(byLines.length)),
      },
    };
  }
  if (!isLong) {
    return { shown: text, cut: null };
  }
  const shown = chars.slice(0, max).join("");
  return {
    shown,
    cut: {
      unit: "characters",
      n: chars.length,
      rest: chars.length - max,
      odd: oddCount(chars.slice(max).join("")),
    },
  };
}

function cutList(list: readonly unknown[], whole: string): CutText {
  if (Array.from(whole).length <= MAX_CHARS) {
    return { shown: whole, cut: null };
  }
  let shown = "[";
  let used = 0;
  for (const entry of list) {
    const text = `${JSON.stringify(entry)}, `;
    if (Array.from(shown + text).length > MAX_CHARS) {
      break;
    }
    shown += text;
    used += 1;
  }
  // One entry that is too long by itself is cut as text.
  if (used === 0) {
    return cutText(whole);
  }
  return {
    shown,
    cut: {
      unit: "entries",
      n: list.length,
      rest: list.length - used,
      odd: oddCount(JSON.stringify(list.slice(used))),
    },
  };
}

function rowOf(name: string, value: unknown): InputRow {
  if (typeof value === "string") {
    return { name, whole: value, shown: cutText(value) };
  }
  if (Array.isArray(value)) {
    const list = value as readonly unknown[];
    const whole = `[${list.map((entry) => JSON.stringify(entry)).join(", ")}]`;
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
