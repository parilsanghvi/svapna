// The chat, events and page readers of the catch-up tests (T-CU-59 to 65), written by the test agent from catch-up-tests.md.
import { act } from "@testing-library/react";
import type { BranchAt } from "../generated/BranchAt";
import type { BringBackHeldReason } from "../generated/BringBackHeldReason";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { LeftOut } from "../generated/LeftOut";
import type { BatchItem } from "../relay/types";
import {
  type FakeRelay,
  type Setup,
  chatInfo,
  ev,
  note,
  openChat,
  push,
  settle,
  setup,
} from "./harness";

export const FOLDER = "D:\\work\\proj";
export const MAIN: BranchAt = {
  branch: "main",
  headCommit: `aaaa111${"0".repeat(33)}`,
};
export const X: BranchAt = {
  branch: "feature-x",
  headCommit: `bbbb222${"0".repeat(33)}`,
};
export const Y: BranchAt = {
  branch: "feature-y",
  headCommit: `cccc333${"0".repeat(33)}`,
};
export const NO_BRANCH: BranchAt = {
  branch: null,
  headCommit: `1a2b3c4${"0".repeat(33)}`,
};
export const AT = "2026-12-25T11:15:00";

export const MOVE_X = "Move this chat to feature-x";
export const NOW = "Bring back now";

export function must<T>(v: T | null | undefined): T {
  if (v === null || v === undefined) {
    throw new Error("missing");
  }
  return v;
}

export function user(id: string, text = `ask ${id}`): ChatEvent {
  return {
    type: "userMessage",
    messageId: id,
    spans: [{ text, origin: "typed" }],
  };
}

export function runs(taskId: string): ChatEvent {
  return { type: "taskState", taskId, state: "running" };
}

export function finished(
  taskId: string,
  closedAs: "done" | "abandoned" = "done",
  filesChanged = 1,
): ChatEvent {
  return {
    type: "taskFinished",
    taskId,
    by: closedAs === "done" ? "agent" : "user",
    closedAs,
    ...(filesChanged > 0 && { commit: `9f8e7d6c${"0".repeat(32)}` }),
    filesChanged,
    checks: "noneRan",
    flags: [],
  };
}

export function brought(taskIds: string[], branch = "main"): ChatEvent {
  return { type: "taskBroughtBack", taskIds, paths: ["src/a.txt"], branch };
}

export function held(
  taskIds: string[],
  reason: BringBackHeldReason,
): ChatEvent {
  return { type: "taskBringBackHeld", taskIds, reason, paths: ["src/a.txt"] };
}

export function heldAway(
  taskIds: string[],
  folder: BranchAt = X,
  gone?: boolean,
): ChatEvent {
  return {
    type: "taskBringBackHeld",
    taskIds,
    reason: "otherBranch",
    paths: [],
    folderBranch: folder,
    chatBranch: MAIN,
    ...(gone !== undefined && { chatBranchGone: gone }),
  };
}

export function away(
  folder: BranchAt = X,
  chat: BranchAt = MAIN,
  gone = false,
): ChatEvent {
  return {
    type: "folderBranch",
    ...folder,
    at: AT,
    chatBranch: chat,
    chatBranchGone: gone,
  };
}

export function moved(to: BranchAt = X): ChatEvent {
  return { type: "chatMoved", ...to, at: AT };
}

type CaughtUp = Extract<ChatEvent, { type: "caughtUp" }>;

export function caughtUp(
  lists: Partial<Pick<CaughtUp, "added" | "changed" | "deleted">>,
  more: {
    totals?: Partial<CaughtUp["totals"]>;
    leftOut?: LeftOut[];
    movedTo?: BranchAt;
  } = {},
): ChatEvent {
  const { added = [], changed = [], deleted = [] } = lists;
  const leftOut = more.leftOut ?? [];
  return {
    type: "caughtUp",
    ...(more.movedTo ?? MAIN),
    at: AT,
    added,
    changed,
    deleted,
    totals: {
      added: added.length,
      changed: changed.length,
      deleted: deleted.length,
      leftOut: leftOut.length,
      ...more.totals,
    },
    leftOut,
    ...(more.movedTo !== undefined && {
      moved: { from: MAIN, to: more.movedTo },
    }),
  };
}

