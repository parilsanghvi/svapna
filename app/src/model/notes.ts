// Notes on the lines of a change: what the changes page holds of them, and the one message they become (b4 NT).
import type { ChatState } from "../generated/ChatState";
import {
  type ChangeLine,
  type ChangesState,
  momentOf,
  overCopy,
} from "./changes";
import type { ChatView } from "./chat";
import { escapePieces, escapedText } from "./escape";

export const NOTES_MAX = 20;
export const NOTE_LENGTH = 1000;
const QUOTE_LENGTH = 120;
const LEFT_SHOWN_FROM = 15;

// A line of a file's diff, by its place in `changeLines`.
export interface LinePlace {
  path: string;
  at: number;
}

export interface ChangeNote extends LinePlace {
  line: Extract<ChangeLine, { kind: "line" }>;
  text: string;
}

export interface Notes {
  kept: readonly ChangeNote[];
  // The open field; its words count as a note.
  field: ChangeNote | null;
  // The last click asked for one note too many.
  isFull: boolean;
}

export const NO_NOTES: Notes = { kept: [], field: null, isFull: false };

export const NOTES_COPY = {
  hint: "Click a line to write a note",
  label: (n: number) => `Note on line ${String(n)}`,
  keep: "Keep note",
  keys: "Ctrl+Enter keeps it",
  cancel: "Cancel",
  edit: "Edit",
  remove: "Delete",
  removeAll: "Delete all",
  send: "Send",
  copy: "Copy",
  copied: "Copied",
  sends: "Send gives the model your notes and the lines they are on.",
  movedOn: "The chat has moved on, so they can only be copied.",
  offline: "svapna isn't connected, so they can't be sent now.",
  noted: "Has a note",
  notSent: "svapna couldn't send them.",
  notCopied: "svapna couldn't copy them.",
  full: `${String(NOTES_MAX)} notes is the most for one message.`,
  tooLong: (n: number) =>
    `${String(n)} ${n === 1 ? "character" : "characters"} too many`,
  stay: "Keep writing",
  leave: "Delete them and leave",
  close: "Close and delete the notes",
  count: (n: number) => (n === 1 ? "1 note" : `${String(n)} notes`),
  left: (n: number) => `${String(n)} left`,
  askAll: (n: number) => `Delete ${NOTES_COPY.count(n)}?`,
  askLeave: (n: number) =>
    `You have ${NOTES_COPY.count(n)} that you haven't sent.`,
};

const isAt = (note: LinePlace, { path, at }: LinePlace) =>
  note.path === path && note.at === at;

// NT5: how many characters a note has over its limit; an emoji is one.
export const overLength = (text: string): number =>
  Math.max(0, Array.from(text.trim()).length - NOTE_LENGTH);

const hasWords = (note: ChangeNote | null): note is ChangeNote =>
  note !== null && note.text.trim() !== "";

// Every note with words, the open field's too.
export function allNotes({ kept, field }: Notes): ChangeNote[] {
  return hasWords(field)
    ? [...kept.filter((note) => !isAt(note, field)), field]
    : [...kept];
}

// NT1, NT7: a field at this line, with the words of a field that was open kept first; one that is too long stays open instead.
export function openField(
  notes: Notes,
  place: LinePlace,
  line: ChangeNote["line"],
): Notes {
  const { field } = notes;
  if (field !== null && (isAt(field, place) || overLength(field.text) > 0)) {
    return notes;
  }
  const kept = allNotes(notes);
  const known = kept.find((note) => isAt(note, place));
  return known === undefined && kept.length >= NOTES_MAX
    ? { kept, field: null, isFull: true }
    : { kept, field: known ?? { ...place, line, text: "" }, isFull: false };
}

export function writeField(notes: Notes, text: string): Notes {
  return notes.field === null
    ? notes
    : { ...notes, field: { ...notes.field, text } };
}

export function keepField(notes: Notes): Notes {
  return hasWords(notes.field) && overLength(notes.field.text) === 0
    ? { kept: allNotes(notes), field: null, isFull: false }
    : notes;
}

export function closeField(notes: Notes): Notes {
  return { ...notes, field: null, isFull: false };
}

export function removeNote(notes: Notes, place: LinePlace): Notes {
  return {
    ...notes,
    kept: notes.kept.filter((note) => !isAt(note, place)),
    isFull: false,
  };
}

// NT5: how many more fit, once that is worth knowing.
export function notesLeft(count: number): number | null {
  return count >= LEFT_SHOWN_FROM ? NOTES_MAX - count : null;
}

// NT1, NT2, NT9: whether no new note can be written, and none sent, on this page any more.
export function hasMovedOn(
  view: ChatView | undefined,
  state: ChatState | null,
  { of, start }: ChangesState,
): boolean {
  const now = momentOf(view);
  return (
    state === "running" ||
    state === "interrupted" ||
    view === undefined ||
    view.deleted ||
    overCopy(view, of) !== null ||
    now.newestTask !== start.newestTask ||
    (start.card !== null && now.card !== start.card) ||
    (of.kind === "finished" && now.newestTask !== of.taskId)
  );
}

const SIDE = {
  "+": "added",
  "-": "removed",
  " ": "unchanged",
} as const;

// As the page shows it, never cut inside a code.
function quoteOf(text: string): string {
  let quote = "";
  let length = 0;
  for (const piece of escapePieces(text)) {
    const parts = "text" in piece ? Array.from(piece.text) : [piece.escape];
    for (const part of parts) {
      length += part.length > 2 ? part.length : 1;
      if (length > QUOTE_LENGTH) {
        return `${quote}\u2026`;
      }
      quote += part;
    }
  }
  return quote;
}

// NT3, NT8: the notes in the page's order, each with its file, its line and the line's text on one line.
export function notesMessage(
  notes: readonly ChangeNote[],
  paths: readonly string[],
): string {
  const place = new Map(paths.map((path, i) => [path, i]));
  const sorted = [...notes].sort(
    (a, b) =>
      (place.get(a.path) ?? 0) - (place.get(b.path) ?? 0) || a.at - b.at,
  );
  const parts = sorted.map(({ path, line, text }, i) => {
    const file = line.sign === "-" ? "old" : "new";
    return [
      `${String(i + 1)}. ${escapedText(path, true)}, ${SIDE[line.sign]} line ${String(line.n)} of the ${file} file:`,
      "",
      `> ${quoteOf(line.text)}`,
      "",
      text.trim(),
    ].join("\n");
  });
  return ["My notes on lines of the change:", ...parts].join("\n\n");
}
