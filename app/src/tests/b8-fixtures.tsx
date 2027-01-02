// B8 fixtures (b8-pictures-tests.md): a daemon that holds pictures as the real one does, and what the box and the chat show of them.
import { act, cleanup, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect } from "vitest";
import type { ChatAddPictureResult } from "../generated/ChatAddPictureResult";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatPicture } from "../generated/ChatPicture";
import type { QueuedMessage } from "../generated/QueuedMessage";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import type { BatchItem } from "../relay/types";
import { CONNECTED, must } from "./a4-fixtures";
import {
  type FakeRelay,
  type Setup,
  chatInfo,
  composer,
  conn,
  disconnected,
  ev,
  openChat,
  push,
  queueChanged,
  rpcError,
  settle,
  setup,
  useComponentEnv,
} from "./harness";

export const WARNING =
  "svapna can't check a picture for passwords or keys before it is sent.";
export const NEEDS_WORDS = "Add a few words about the picture.";
export const FULL_TASK =
  "This task holds as many pictures as it can. Finish it, or start a new chat.";
export const CANT_READ =
  "Gemini Helium can't read pictures. Switch the model or take the picture out.";
export const HELIUM = "gemini-helium";
export const SONNET = "claude-sonnet-5-6";

// The addresses that weren't given back (WI5).
export const addresses = new Map<string, Blob>();

export function useB8Env(): void {
  useComponentEnv();
  beforeEach(() => {
    let made = 0;
    addresses.clear();
    URL.createObjectURL = (of) => {
      made += 1;
      const address = `blob:b8/${String(made)}`;
      addresses.set(address, of as Blob);
      return address;
    };
    URL.revokeObjectURL = (address) => {
      addresses.delete(address);
    };
  });
  afterEach(() => {
    cleanup();
    expect([...addresses.keys()]).toEqual([]);
  });
}

interface Stored {
  picture: ChatPicture;
  data: string;
}

interface World {
  lastNumber: number;
  files: Map<string, Stored>;
  drafts: Set<string>;
  sent: Set<string>;
  events: ChatEvent[];
  pending: QueuedMessage[];
  returned: QueuedMessage[];
}

// Like a SHA-256 in its looks: 64 hex digits that the bytes decide.
const shaOf = (data: string): string =>
  Array.from({ length: 8 }, (_, seed) => {
    let sum = (0x811c9dc5 ^ (seed * 0x9e3779b1)) >>> 0;
    for (let at = 0; at < data.length; at += 1) {
      sum = Math.imul(sum ^ data.charCodeAt(at), 0x01000193) >>> 0;
    }
    return sum.toString(16).padStart(8, "0");
  }).join("");

const refusal = (reason: string) => rpcError(-32602, reason);

// What the real daemon does with pictures, as its own tests have it: what it cleaned itself stays the same, and so does every PNG; any other JPEG changes.
export class PictureDaemon {
  isUp = true;
  // Whether a subscribe's answer is taken in before the queue and the events that follow it.
  isAnswerFirst = false;
  // Pictures that can't be read just now, by their number.
  readonly unreadable = new Set<number>();
  // Files that another program holds.
  readonly heldFiles = new Set<string>();
  // Runs before each answer.
  before: (method: string) => void = () => undefined;
  private readonly cleaned = new Set<string>();
  private readonly worlds = new Map<string, World>();
  private made = 0;
  private relay: FakeRelay | null = null;

  world(chatId: string): World {
    const known = this.worlds.get(chatId);
    if (known !== undefined) {
      return known;
    }
    const made: World = {
      lastNumber: 0,
      files: new Map(),
      drafts: new Set(),
      sent: new Set(),
      events: [],
      pending: [],
      returned: [],
    };
    this.worlds.set(chatId, made);
    return made;
  }

