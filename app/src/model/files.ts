// The file list after an @ in the message box: which letters it goes by and what a choice puts in (B2 AT).
import type { Draft } from "./draft";
import { MOST_QUERY, fold } from "./finds";

export const FILES_COPY = {
  label: "Files",
  loading: "Loading files…",
  none: "No matching files. Esc closes this.",
  cut: "More files than svapna lists here.",
};

export interface AtWord {
  // Where the @ stands.
  start: number;
  // The letters between it and the caret.
  word: string;
}

// AT1: the typed @ that the caret stands behind, at the start or after a space or line break.
export function atWordOf(draft: Draft, caret: number): AtWord | null {
  const found = /(?:^|\s)@([^\s@]*)$/.exec(draft.display().slice(0, caret));
  if (found === null) {
    return null;
  }
  const word = found[1] ?? "";
  const start = caret - word.length - 1;
  let pos = 0;
  for (const segment of draft.getSegments()) {
    const text = segment.kind === "chip" ? segment.label : segment.text;
    if (start < pos + text.length) {
      return segment.kind === "text" && segment.origin === "typed"
        ? { start, word }
        : null;
    }
    pos += text.length;
  }
  return null;
}

export const fitsWord = (path: string, word: string): boolean =>
  fold(path).includes(fold(word));

export const isAskable = (word: string): boolean =>
  Array.from(word).length <= MOST_QUERY;

// AT3, Q11: a path with a space goes in backticks, one that holds a backtick as it is.
export const pathText = (path: string): string =>
  /\s/.test(path) && !path.includes("`") ? `\`${path}\`` : path;

// AT2: the folder may be cut, the file's name stays.
export function pathParts(path: string): { folder: string; name: string } {
  const at = Math.max(path.lastIndexOf("/"), 0);
  return { folder: path.slice(0, at), name: path.slice(at) };
}
