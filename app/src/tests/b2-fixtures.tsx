// B2 fixtures: the palette, what the window sent, and one action done two ways (b2-finding-things-tests.md).
import { act, cleanup, fireEvent } from "@testing-library/react";
import { beforeEach, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { BatchItem } from "../relay/types";
import { type WinOpts, a4Info, click, must, win as a4Win } from "./a4-fixtures";
import { type Call, type Setup, composer, note, settle } from "./harness";
import { answer, said } from "./ui2-fixtures";

// jsdom can't scroll.
export function useScrolls(): void {
  beforeEach(() => {
    Element.prototype.scrollIntoView = vi.fn();
  });
}

export const win = (o: WinOpts): Promise<Setup> =>
  a4Win({
    ...o,
    configure: (fr) => {
      fr.on("rules.list", () => ({
        state: "ok",
        hash: null,
        file: "C:\\h\\rules\\p.toml",
        rules: [],
      }));
    },
  });

const START = Date.UTC(2026, 11, 1, 10);
// The higher `n`, the later the chat was active.
export const at = (n: number): string =>
  new Date(START + n * 60_000).toISOString();

export function chatOf(
  chatId: string,
  active: number,
  patch: Partial<ChatInfo> = {},
): ChatInfo {
  return {
    ...a4Info(chatId),
    projectId: `p-${chatId}`,
    folder: `C:\\work\\${chatId}-folder`,
    title: `Title ${chatId}`,
    lastActivityAt: at(active),
    ...patch,
  };
}

export const active = (chatId: string, n: number): BatchItem =>
  note("chat.stateChanged", {
    chatId,
    state: "idle",
    lastSeq: 0,
    pendingAsk: false,
    lastActivityAt: at(n),
  });

// A chat whose task was worked on and waits for the user.
export const TASK: ChatEvent[] = [
  said("u1", "do it"),
  { type: "taskState", taskId: "t1", state: "running" },
  ...answer("m1", "Did it."),
  { type: "taskState", taskId: "t1", state: "waiting" },
];

export const withTask = (
  patch: Partial<ChatInfo> = {},
  others: ChatInfo[] = [],
): Promise<Setup> =>
  win({
    chats: [chatOf("c1", 9, { openTask: true, ...patch }), ...others],
    events: TASK,
  });

export const out = (s: Setup): Call[] =>
  s.fr.calls.filter((c) => c.cmd !== "ack_events");
export const sentSince = (s: Setup, from: number): (string | undefined)[] =>
  out(s)
    .slice(from)
    .map((c) => c.method ?? c.cmd);

// Presses a key where the focus is; true when the window left it to the browser.
export async function press(
  key: string,
  init: KeyboardEventInit = {},
  target: Element = document.activeElement ?? document.body,
): Promise<boolean> {
  let isLeft = true;
  act(() => {
    isLeft = fireEvent.keyDown(target, { key, ...init });
  });
  await settle();
  return isLeft;
}

export const palette = (): HTMLElement | null =>
  document.querySelector<HTMLElement>(".palette");
export const field = (): HTMLInputElement =>
  must(document.querySelector<HTMLInputElement>(".palette input"));
export const rows = (): HTMLElement[] =>
  Array.from(document.querySelectorAll<HTMLElement>(".palette-row"));
export const nameOf = (row: Element): string =>
  row.querySelector(".palette-name")?.textContent ?? "";
export const names = (): string[] => rows().map(nameOf);
export const marked = (): HTMLElement[] =>
  rows().filter((r) => r.getAttribute("aria-selected") === "true");
export const group = (title: "Chats" | "Actions"): string[] =>
  Array.from(
    document.querySelectorAll(
      `.palette [role="group"][aria-label="${title}"] .palette-row`,
    ),
  ).map(nameOf);
export const groups = (): (string | null)[] =>
  Array.from(document.querySelectorAll('.palette [role="group"]')).map((g) =>
    g.getAttribute("aria-label"),
  );

export async function openPalette(): Promise<void> {
  await press("k", { ctrlKey: true });
  must(palette());
}

export async function typeIn(text: string): Promise<void> {
  act(() => {
    fireEvent.change(field(), { target: { value: text } });
  });
  await settle();
}

// Opens the palette and chooses the row of that name with Enter.
export async function choose(name: string): Promise<void> {
  await openPalette();
  await typeIn(name);
  for (let i = 0; i < 20 && nameOf(must(marked()[0])) !== name; i += 1) {
    await press("ArrowDown");
  }
  if (nameOf(must(marked()[0])) !== name) {
    throw new Error(`no row ${name} among ${names().join(", ")}`);
  }
  await press("Enter");
}

export const button = (selector: string): HTMLButtonElement =>
  must(document.querySelector<HTMLButtonElement>(selector));
export function named(
  name: string,
  root: ParentNode = document,
): HTMLButtonElement {
  return must(
    Array.from(root.querySelectorAll("button")).find(
      (b) => b.textContent.replace(/\s+/g, " ").trim() === name,
    ),
  );
}

export async function pickMode(name: string): Promise<void> {
  await click(button("button.mode"));
  await click(
    must(
      Array.from(
        document.querySelectorAll('.composer [role="menuitemradio"]'),
      ).find((b) => b.textContent.startsWith(`${name}:`)),
    ),
  );
}

export function focusBox(): void {
  act(() => {
    composer().focus();
  });
}

export interface After {
  sent: Call[];
  page: string;
}

// What was sent and what the window shows after `go`, from a window of its own, less what is spoken and inline styles, which may depend on time.
export async function after(
  make: () => Promise<Setup>,
  go: (s: Setup) => Promise<void>,
): Promise<After> {
  const s = await make();
  focusBox();
  const from = out(s).length;
  await go(s);
  const page = document.body.cloneNode(true) as HTMLElement;
  page.querySelectorAll("[aria-live]").forEach((el) => {
    el.remove();
  });
  page.querySelectorAll("[style]").forEach((el) => {
    el.removeAttribute("style");
  });
  const done = {
    sent: out(s).slice(from),
    page: page.innerHTML.replace(/_r_[0-9a-z]+_/g, "id"),
  };
  cleanup();
  return done;
}
