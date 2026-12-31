// The search over all chats: what the page holds and its words (B2 SE).
import type { ChatSearchResult } from "../generated/ChatSearchResult";
import type { FoundLine } from "../generated/FoundLine";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import { MOST_QUERY } from "./finds";
import type { MemoryOrigin } from "./memory";

const MOST_WORDS = 10;

export interface SearchState {
  text: string;
  phase: "idle" | "running" | "done";
  result: ChatSearchResult | null;
  error: string | null;
  origin: MemoryOrigin;
  // The line that was chosen and how far the page was scrolled, for the way back.
  from: string | null;
  scroll: number;
  // The chat that a line opened, which leads back here.
  backFrom: string | null;
}

export const SEARCH_COPY = {
  title: "Search all chats",
  words: "Words to look for",
  search: "Search",
  searching: "Searching…",
  stop: "Stop",
  back: "Back",
  backToSearch: "Back to the search",
  none: "No chat has all of these words in one message.",
  tools:
    "Results of tools aren't searched here. Open a chat and press Ctrl+F for those.",
  more: "More in this chat",
  you: "You: ",
  svapna: "svapna: ",
  noWords: "Type the words to look for.",
  tooMany: "Use at most 10 words.",
  tooLong: "Use at most 200 characters.",
  offline: "Not connected",
  row: (words: string) => `Search all chats for \u201c${words}\u201d`,
  unread: (n: number) =>
    n === 1
      ? "1 chat couldn't be read."
      : `${String(n)} chats couldn't be read.`,
};

// SE1, Q7: "12 chats", "More than 50 chats", "Stopped. 3 chats so far".
export function chatsCopy({ chats, cut, stopped }: ChatSearchResult): string {
  const n = chats.length;
  const count = n === 1 ? "1 chat" : `${String(n)} chats`;
  return stopped
    ? `Stopped. ${count} so far`
    : cut
      ? `More than ${count}`
      : count;
}

// SE4, Q8: why these words can't be searched for.
export function wrongWords(text: string): string | null {
  const words = text.trim().split(/\s+/);
  return words[0] === ""
    ? SEARCH_COPY.noWords
    : Array.from(text).length > MOST_QUERY
      ? SEARCH_COPY.tooLong
      : words.length > MOST_WORDS
        ? SEARCH_COPY.tooMany
        : null;
}

export function wordsAsked(text: string): string {
  return text.trim().replace(/\s+/g, " ");
}

// PA9: the words after a "/search" whose letters were typed; null when the message is no such command.
export function searchCommand(
  spans: readonly UserMessageSpan[],
  isFilled: boolean,
): string | null {
  const [first] = spans;
  const found = /^\/search(\s[\s\S]*)?$/.exec(
    spans.map((s) => s.text).join(""),
  );
  const lettersTyped =
    first?.origin === "typed" && first.text.startsWith("/search");
  return found === null || !(lettersTyped || isFilled)
    ? null
    : wordsAsked(found[1] ?? "");
}

// SE4: `ranges` count UTF-16 units, as a string's own places do.
export function lineParts({
  line,
  ranges,
}: FoundLine): { text: string; isFind: boolean }[] {
  const parts: { text: string; isFind: boolean }[] = [];
  let at = 0;
  for (const { start, end } of ranges) {
    parts.push({ text: line.slice(at, start), isFind: false });
    parts.push({ text: line.slice(start, end), isFind: true });
    at = end;
  }
  parts.push({ text: line.slice(at), isFind: false });
  return parts.filter((p) => p.text !== "");
}
