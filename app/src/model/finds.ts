// What counts as a find (B2 FC2, Q3), the same rule as the daemon's `finding/text.rs`: letter case folded character by character, finds never overlap.
import { type Around, displayRows, type DisplayRow, type Undos } from "./fold";
import { type Row, isOutsideTool } from "./chat";
import { escapedText, nameText } from "./escape";
import type { OutsideHow } from "../generated/OutsideHow";
import type { OutsideResult } from "../generated/OutsideResult";

export const MOST_QUERY = 200;
export const MOST_MARKS = 200;

// Σ depends on its neighbours and İ becomes two characters, so with one of them each character is folded on its own; no fold changes a text's length.
export function fold(text: string): string {
  if (!/[\u0130\u03a3]/.test(text)) {
    return text.toLowerCase();
  }
  let out = "";
  for (const c of text) {
    const small = c.toLowerCase();
    out += small.length === c.length ? small : c;
  }
  return out;
}

export function placesOf(text: string, query: string): number[] {
  const places: number[] = [];
  const [inText, wanted] = [fold(text), fold(query)];
  if (wanted === "") {
    return places;
  }
  for (
    let at = inText.indexOf(wanted);
    at >= 0;
    at = inText.indexOf(wanted, at + wanted.length)
  ) {
    places.push(at);
  }
  return places;
}

export function countIn(texts: readonly string[], query: string): number {
  return texts.reduce((n, text) => n + placesOf(text, query).length, 0);
}

export function cutQuery(text: string): string {
  const [line = ""] = text.trim().split(/[\r\n]/, 1);
  return Array.from(line).slice(0, MOST_QUERY).join("");
}

// Whether an MCP tool was used, not only looked up or read on.
export const isUse = (how: OutsideHow): boolean =>
  how !== "lookup" && how !== "search" && how !== "read";

// The texts of a tool's result that its opened line shows; the daemon counts the same ones (`finding.rs`).
export function resultTexts(
  { name, outside }: Extract<Row, { kind: "tool" }>,
  text: string,
  kept: OutsideResult | undefined,
): string[] {
  if (!isOutsideTool(name)) {
    return [escapedText(text)];
  }
  if (outside === null || !isUse(outside.how) || kept === undefined) {
    return [nameText(text, true)];
  }
  const input = kept.input == null ? null : JSON.stringify(kept.input, null, 2);
  const answer = outside.isEmpty ? null : kept.kept;
  return [kept.fault, kept.serverText, input, answer]
    .filter((one) => one != null && one !== "")
    .map((one) => nameText(one ?? "", true));
}

// Every row of a chat with all its groups open, each with the group that holds it.
export function searchedRows(
  rows: Row[],
  running: boolean,
  undos: Undos,
  around: Around,
): { shown: DisplayRow; group: string | null }[] {
  const everyOpen = new Proxy<Record<string, true>>({}, { get: () => true });
  let group: string | null = null;
  return displayRows(rows, running, everyOpen, undos, around).map((shown) => {
    if (shown.kind === "toolGroup") {
      group = shown.group.id;
      return { shown, group: null };
    }
    const inGroup = shown.kind === "row" && shown.inGroup;
    return { shown, group: inGroup ? group : null };
  });
}

// One row's finds: its own, then those of its tool result.
export interface Found {
  key: string;
  group: string | null;
  own: number;
  result: number;
}

export interface Mark {
  key: string;
  at: number;
}

export const sizeOf = (f: Found): number => f.own + f.result;

export function totalOf(found: readonly Found[]): number {
  return found.reduce((n, f) => n + sizeOf(f), 0);
}

export function numberOf(found: readonly Found[], mark: Mark | null): number {
  let before = 0;
  for (const f of found) {
    if (f.key === mark?.key) {
      return before + Math.min(mark.at, sizeOf(f) - 1) + 1;
    }
    before += sizeOf(f);
  }
  return 0;
}

// FC4: the next or last find, round at both ends; from a row that has none left, its nearest neighbour.
export function stepFrom(
  found: readonly Found[],
  mark: Mark | null,
  by: 1 | -1,
): Mark | null {
  if (totalOf(found) === 0) {
    return null;
  }
  const from = found.findIndex((f) => f.key === mark?.key);
  const here = found[from];
  if (here !== undefined && mark !== null) {
    const at = mark.at + by;
    if (at >= 0 && at < sizeOf(here)) {
      return { key: here.key, at };
    }
  }
  const start = from >= 0 ? from : by === 1 ? -1 : 0;
  for (let i = 1; i <= found.length; i += 1) {
    const f = found[(start + by * i + found.length) % found.length];
    if (f !== undefined && sizeOf(f) > 0) {
      return { key: f.key, at: by === 1 ? 0 : sizeOf(f) - 1 };
    }
  }
  return null;
}

// FC1, FC1a: "3 of 1,000+".
export function countCopy(
  number: number,
  total: number,
  more: boolean,
): string {
  const n = (value: number) => value.toLocaleString("en-US");
  return `${n(number)} of ${n(total)}${more ? "+" : ""}`;
}

// SE6: the row that shows the message stored at `seq`; a finish summary stands with its finished task.
export function rowAt(
  searched: readonly { shown: DisplayRow }[],
  seq: number,
): string | null {
  const seqOf = (id: string) => Number(id.slice(1));
  let found: string | null = null;
  for (const { shown } of searched) {
    if (shown.kind === "closing") {
      if (found !== null && isFinish(searched, found)) {
        return shown.key;
      }
    } else if (shown.kind === "row") {
      if (seqOf(shown.row.id) > seq) {
        if (found !== null && !isFinish(searched, found)) {
          break;
        }
      } else if (
        ["user", "text", "planCard"].includes(shown.row.kind) ||
        seqOf(shown.row.id) === seq
      ) {
        found = shown.key;
      }
    }
  }
  return found;
}

function isFinish(
  searched: readonly { shown: DisplayRow }[],
  key: string,
): boolean {
  return searched.some(
    ({ shown }) =>
      shown.kind === "row" &&
      shown.key === key &&
      shown.row.kind === "tool" &&
      shown.row.name === "finish_task",
  );
}

export const FIND_COPY = {
  label: "Find in this chat",
  previous: "Previous find (Shift+F3)",
  next: "Next find (F3)",
  close: "Close find (Esc)",
};
