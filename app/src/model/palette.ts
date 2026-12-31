// What the command palette offers, and which of it fits the words typed (B2 PA).
import type { ChatMode } from "../generated/ChatMode";

export type ActionId =
  | "newChat"
  | "newHere"
  | "waiting"
  | "markDone"
  | "close"
  | "discard"
  | "mode:ask"
  | "mode:acceptEdits"
  | "mode:auto"
  | "settings"
  | "memory"
  | "dreams"
  | "sidebar"
  | "log";

export const PALETTE_COPY = {
  title: "Actions and chats",
  search: "Search actions and chats",
  chats: "Chats",
  actions: "Actions",
  none: "Nothing matches",
  offline: "Not connected",
};

export const ACTION_LABEL: Record<ActionId, string> = {
  newChat: "New chat",
  newHere: "New chat in this folder",
  waiting: "Go to the chat that has waited longest for you",
  markDone: "Mark this task done",
  close: "Close this task",
  discard: "Discard this task",
  "mode:ask": "Mode: Ask",
  "mode:acceptEdits": "Mode: Accept edits",
  "mode:auto": "Mode: Auto",
  settings: "Settings of this project",
  memory: "Memory",
  dreams: "Dreams",
  sidebar: "Show or hide the sidebar",
  log: "Open the log",
};

export const ACTION_KEY: Partial<Record<ActionId, string>> = {
  newChat: "Ctrl+N",
  newHere: "Ctrl+Shift+N",
  waiting: "Ctrl+J",
  settings: "Ctrl+,",
  sidebar: "Ctrl+B",
};

const NEEDS_NO_DAEMON: ReadonlySet<ActionId> = new Set(["sidebar", "log"]);

export const needsDaemon = (id: ActionId): boolean => !NEEDS_NO_DAEMON.has(id);

export const modeOfAction = (id: ActionId): ChatMode | null =>
  id === "mode:ask"
    ? "ask"
    : id === "mode:acceptEdits"
      ? "acceptEdits"
      : id === "mode:auto"
        ? "auto"
        : null;

export interface PaletteChat {
  chatId: string;
  title: string;
  folder: string;
  at: string;
}

export const RECENT_CHATS = 5;
export const FOUND_CHATS = 8;

export interface PaletteRows {
  first: "chats" | "actions";
  chats: readonly PaletteChat[];
  actions: readonly ActionId[];
}

const NO_FIT = 0;
const FITS = 1;
const BEGINS = 2;

function fit(words: readonly string[], text: string, name: string): number {
  const [all, start] = [text.toLowerCase(), name.toLowerCase()];
  if (!words.every((word) => all.includes(word))) {
    return NO_FIT;
  }
  return start.startsWith(words.join(" ")) ? BEGINS : FITS;
}

function ranked<T>(
  items: readonly T[],
  fitOf: (item: T) => number,
): { items: T[]; best: number } {
  const fits = items
    .map((item) => ({ item, is: fitOf(item) }))
    .filter(({ is }) => is !== NO_FIT)
    .toSorted((a, b) => b.is - a.is);
  return { items: fits.map(({ item }) => item), best: fits[0]?.is ?? NO_FIT };
}

// PA2, PA4, PA6: `chats` come newest first and without the open one.
export function paletteRows(
  text: string,
  chats: readonly PaletteChat[],
  actions: readonly ActionId[],
): PaletteRows {
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) {
    return { first: "chats", chats: chats.slice(0, RECENT_CHATS), actions };
  }
  const found = ranked(chats, (c) =>
    fit(words, `${c.title}\n${c.folder}`, c.title),
  );
  const offered = ranked(actions, (id) =>
    fit(words, ACTION_LABEL[id], ACTION_LABEL[id]),
  );
  return {
    first: offered.best > found.best ? "actions" : "chats",
    chats: found.items.slice(0, FOUND_CHATS),
    actions: offered.items,
  };
}

export interface SlashCommand {
  name: string;
  line: string;
  action: ActionId;
}

// PA9: Discard isn't one of them, because it throws work away.
export const SLASH_COMMANDS: readonly SlashCommand[] = [
  { name: "/new", line: "Start a new chat", action: "newChat" },
  { name: "/done", line: "Mark this task done", action: "markDone" },
  { name: "/ask", line: "Switch to Ask", action: "mode:ask" },
  {
    name: "/accept-edits",
    line: "Switch to Accept edits",
    action: "mode:acceptEdits",
  },
  { name: "/auto", line: "Switch to Auto", action: "mode:auto" },
  { name: "/memory", line: "Open Memory", action: "memory" },
  {
    name: "/settings",
    line: "Open this project's settings",
    action: "settings",
  },
  { name: "/log", line: "Open the log", action: "log" },
];

export const slashCommandOf = (text: string): SlashCommand | null =>
  SLASH_COMMANDS.find(({ name }) => name === text.trimEnd()) ?? null;

// PA9: why a command that is right as typed can't be carried out now.
export function refusedCopy({ name, action }: SlashCommand): string {
  switch (action) {
    case "markDone":
      return `${name}: this chat has no task to mark done now.`;
    case "mode:auto":
      return `${name}: Auto isn't offered here.`;
    default:
      return `${name} can't be carried out now.`;
  }
}
