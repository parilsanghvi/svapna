// The composer's span model (P1.6 S6, C17 to C20): typed and pasted text tracked apart, long pastes as chips by position.
import type { ChatPicture } from "../generated/ChatPicture";
import type { ChatPictureResult } from "../generated/ChatPictureResult";
import type { SpanOrigin } from "../generated/SpanOrigin";
import type { UserMessageSpan } from "../generated/UserMessageSpan";

export const CHIP_MAX_LINES = 10;
export const CHIP_MAX_CHARS = 800;

export function lineCount(text: string): number {
  const parts = text.split(/\r\n|\r|\n/);
  if (parts.length > 1 && parts[parts.length - 1] === "") {
    parts.pop();
  }
  return parts.length;
}

export function charCount(text: string): number {
  return Array.from(text).length;
}

export function isLongPaste(text: string): boolean {
  return lineCount(text) > CHIP_MAX_LINES || charCount(text) > CHIP_MAX_CHARS;
}

export type Segment =
  | { kind: "text"; text: string; origin: SpanOrigin }
  | { kind: "chip"; text: string; label: string };

// A picture in the message box; `bytes` are the cleaned ones, kept to add it again after a new connection (b8 ST6).
export interface DraftPicture {
  key: number;
  isReady: boolean;
  picture: ChatPicture | null;
  bytes: ChatPictureResult | null;
}

export interface DraftSnapshot {
  segments: readonly Segment[];
  nextChip: number;
}

export interface EditResult {
  caret: number;
  // True when the draft differs from what the textarea now shows (a chip was taken whole, or typing moved out of it).
  rewritten: boolean;
}

function displayOf(seg: Segment): string {
  return seg.kind === "chip" ? seg.label : seg.text;
}

function normalize(segments: Segment[]): Segment[] {
  const out: Segment[] = [];
  for (const seg of segments) {
    if (seg.kind === "text" && seg.text === "") {
      continue;
    }
    const last = out[out.length - 1];
    if (
      seg.kind === "text" &&
      last?.kind === "text" &&
      last.origin === seg.origin
    ) {
      out[out.length - 1] = { ...last, text: last.text + seg.text };
    } else {
      out.push(seg);
    }
  }
  return out;
}

export class Draft {
  private segments: Segment[] = [];
  private nextChip = 1;
  private pictures: readonly DraftPicture[] = [];
  private filled: string | null = null;
  private readonly undo: { before: DraftSnapshot; after: DraftSnapshot }[] = [];
  private readonly redo: { before: DraftSnapshot; after: DraftSnapshot }[] = [];
  private readonly listeners = new Set<() => void>();

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  private changed(): void {
    if (this.filled !== null && !this.display().startsWith(this.filled)) {
      this.filled = null;
    }
    for (const l of this.listeners) {
      l();
    }
  }

  getSegments(): readonly Segment[] {
    return this.segments;
  }

  display(): string {
    return this.segments.map(displayOf).join("");
  }

  snapshot(): DraftSnapshot {
    return { segments: [...this.segments], nextChip: this.nextChip };
  }

  private restore(s: DraftSnapshot): void {
    this.segments = [...s.segments];
    this.nextChip = s.nextChip;
    this.changed();
  }

  // Widens a range so a chip it touches is taken whole; a caret strictly inside a chip moves after it.
  private widen(start: number, end: number): [number, number] {
    let s = start;
    let e = end;
    let pos = 0;
    for (const seg of this.segments) {
      const segStart = pos;
      const segEnd = pos + displayOf(seg).length;
      if (seg.kind === "chip") {
        if (s < e) {
          if (s < segEnd && e > segStart) {
            s = Math.min(s, segStart);
            e = Math.max(e, segEnd);
          }
        } else if (s > segStart && s < segEnd) {
          s = segEnd;
          e = segEnd;
        }
      }
      pos = segEnd;
    }
    return [s, e];
  }

  // The segments before `at` and from `at` on; `at` never falls inside a chip.
  private split(at: number): [Segment[], Segment[]] {
    const before: Segment[] = [];
    const after: Segment[] = [];
    let pos = 0;
    for (const seg of this.segments) {
      const len = displayOf(seg).length;
      if (pos + len <= at) {
        before.push(seg);
      } else if (pos >= at) {
        after.push(seg);
      } else if (seg.kind === "text") {
        before.push({ ...seg, text: seg.text.slice(0, at - pos) });
        after.push({ ...seg, text: seg.text.slice(at - pos) });
      } else {
        before.push(seg);
      }
      pos += len;
    }
    return [before, after];
  }

