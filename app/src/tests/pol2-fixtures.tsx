// Polish package 2 fixtures (pol2-window-errors-tests.md): four chats, their failures, the two regions and what they said.
import { act, fireEvent, within } from "@testing-library/react";
import { afterEach, expect } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import type { AllowedMethod } from "../relay/types";
import { must } from "./a4-fixtures";
import {
  type Setup,
  RelayFailure,
  composer,
  conn,
  edit,
  openChat,
  push,
  settle,
  type,
} from "./harness";
import {
  type Opts,
  type Setup9,
  UP,
  button,
  byUser,
  chatRow,
  click,
  o9Info,
  open9,
  sent,
  text,
} from "./o9-fixtures";

export const TITLES = {
  A: "Fix login",
  B: "Add search",
  C: "Write docs",
  D: "Ship it",
} as const;
export type Id = keyof typeof TITLES;

export const infoOf = (id: Id, patch: Partial<ChatInfo> = {}): ChatInfo => ({
  ...o9Info(id === "D" ? "c3" : "c2", { title: TITLES[id], ...patch }),
  chatId: id,
});

export const fourChats = (
  patch: Partial<Record<Id, Partial<ChatInfo>>> = {},
): ChatInfo[] =>
  (["A", "B", "C", "D"] as const).map((id) => infoOf(id, patch[id]));

export const openFour = (
  patch: Partial<Record<Id, Partial<ChatInfo>>> = {},
  o: Opts = {},
): Promise<Setup9> => open9({ chats: fourChats(patch), open: "A", ...o });

// An error whose words are only this case's.
export const failure = (words: string): RelayFailure =>
  new RelayFailure(-32000, words, { reason: "someReason" });

export const DROPPED =
  "svapna's daemon isn't connected. Try again once it reconnects.";

const region = (name: "polite" | "assertive"): Element => {
  const all = document.querySelectorAll(
    name === "polite"
      ? '[aria-live="polite"]'
      : '[aria-live="assertive"], [role="alert"]',
  );
  expect(all).toHaveLength(1);
  return must(all[0]);
};
const plain = (words: string): string => words.replace(/\u00a0$/, "");

export const ASSERT = (): string => plain(region("assertive").textContent);
export const POLITE = (): string => plain(region("polite").textContent);

const watches: MutationObserver[] = [];

export interface Heard {
  assertive: () => string[];
  polite: () => string[];
  forget: () => void;
}

// Every text put into the two regions from now on, also one that the next replaced at once.
export function hear(): Heard {
  const said = { polite: [] as string[], assertive: [] as string[] };
  const takes = (["polite", "assertive"] as const).map((name) => {
    const add = (records: MutationRecord[]) => {
      for (const r of records) {
        for (const n of Array.from(r.addedNodes)) {
          if (n.textContent !== null && n.textContent !== "") {
            said[name].push(plain(n.textContent));
          }
        }
      }
    };
    const watch = new MutationObserver(add);
    watch.observe(region(name), { childList: true });
    watches.push(watch);
    return () => {
      add(watch.takeRecords());
    };
  });
  const take = () => {
    takes.forEach((t) => {
      t();
    });
  };
  return {
    assertive: () => {
      take();
      return [...said.assertive];
    },
    polite: () => {
      take();
      return [...said.polite];
    },
    forget: () => {
      take();
      said.assertive.length = 0;
      said.polite.length = 0;
    },
  };
}

// The line above the message box, or null.
export function LINE(): string | null {
  const all = document.querySelectorAll(".composer-error");
  expect(all.length).toBeLessThan(2);
  return all[0] === undefined ? null : text(all[0]);
}

// The words where a row's state stands; the same words are in the row's name.
export function MARK(id: string): string | null {
  const all = chatRow(id).querySelectorAll(".state");
  expect(all.length).toBeLessThan(2);
  if (all[0] === undefined) {
    return null;
  }
  const words = text(all[0]);
  expect(
    within(must(document.querySelector("nav.sidebar"))).getAllByRole("button", {
      name: new RegExp(words),
    }),
  ).toContain(chatRow(id));
  return words;
}

export const marks = (): Record<string, string | null> =>
  Object.fromEntries(
    Array.from(document.querySelectorAll("nav.sidebar [data-chat]")).map(
      (el) => {
        const id = el.getAttribute("data-chat") ?? "";
        return [id, MARK(id)];
      },
    ),
  );

// The button in the status line that counts chats, or null.
export function BTN(): HTMLButtonElement | null {
  const all = Array.from(
    document.querySelectorAll<HTMLButtonElement>(".statusbar button"),
  ).filter((b) => /^\d+ chats? (waiting on|needs?) you$/.test(text(b)));
  expect(all.length).toBeLessThan(2);
  return all[0] ?? null;
}
export const BTNtext = (): string | null => {
  const b = BTN();
  return b === null ? null : text(b);
};