  attach(fr: FakeRelay): void {
    this.relay = fr;
    const on = (
      method: Parameters<FakeRelay["on"]>[0],
      answer: (w: World, p: Record<string, unknown>) => unknown,
    ) => {
      fr.on(method, (p) => {
        this.before(method);
        if (!this.isUp) {
          throw disconnected();
        }
        return answer(this.world(p.chatId as string), p);
      });
    };
    on("chat.addPicture", (w, p) => this.add(w, p.data as string));
    on("chat.dropPicture", (w, p) => {
      const id = p.pictureId as string;
      if (!w.drafts.delete(id)) {
        throw refusal("unknownPicture");
      }
      w.files.delete(id);
      return {};
    });
    on("chat.picture", (w, p) => {
      const known = w.files.get(p.pictureId as string);
      if (known === undefined) {
        throw refusal("unknownPicture");
      }
      if (this.unreadable.has(known.picture.number)) {
        throw refusal("pictureUnreadable");
      }
      return { type: known.picture.type, data: known.data };
    });
    on("chat.deletePicture", (w, p) => {
      const id = p.pictureId as string;
      const known = w.files.get(id);
      if (known === undefined || !w.sent.has(id)) {
        throw refusal("unknownPicture");
      }
      w.files.delete(id);
      const { number } = known.picture;
      this.tell(p.chatId as string, { type: "pictureDeleted", id, number });
      if (!this.heldFiles.has(id)) {
        this.fileGone(p.chatId as string, id);
      }
      return {};
    });
    on("chat.send", (w, p) => {
      const pictures = this.claim(w, p.pictures as string[] | undefined);
      this.say(p.chatId as string, p.message as UserMessageSpan[], pictures);
      return { seq: w.events.length, taskId: "t1" };
    });
    on("chat.queue", (w, p) => {
      const pictures = this.claim(w, p.pictures as string[] | undefined);
      this.made += 1;
      const queueId = `q${String(this.made)}`;
      w.pending.push({
        queueId,
        spans: p.spans as UserMessageSpan[],
        ...(pictures.length > 0 ? { pictures } : {}),
      });
      this.tellQueue(p.chatId as string);
      return { queueId, delivered: false };
    });
    on("chat.unqueue", (w, p) => {
      for (const list of [w.pending, w.returned]) {
        const at = list.findIndex((entry) => entry.queueId === p.queueId);
        const entry = list[at];
        if (entry !== undefined) {
          list.splice(at, 1);
          for (const { id } of entry.pictures ?? []) {
            w.drafts.add(id);
          }
          this.tellQueue(p.chatId as string);
          return { spans: entry.spans, pictures: entry.pictures ?? [] };
        }
      }
      throw refusal("unknownQueueEntry");
    });
    on("chat.subscribe", (w, p) => {
      const chatId = p.chatId as string;
      const after = p.afterSeq as number;
      const missed = w.events
        .map((event, i) => ev(chatId, i + 1, event))
        .slice(after);
      // The daemon writes its answer first; the two ways into the window can still pass each other.
      const send = (items: BatchItem[]) => {
        if (this.isAnswerFirst) {
          setTimeout(() => {
            this.later(items);
          }, 2);
        } else {
          this.later(items);
        }
      };
      send([queueChanged(chatId, [...w.pending], [...w.returned]), ...missed]);
      return {
        lastSeq: w.events.length,
        picturesHeld: [...this.heldFiles],
      };
    });
  }

  private later(items: BatchItem[]): void {
    if (items.length > 0) {
      queueMicrotask(() => {
        if (this.isUp) {
          this.relay?.push(items);
        }
      });
    }
  }

  tell(chatId: string, event: ChatEvent): void {
    const w = this.world(chatId);
    w.events.push(event);
    this.later([ev(chatId, w.events.length, event)]);
  }

  // Told to windows, and in no record.
  fileGone(chatId: string, id: string): void {
    this.heldFiles.delete(id);
    this.later([ev(chatId, 0, { type: "pictureFileGone", id })]);
  }

  tellQueue(chatId: string): void {
    const { pending, returned } = this.world(chatId);
    this.later([queueChanged(chatId, [...pending], [...returned])]);
  }

  say(chatId: string, spans: UserMessageSpan[], pictures: ChatPicture[]): void {
    this.made += 1;
    for (const { id } of pictures) {
      this.world(chatId).sent.add(id);
    }
    this.tell(chatId, {
      type: "userMessage",
      messageId: `u${String(this.made)}`,
      spans,
      ...(pictures.length > 0 ? { pictures } : {}),
    });
  }

  private claim(w: World, ids: readonly string[] = []): ChatPicture[] {
    const all = ids.every((id) => w.drafts.has(id));
    if (!all || new Set(ids).size !== ids.length) {
      throw refusal("unknownPicture");
    }
    if (ids.length > 5) {
      throw refusal("tooManyPictures");
    }
    return ids.map((id) => {
      w.drafts.delete(id);
      return must(w.files.get(id)).picture;
    });
  }

  add(w: World, data: string): ChatAddPictureResult {
    const text = atob(data);
    const kind = text.slice(0, 4);
    if (kind !== "png:" && kind !== "jpg:") {
      throw refusal("notAPicture");
    }
    const isKnown = this.cleaned.has(shaOf(data));
    const own = isKnown || kind === "png:" ? data : btoa(`${text}~`);
    this.cleaned.add(shaOf(own));
    w.lastNumber += 1;
    this.made += 1;
    const picture: ChatPicture = {
      id: `pic${String(this.made)}`,
      number: w.lastNumber,
      type: kind === "png:" ? "image/png" : "image/jpeg",
      width: 1920,
      height: 1080,
      bytes: atob(own).length,
      sha256: shaOf(own),
    };
    w.files.set(picture.id, { picture, data: own });
    w.drafts.add(picture.id);
    return { picture };
  }

  // The window's connection ends: what it held and never sent is deleted.
  drop(): void {
    this.isUp = false;
    for (const w of this.worlds.values()) {
      for (const id of w.drafts) {
        w.files.delete(id);
      }
      w.drafts.clear();
    }
  }

  // Another daemon, which remembers no picture it cleaned.
  startsAnew(): void {
    this.cleaned.clear();
  }