  private replace(start: number, end: number, middle: Segment[]): void {
    if (start < (this.filled?.length ?? 0)) {
      this.filled = null;
    }
    const [before] = this.split(start);
    const [, after] = this.split(end);
    this.segments = normalize([...before, ...middle, ...after]);
  }

  // Applies an edit the textarea made: [start, end) of the old display replaced by `inserted` (S6, C19).
  applyEdit(
    start: number,
    end: number,
    inserted: string,
    origin: SpanOrigin,
  ): EditResult {
    const [s, e] = this.widen(start, end);
    const tookChip = this.segments.some((seg, i) => {
      if (seg.kind !== "chip") {
        return false;
      }
      const at = this.segments
        .slice(0, i)
        .reduce((n, x) => n + displayOf(x).length, 0);
      return s <= at && at + seg.label.length <= e && e > s;
    });
    const before = this.snapshot();
    this.replace(s, e, [{ kind: "text", text: inserted, origin }]);
    if (tookChip) {
      this.pushUndo(before);
    }
    this.changed();
    return {
      caret: s + inserted.length,
      rewritten: s !== start || e !== end,
    };
  }

  // A long paste over [start, end): one chip that holds the full text (S6, C19).
  insertChip(start: number, end: number, text: string): number {
    const [s, e] = this.widen(start, end);
    const lines = lineCount(text);
    const label = `[Pasted text #${String(this.nextChip)} +${String(lines)} ${lines === 1 ? "line" : "lines"}]`;
    const before = this.snapshot();
    this.nextChip += 1;
    this.replace(s, e, [{ kind: "chip", text, label }]);
    this.pushUndo(before);
    this.changed();
    return s + label.length;
  }

  // B2 AT3: a file's path in place of the typed @ and its letters; it counts as pasted, and Ctrl+Z takes it back.
  insertPath(start: number, end: number, path: string): number {
    const before = this.snapshot();
    const text = `${path} `;
    const to = this.display()[end] === " " ? end + 1 : end;
    this.replace(start, to, [{ kind: "text", text, origin: "pasted" }]);
    this.pushUndo(before);
    this.changed();
    return start + text.length;
  }

  // The full text of [start, end), a chip touched counting whole, for copy and cut (C19).
  textOf(
    start: number,
    end: number,
  ): { text: string; start: number; end: number } {
    const [s, e] = this.widen(start, end);
    let pos = 0;
    let text = "";
    for (const seg of this.segments) {
      const len = displayOf(seg).length;
      const segStart = pos;
      pos += len;
      if (pos <= s || segStart >= e) {
        continue;
      }
      text +=
        seg.kind === "chip"
          ? seg.text
          : seg.text.slice(
              Math.max(0, s - segStart),
              Math.min(len, e - segStart),
            );
    }
    return { text, start: s, end: e };
  }

  // Whether [start, end) overlaps a chip, or a caret sits inside one.
  touchesChip(start: number, end: number): boolean {
    const [s, e] = this.widen(start, end);
    if (s !== start || e !== end) {
      return true;
    }
    let pos = 0;
    for (const seg of this.segments) {
      const len = displayOf(seg).length;
      if (seg.kind === "chip" && pos < end && pos + len > start) {
        return true;
      }
      pos += len;
    }
    return false;
  }

  private pushUndo(before: DraftSnapshot): void {
    this.undo.push({ before, after: this.snapshot() });
    this.redo.length = 0;
  }

  // Undo of a chip insert or delete, when the draft still shows what that change left (C19).
  undoChip(): boolean {
    const top = this.undo[this.undo.length - 1];
    if (top === undefined || this.display() !== Draft.render(top.after)) {
      return false;
    }
    this.undo.pop();
    this.redo.push(top);
    this.restore(top.before);
    return true;
  }

  redoChip(): boolean {
    const top = this.redo[this.redo.length - 1];
    if (top === undefined || this.display() !== Draft.render(top.before)) {
      return false;
    }
    this.redo.pop();
    this.undo.push(top);
    this.restore(top.after);
    return true;
  }

  private static render(s: DraftSnapshot): string {
    return s.segments.map(displayOf).join("");
  }

