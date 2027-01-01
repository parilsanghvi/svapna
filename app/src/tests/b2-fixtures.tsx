// B2 fixtures: the palette, what the window sent, and one action done two ways (b2-finding-things-tests.md).
import { act, cleanup, fireEvent, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, vi } from "vitest";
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
      fr.on("chat.search", () => ({
        chats: [],
        cut: false,
        unread: 0,
        stopped: false,
      }));
      fr.on("toolServers.list", () => ({
        status: {
          state: "ok",
          hash: null,
          file: "C:\\h\\servers.toml",
          changes: null,
          canPutBack: false,
          keysLeft: 0,
        },
        servers: [],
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
const SEARCH_ROW = '[aria-label="Search all chats"] .palette-row';
export const searchRow = (): HTMLElement | null =>
  document.querySelector<HTMLElement>(`.palette ${SEARCH_ROW}`);
// The actions and chats, without the row that searches all chats.
export const names = (): string[] =>
  rows()
    .filter((r) => !r.matches(SEARCH_ROW))
    .map(nameOf);
export const marked = (): HTMLElement[] =>
  rows().filter((r) => r.getAttribute("aria-selected") === "true");
export const group = (title: "Chats" | "Actions"): string[] =>
  Array.from(
    document.querySelectorAll(
      `.palette [role="group"][aria-label="${title}"] .palette-row`,
    ),
  ).map(nameOf);
export const groups = (): (string | null)[] =>
  Array.from(document.querySelectorAll('.palette [role="group"]'))
    .map((g) => g.getAttribute("aria-label"))
    .filter((label) => label !== "Search all chats");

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

export const ROW = 40;
export const VIEW = 600;

export class Marks {
  priority = 0;
  readonly ranges: Range[];
  constructor(...ranges: Range[]) {
    this.ranges = ranges;
  }
}
const own = (name: string): PropertyDescriptor =>
  must(Object.getOwnPropertyDescriptor(Element.prototype, name));
const TOP = own("scrollTop");
const HEIGHT = own("scrollHeight");
const scrolls = new WeakMap<Element, number>();

// A list of 40 px rows in a view of 600 px, with every range in the middle of its row; the page's marks by name.
export function useLayout(): Map<string, Marks> {
  const marks = new Map<string, Marks>();
  beforeEach(() => {
    marks.clear();
    vi.stubGlobal("Highlight", Marks);
    vi.stubGlobal("CSS", {
      ...globalThis.CSS,
      escape: (s: string) => s,
      highlights: marks,
    });
    const topOf = (el: Element): number => {
      const slot = el.closest<HTMLElement>(".row-slot");
      const box = el.closest(".rows");
      return slot === null || box === null
        ? 0
        : Number(slot.dataset.index) * ROW - box.scrollTop;
    };
    const rect = (top: number, height: number): DOMRect =>
      ({
        top,
        bottom: top + height,
        left: 0,
        right: 100,
        width: 100,
        height,
        x: 0,
        y: top,
      }) as DOMRect;
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(
      function (this: Element) {
        return this.classList.contains("rows")
          ? rect(0, VIEW)
          : rect(topOf(this), ROW);
      },
    );
    Range.prototype.getClientRects = function (this: Range) {
      const el = this.startContainer.parentElement;
      return (el === null
        ? []
        : [rect(topOf(el) + 10, 20)]) as unknown as DOMRectList;
    };
    Object.defineProperty(Element.prototype, "scrollTop", {
      configurable: true,
      get(this: Element) {
        return scrolls.get(this) ?? 0;
      },
      set(this: Element, to: number) {
        const now = Math.max(0, to);
        if (now !== scrolls.get(this)) {
          scrolls.set(this, now);
          this.dispatchEvent(new Event("scroll"));
        }
      },
    });
    Object.defineProperty(Element.prototype, "scrollHeight", {
      configurable: true,
      get(this: Element) {
        const all = this.querySelector<HTMLElement>(
          ':scope > [style*="height"]',
        );
        return this.classList.contains("rows") && all !== null
          ? parseFloat(all.style.height)
          : 0;
      },
    });
    Element.prototype.scrollTo = function (this: Element, ...to: unknown[]) {
      const [first, second] = to;
      this.scrollTop =
        typeof first === "object"
          ? ((first as ScrollToOptions).top ?? 0)
          : Number(second);
    };
    Element.prototype.scrollIntoView = vi.fn();
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    Object.defineProperty(Element.prototype, "scrollTop", TOP);
    Object.defineProperty(Element.prototype, "scrollHeight", HEIGHT);
  });
  return marks;
}

export const findBar = (): HTMLElement | null =>
  document.querySelector<HTMLElement>(".find-bar");
export const findField = (): HTMLInputElement =>
  must(findBar()?.querySelector("input"));
export const findCount = (): string =>
  findBar()?.querySelector(".find-count")?.textContent ?? "";

// The current find: its words and the text of its row.
export function findNow(
  marks: Map<string, Marks>,
): { words: string; row: string } | null {
  const range = marks.get("find-now")?.ranges[0];
  const row = range?.startContainer.parentElement?.closest(".row-slot");
  return range === undefined || row == null
    ? null
    : { words: range.toString(), row: row.textContent };
}

export const ctrlF = (target?: Element): Promise<boolean> =>
  press("f", { ctrlKey: true }, target);

export async function writeFind(words: string): Promise<void> {
  act(() => {
    fireEvent.change(findField(), { target: { value: words } });
  });
  await settle();
}

export const showsFinds = (words: string): Promise<void> =>
  waitFor(
    () => {
      expect(findCount()).toBe(words);
    },
    { timeout: 4000 },
  );

export async function findWords(words: string, wanted: string): Promise<void> {
  if (findBar() === null) {
    await ctrlF();
  }
  await writeFind(words);
  await showsFinds(wanted);
}

export const pause = (ms: number): Promise<void> => {
  const end = performance.now() + ms;
  return waitFor(
    () => {
      expect(performance.now()).toBeGreaterThan(end);
    },
    { timeout: ms + 2000 },
  );
};

// A turn that calls tools, each with its result; without words of its own.
export function tools(
  id: string,
  ...calls: [callId: string, command: string][]
): ChatEvent[] {
  return [
    { type: "messageStarted", messageId: id, role: "model" },
    ...calls.map(([callId, command], i): ChatEvent => ({
      type: "toolCall",
      messageId: id,
      partIndex: i,
      callId,
      name: "run_shell",
      args: { command },
    })),
    { type: "messageEnded", messageId: id, finishReason: "STOP" },
    ...calls.map(([callId, command]): ChatEvent => ({
      type: "toolResult",
      callId,
      name: "run_shell",
      outcome: "ok",
      display: `Ran ${command}`,
    })),
  ];
}