export const REVIEW: ChatEvent = {
  type: "reviewCard",
  cardId: "rv1",
  taskIds: ["t1"],
  headCommit: "c".repeat(40),
  mode: "ask",
  level: "approve",
  reasons: [],
  tasks: [{ taskId: "t1", level: "approve" }],
  sections: [],
};

export function workspace(patch: Record<string, unknown> = {}): BatchItem {
  return note("chat.workspace", {
    chatId: "c1",
    state: "ready",
    kind: "clone",
    path: "C:\\u\\svwt\\c1",
    branch: "svapna/c1ab",
    sourceBranch: "main",
    baseCommit: MAIN.headCommit,
    startFolder: "",
    report: { copied: 3, deleted: 0, bytes: 1200000, skipped: [] },
    ...patch,
  });
}

export const events = (list: ChatEvent[], from = 1): BatchItem[] =>
  list.map((e, i) => ev("c1", from + i, e));

// c1 with `stored` read from its history, before anything live; c2 is another chat.
export async function openStored(
  stored: ChatEvent[],
  info: Partial<ChatInfo> = {},
  configure?: (fr: FakeRelay) => void,
): Promise<Setup> {
  const s = await setup((fr) => {
    fr.chats = [
      {
        ...chatInfo("c1", "idle", stored.length),
        folder: FOLDER,
        ...info,
      },
      chatInfo("c2"),
    ];
    fr.on("chat.subscribe", (p) => ({
      lastSeq:
        p.chatId === "c1" ? Math.max(stored.length, Number(p.afterSeq)) : 0,
    }));
    configure?.(fr);
  });
  await openChat(s, "c1");
  await push(s, events(stored));
  return s;
}

export function words(el: Element | null | undefined): string {
  return (el?.textContent ?? "").replace(/\s+/g, " ").trim();
}

// The chat's rows without the lines for a screen reader.
export function page(): string {
  const copy = document.body.cloneNode(true) as HTMLElement;
  copy.querySelectorAll(".sr-only").forEach((e) => {
    e.remove();
  });
  return words(copy);
}

export function count(text: string): number {
  return page().split(text).length - 1;
}

export function slots(): HTMLElement[] {
  return Array.from(document.querySelectorAll<HTMLElement>(".row-slot"));
}

export function slotWith(text: string): HTMLElement {
  return must(slots().find((e) => words(e).includes(text)));
}

export function buttons(
  name: string,
  root: ParentNode = document,
): HTMLButtonElement[] {
  return Array.from(root.querySelectorAll<HTMLButtonElement>("button")).filter(
    (b) => words(b) === name,
  );
}

export function button(
  name: string,
  root: ParentNode = document,
): HTMLButtonElement {
  return must(buttons(name, root)[0]);
}

export async function press(b: HTMLElement): Promise<void> {
  act(() => {
    b.focus();
    b.click();
  });
  await settle();
}

// What each live region says from now on.
export function listen(): { polite: string[]; assertive: string[] } {
  const said = { polite: [] as string[], assertive: [] as string[] };
  for (const kind of ["polite", "assertive"] as const) {
    const region = must(
      document.querySelector(`.sr-only[aria-live="${kind}"]`),
    );
    new MutationObserver(() => {
      said[kind].push(words(region));
    }).observe(region, {
      childList: true,
      characterData: true,
      subtree: true,
    });
  }
  return said;
}

// Every reason and error of the wire that isn't also an English word.
const WIRE_WORDS =
  /checkoutNotReady|unsupportedChange|lineEndings|tooMuch|inTheWay|tooSlow|otherBranch|taskOpen|branchChanged|readOnly|chatBusy|catchUpFailed|hardLink|nestedRepo|onlineOnly|sizeCap|countCap|notIgnored|copyStopped|ioError|copiedItem|-326/;

export function noWireWords(): boolean {
  return !WIRE_WORDS.test(words(document.body));
}