  // The message as sent: chips expanded, same-origin neighbours merged, no empty span (S6, P1.2 S23).
  spans(): UserMessageSpan[] {
    const out: UserMessageSpan[] = [];
    for (const seg of this.segments) {
      const origin: SpanOrigin = seg.kind === "chip" ? "pasted" : seg.origin;
      if (seg.text === "") {
        continue;
      }
      const last = out[out.length - 1];
      if (last?.origin === origin) {
        out[out.length - 1] = { text: last.text + seg.text, origin };
      } else {
        out.push({ text: seg.text, origin });
      }
    }
    return out;
  }

  // B2 Q1: the list of commands put these letters in, which counts as typing the command, and as nothing else.
  markFilled(): void {
    this.filled = this.display();
  }

  // The letters of a command that takes words after it.
  isFilled(letters: string): boolean {
    return this.filled?.startsWith(letters) === true;
  }

  isTypedCommand(): boolean {
    return (
      this.segments.every((s) => s.kind === "text" && s.origin === "typed") ||
      this.display().trimEnd() === this.filled
    );
  }

  // Whitespace-only or empty: not sent (C18).
  isBlank(): boolean {
    return this.segments.every((s) => s.text.trim() === "");
  }

  // No text and no picture.
  isEmpty(): boolean {
    return this.segments.length === 0 && this.pictures.length === 0;
  }

  getPictures(): readonly DraftPicture[] {
    return this.pictures;
  }

  holds(key: number): boolean {
    return this.pictures.some((p) => p.key === key);
  }

  setPictures(pictures: readonly DraftPicture[]): void {
    if (pictures.length > 0 || this.pictures.length > 0) {
      this.pictures = pictures;
      this.changed();
    }
  }

  putPicture(key: number, as: Omit<DraftPicture, "key">): void {
    if (this.holds(key)) {
      this.setPictures(
        this.pictures.map((p) => (p.key === key ? { ...as, key } : p)),
      );
    }
  }

  dropPicture(key: number): void {
    if (this.holds(key)) {
      this.setPictures(this.pictures.filter((p) => p.key !== key));
    }
  }

  // Restored or pulled-back spans go after the draft, each entry after a newline when the draft is not empty (Q7, C17).
  appendRestored(spans: readonly UserMessageSpan[]): void {
    const added: Segment[] = [];
    if (this.segments.length > 0) {
      added.push({ kind: "text", text: "\n", origin: "pasted" });
    }
    this.add([...added, ...this.segmentsOf(spans)]);
    this.undo.length = 0;
    this.redo.length = 0;
    this.changed();
  }

  // A sent message back in the empty box, each part with its stored origin; Ctrl+Z takes it out again (B1 UP2, UP6).
  bringBack(spans: readonly UserMessageSpan[]): void {
    const before = this.snapshot();
    this.add(this.segmentsOf(spans));
    this.pushUndo(before);
    this.changed();
  }

  private add(added: readonly Segment[]): void {
    this.segments = normalize([...this.segments, ...added]);
  }

  private segmentsOf(spans: readonly UserMessageSpan[]): Segment[] {
    return spans.map(({ text, origin }) => {
      if (origin === "typed") {
        return { kind: "text", text, origin };
      }
      if (!isLongPaste(text)) {
        return { kind: "text", text, origin: "pasted" };
      }
      const lines = lineCount(text);
      const label = `[Pasted text #${String(this.nextChip)} +${String(lines)} ${lines === 1 ? "line" : "lines"}]`;
      this.nextChip += 1;
      return { kind: "chip", text, label };
    });
  }

  // The preferences box as it is stored: every span plain text, also a long one (V2.5 D10b PB1).
  load(spans: readonly UserMessageSpan[]): void {
    this.segments = normalize(
      spans.map(({ text, origin }) => ({ kind: "text", text, origin })),
    );
    this.undo.length = 0;
    this.redo.length = 0;
    this.changed();
  }

  // After a successful send: no text, and chip numbers start again from 1 (S6, C19).
  clear(): void {
    this.segments = [];
    this.nextChip = 1;
    this.undo.length = 0;
    this.redo.length = 0;
    this.changed();
  }
}

// Which origin an input type gives inserted text: only keystrokes and text-service commits are typed (S6, C20).
export function originOf(inputType: string): SpanOrigin {
  switch (inputType) {
    case "insertText":
    case "insertLineBreak":
    case "insertParagraph":
    case "insertCompositionText":
    case "insertFromComposition":
      return "typed";
    default:
      return "pasted";
  }
}