  // A message that was sent before the window opened.
  has(chatId: string, count: number, text = "look"): ChatPicture[] {
    const w = this.world(chatId);
    const pictures = Array.from({ length: count }, () => {
      const name = `png:old${String(this.made)}`;
      const { picture } = this.add(w, btoa(name));
      w.drafts.delete(picture.id);
      return picture;
    });
    this.say(chatId, [{ text, origin: "typed" }], pictures);
    return pictures;
  }
}

export interface B8 {
  s: Setup;
  d: PictureDaemon;
}

const READERS = [HELIUM, SONNET];

export async function open8(
  o: {
    chats?: ChatInfo[];
    readers?: string[];
    before?: (d: PictureDaemon) => void;
    configure?: (fr: FakeRelay) => void;
  } = {},
): Promise<B8> {
  const d = new PictureDaemon();
  o.before?.(d);
  const chats = o.chats ?? [chatInfo("c1"), chatInfo("c2")];
  const s = await setup((fr) => {
    fr.chats = chats.map((c) => ({
      ...c,
      lastSeq: d.world(c.chatId).events.length,
    }));
    fr.pictureModels = o.readers ?? READERS;
    fr.addsDropped = (_, index, chatId) =>
      Promise.resolve().then(() =>
        d.add(d.world(chatId), btoa(`png:dropped${String(index)}`)),
      );
    d.attach(fr);
    o.configure?.(fr);
  });
  await openChat(s, must(chats[0]).chatId);
  return { s, d };
}

// Lets file readers run, whose answers come by a timer.
export async function calm(): Promise<void> {
  await act(async () => {
    for (let i = 0; i < 12; i += 1) {
      await new Promise((done) => {
        setTimeout(done, 1);
      });
    }
  });
  await settle();
}

export async function cutOff({ s, d }: B8): Promise<void> {
  d.drop();
  await push(s, [conn("reconnecting")]);
}

export async function comeBack({ s, d }: B8): Promise<void> {
  d.isUp = true;
  await push(s, [CONNECTED]);
  await calm();
}

export const pngFile = (name = "red"): File =>
  new File([`png:${name}`], `${name}.png`, { type: "image/png" });
export const jpgFile = (name = "photo"): File =>
  new File([`jpg:${name}`], `${name}.jpg`, { type: "image/jpeg" });

interface Clip {
  text?: string;
  html?: string;
  files?: File[];
}

// Gives whether the browser's own paste was left to happen.
export function pasteClip({ text = "", html = "", files = [] }: Clip): boolean {
  const data: Record<string, string> = {
    "text/plain": text,
    "text/html": html,
  };
  const event = new Event("paste", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clipboardData", {
    value: { files, getData: (kind: string) => data[kind] ?? "" },
  });
  act(() => {
    composer().dispatchEvent(event);
  });
  return !event.defaultPrevented;
}

export async function pasteFiles(...files: File[]): Promise<void> {
  pasteClip({ files });
  await calm();
}

export const boxed = (): HTMLElement[] =>
  Array.from(document.querySelectorAll<HTMLElement>(".box-picture"));
export const boxNames = (): (string | null)[] =>
  boxed().map((li) => li.getAttribute("aria-label"));
export const boxNumbers = (): (string | undefined)[] =>
  boxed().map((li) => li.querySelector(".picture-number")?.textContent);
export const outOf = (li: Element | undefined): HTMLButtonElement =>
  must(must(li).querySelector<HTMLButtonElement>(".picture-out"));
export const sendButton = (): HTMLButtonElement =>
  must(document.querySelector<HTMLButtonElement>("button.send"));
const lineOf = (name: string): string | undefined =>
  document.querySelector(`.picture-note > .${name}`)?.textContent.trim();
export const noteText = (): string | undefined => lineOf("picture-warning");
export const readingText = (): string | undefined => lineOf("picture-reading");
export const stopText = (): string | undefined =>
  document.querySelector(".picture-stop")?.textContent;
export const errorText = (): string | undefined =>
  document.querySelector(".composer > .composer-error")?.textContent;
export const inChat = (): HTMLButtonElement[] =>
  Array.from(document.querySelectorAll<HTMLButtonElement>(".sent-picture"));
export const dialog = (): HTMLElement | null =>
  document.querySelector<HTMLElement>("dialog[open]");

export async function enter(): Promise<void> {
  act(() => {
    fireEvent.keyDown(composer(), { key: "Enter" });
  });
  await calm();
}

export async function pressed(el: Element, key: string): Promise<void> {
  act(() => {
    fireEvent.keyDown(el, { key });
  });
  await calm();
}

export async function clicked(el: Element | undefined): Promise<void> {
  act(() => {
    fireEvent.click(must(el));
  });
  await calm();
}

export const buttonOf = (
  from: Element | null,
  name: string,
): HTMLButtonElement =>
  must(
    Array.from(must(from).querySelectorAll("button")).find(
      (b) => b.textContent.trim() === name,
    ),
  );

// The messages with text that left this window for this chat, sent or queued.
export const went = (fr: FakeRelay): Record<string, unknown>[] => [
  ...fr.requests("chat.send"),
  ...fr.requests("chat.queue"),
];