export async function hideSidebar(): Promise<void> {
  if (document.querySelector("nav.sidebar") !== null) {
    fireEvent.keyDown(document.body, { key: "b", ctrlKey: true });
    await settle();
  }
  expect(document.querySelector("nav.sidebar")).toBeNull();
}
export async function showSidebar(): Promise<void> {
  if (document.querySelector("nav.sidebar") === null) {
    fireEvent.keyDown(document.body, { key: "b", ctrlKey: true });
    await settle();
  }
}

export const openId = (s: Setup): string | null =>
  s.store.getSnapshot().openChatId;

export async function enter(): Promise<void> {
  await byUser(() => {
    fireEvent.keyDown(composer(), { key: "Enter" });
  });
}

export async function emptyBox(): Promise<void> {
  edit(composer(), "", "deleteContentBackward", [0, composer().value.length]);
  await settle();
}

type Kind = "send" | "queue" | "resume" | "mode";
export const METHOD: Record<Kind, AllowedMethod> = {
  send: "chat.send",
  queue: "chat.queue",
  resume: "chat.resume",
  mode: "chat.setMode",
};

export interface Held {
  fail: (error?: RelayFailure) => Promise<void>;
  works: () => Promise<void>;
  reject: (error: RelayFailure) => void;
}

function held(s: Setup, kind: Kind, words: string): Held {
  const d = s.fr.hold(METHOD[kind]);
  return {
    reject: (error) => {
      d.reject(error);
    },
    fail: async (error = failure(words)) => {
      act(() => {
        d.reject(error);
      });
      await settle();
    },
    works: async () => {
      act(() => {
        d.resolve(kind === "queue" ? { queueId: "q1", delivered: false } : {});
      });
      await settle();
    },
  };
}

// Opens the chat, types and presses Enter; the answer waits. `typed` null presses Enter on what is there.
export async function sending(
  s: Setup,
  id: Id,
  typed: string | null,
  kind: "send" | "queue" = "send",
  words = `${id} broke`,
): Promise<Held> {
  await openChat(s, id);
  if (typed !== null) {
    type(composer(), typed);
  }
  const h = held(s, kind, words);
  await enter();
  return h;
}

// A request of any kind in the open chat, begun by the user and not yet answered.
export async function begun(
  s: Setup,
  id: Id,
  kind: Kind,
  words = `${id} broke`,
): Promise<Held> {
  if (kind === "send" || kind === "queue") {
    return sending(s, id, "zz", kind, words);
  }
  await openChat(s, id);
  const h = held(s, kind, words);
  if (kind === "resume") {
    await enter();
  } else {
    await byUser(() => {
      fireEvent.keyDown(composer(), { key: "Tab", shiftKey: true });
    });
  }
  return h;
}

// X's message fails while another chat is on screen, which stays open.
export async function unsentIn(
  s: Setup,
  id: Id,
  back: Id = "A",
  kind: "send" | "queue" = "send",
  words = `${id} broke`,
): Promise<void> {
  const h = await sending(s, id, `${id} text`, kind, words);
  await openChat(s, back);
  await h.fail();
}

export const drop = async (s: Setup): Promise<void> => {
  await push(s, [conn("reconnecting")]);
};
export const reconnect = async (s: Setup): Promise<void> => {
  await push(s, [UP]);
};

export async function deleteFromRow(id: string): Promise<void> {
  fireEvent.contextMenu(chatRow(id));
  await settle();
  await click(
    must(
      Array.from(document.querySelectorAll('[role="menuitem"]')).find(
        (b) => text(b) === "Delete chat",
      ),
    ),
  );
  await click(button(must(document.querySelector("dialog[open]")), "Delete"));
}

const CHANGES: readonly AllowedMethod[] = [
  "chat.send",
  "chat.queue",
  "chat.unqueue",
  "chat.resume",
  "chat.setMode",
  "chat.cancel",
  "chat.delete",
  "chat.create",
  "autoNotice.acknowledge",
  "permission.answer",
  "gate.answer",
  "review.answer",
  "task.markDone",
  "task.close",
  "task.discard",
  "task.bringBack",
  "projectConfig.set",
  "pending.add",
  "dream.now",
];

// What the window asked the daemon to do, by method, and nothing else.
export function asked(
  s: Setup,
  want: Partial<Record<AllowedMethod, number>>,
): void {
  const did = Object.fromEntries(
    CHANGES.map((m) => [m, sent(s, m).length] as const).filter(
      ([, n]) => n > 0,
    ),
  );
  expect(did).toEqual(want);
}

export function usePol2Env(): void {
  afterEach(() => {
    watches.splice(0).forEach((w) => {
      w.disconnect();
    });
    if (document.querySelector("[aria-live]") !== null) {
      region("polite");
      region("assertive");
    }
    expect(window.localStorage).toHaveLength(0);
    expect(window.sessionStorage).toHaveLength(0);
  });
}
