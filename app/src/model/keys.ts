// The app's keys: what each press means and the list a user reads (pol5 KY).
export type AppKey =
  | "next"
  | "previous"
  | "message"
  | "settings"
  | "tools"
  | "list"
  | "palette"
  | "find"
  | "findNext"
  | "findPrevious";

type Press = Pick<
  KeyboardEvent,
  "key" | "ctrlKey" | "shiftKey" | "altKey" | "metaKey" | "isComposing"
>;

const WITH_CTRL: Partial<Record<string, AppKey>> = {
  l: "message",
  ",": "settings",
  o: "tools",
  k: "palette",
  f: "find",
};

// KY6: "/" needs Shift on some keyboards, so it counts with and without.
export function appKeyOf(e: Press): AppKey | null {
  if (e.altKey || e.metaKey || e.isComposing) {
    return null;
  }
  if (!e.ctrlKey) {
    return e.key === "F3"
      ? e.shiftKey
        ? "findPrevious"
        : "findNext"
      : e.key === "F1" && !e.shiftKey
        ? "list"
        : null;
  }
  if (e.key === "Tab") {
    return e.shiftKey ? "previous" : "next";
  }
  if (e.key === "/") {
    return "list";
  }
  return e.shiftKey ? null : (WITH_CTRL[e.key.toLowerCase()] ?? null);
}

export interface KeyGroup {
  title: string;
  keys: readonly (readonly [string, string])[];
}

export const KEYS_COPY = {
  title: "Keys",
  close: "Close",
  key: "Key",
  does: "What it does",
};

export const KEY_LIST: readonly KeyGroup[] = [
  {
    title: "Chats",
    keys: [
      ["Ctrl+N", "New chat"],
      ["Ctrl+Shift+N", "New chat in this folder"],
      ["Ctrl+Tab", "Next chat"],
      ["Ctrl+Shift+Tab", "Previous chat"],
      ["Ctrl+J", "Go to the chat that has waited longest for you"],
      ["Up, Down, Home, End", "Move between the chats in the sidebar"],
      ["F2", "Rename the chat you are on in the sidebar"],
    ],
  },
  {
    title: "Message box",
    keys: [
      ["Ctrl+L", "Go to the message box"],
      ["Enter", "Send, or queue the message while svapna works"],
      ["Shift+Enter", "New line"],
      ["Shift+Tab", "Change the mode"],
      ["Tab", "Go to a waiting question, Try again or Resume"],
    ],
  },
  {
    title: "In a chat",
    keys: [
      ["Esc", "Stop svapna"],
      ["Ctrl+O", "Open or close the groups of tool calls"],
      ["Ctrl+F", "Find in this chat"],
      ["F3, Shift+F3", "Go to the next or the last find"],
      ["Y", "Allow once"],
      ["T", "Allow for this task"],
      ["A", "Allow and remember"],
      ["N", "Deny"],
    ],
  },
  {
    title: "Window",
    keys: [
      ["Ctrl+B", "Show or hide the sidebar"],
      ["Ctrl+,", "Settings of this chat's project"],
      ["Ctrl+S", "Save the settings"],
      ["Esc", "Go back from a page, or close a dialog"],
      ["Ctrl+K", "Actions and chats"],
      ["Ctrl+/ or F1", "This list"],
    ],
  },
];

export const keysFor = (does: string): string | undefined =>
  KEY_LIST.flatMap(({ keys }) => keys).find(([, line]) => line === does)?.[0];
