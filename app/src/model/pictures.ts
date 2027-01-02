// The pictures of each chat's message box, and the bytes of those in the chat (b8 IN1, IN2, ST5, ST6, WI).
import type { ChatAddPictureResult } from "../generated/ChatAddPictureResult";
import type { ChatPicture } from "../generated/ChatPicture";
import type { ChatPictureResult } from "../generated/ChatPictureResult";
import type { ChatUnqueueResult } from "../generated/ChatUnqueueResult";
import type { QueuedMessage } from "../generated/QueuedMessage";
import type { AllowedMethod, PictureSet, Relay } from "../relay/types";
import { reasonOf } from "../relay/types";
import { PICTURE_COPY, relayTag, requestErrorCopy } from "./copy";
import type { Draft, DraftPicture } from "./draft";

export const MAX_PICTURES = 5;
const MAX_FILE_BYTES = 10 * 1024 * 1024;

// Gives one picture to the daemon.
type Source = (chatId: string) => Promise<ChatPicture>;

// A message the user pulled out of the queue while the connection dropped, kept until the queue shows whether it left.
interface Lost {
  entry: QueuedMessage;
  bytes: ReadonlyMap<string, ChatPictureResult>;
}

// A message whose answer went down with the connection; the daemon may have it or not.
interface Unanswered {
  text: string;
  sent: readonly DraftPicture[];
}

export interface PicturesHost {
  req: <T>(method: AllowedMethod, params: object) => Promise<T>;
  addDropped: Relay["addDroppedPicture"];
  draft: (chatId: string) => Draft;
  drafts: () => Iterable<[string, Draft]>;
  // One line over the message box, or none.
  tell: (chatId: string, text: string | null) => void;
  // A message with this text got through after all.
  arrived: (chatId: string, text: string) => void;
}

const refused = (reason: string): Error =>
  Object.assign(new Error(reason), { code: -32602, data: { reason } });

const isDropped = (e: unknown): boolean => relayTag(e) === "disconnected";

function base64Of(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => {
      reject(refused("pictureUnreadable"));
    };
    reader.onload = () => {
      const url = typeof reader.result === "string" ? reader.result : "";
      resolve(url.slice(url.indexOf(",") + 1));
    };
    reader.readAsDataURL(file);
  });
}

export function addressOf({ type, data }: ChatPictureResult): string {
  const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
  return URL.createObjectURL(new Blob([bytes], { type }));
}

export class Pictures {
  // One picture at a time, whichever chat it is for.
  private turn: Promise<void> = Promise.resolve();
  private reads: Promise<void> = Promise.resolve();
  private keys = 0;
  private readonly lost = new Map<string, Lost[]>();
  private readonly unanswered = new Map<string, Unanswered>();

  constructor(private readonly host: PicturesHost) {}

  private next(work: () => Promise<void>): Promise<void> {
    this.turn = this.turn.then(work).catch(() => undefined);
    return this.turn;
  }

  private async bytesOf(
    chatId: string,
    pictureId: string,
  ): Promise<ChatPictureResult> {
    return this.host.req<ChatPictureResult>("chat.picture", {
      chatId,
      pictureId,
    });
  }

  private async hand(
    chatId: string,
    data: string,
    again: boolean,
  ): Promise<ChatPicture> {
    const r = await this.host.req<ChatAddPictureResult>("chat.addPicture", {
      chatId,
      data,
      ...(again ? { again } : {}),
    });
    return r.picture;
  }

  addFiles(chatId: string, files: readonly File[]): void {
    this.add(
      chatId,
      files.map((file) => async (chat: string) => {
        if (file.size > MAX_FILE_BYTES) {
          throw refused("pictureTooManyBytes");
        }
        return this.hand(chat, await base64Of(file), false);
      }),
    );
  }

  // IN3: the files of a drop or of the dialog, which only the app's other side knows.
  addSet(chatId: string, { token, count }: PictureSet): void {
    this.add(
      chatId,
      Array.from({ length: count }, (_, index) => async (chat: string) => {
        const r = await this.host.addDropped(token, index, chat);
        return r.picture;
      }),
    );
  }

  // MG5: a copy of a picture in the chat.
  useAgain(chatId: string, pictureId: string): void {
    this.add(chatId, [
      async (chat) => {
        const { data } = await this.bytesOf(chat, pictureId);
        return this.hand(chat, data, false);
      },
    ]);
  }

  private reading(): DraftPicture {
    this.keys += 1;
    return { key: this.keys, isReady: false, picture: null, bytes: null };
  }

  private add(chatId: string, sources: readonly Source[]): void {
    const draft = this.host.draft(chatId);
    this.host.tell(chatId, null);
    const room = Math.max(0, MAX_PICTURES - draft.getPictures().length);
    const waiting = sources.slice(room);
    const taken = sources
      .slice(0, room)
      .map((source) => ({ source, slot: this.reading() }));
    draft.setPictures([
      ...draft.getPictures(),
      ...taken.map(({ slot }) => slot),
    ]);
    const lines: string[] = [];
    const take = async (source: Source, slot: DraftPicture): Promise<void> => {
      try {
        if (draft.holds(slot.key)) {
          await this.finish(chatId, draft, slot.key, await source(chatId));
        }
      } catch (e) {
        draft.dropPicture(slot.key);
        lines.push(requestErrorCopy(e));
        const spare = waiting.shift();
        if (spare !== undefined) {
          const another = this.reading();
          draft.setPictures([...draft.getPictures(), another]);
          await take(spare, another);
        }
      }
    };
    void this.next(async () => {
      for (const { source, slot } of taken) {
        await take(source, slot);
      }
      if (waiting.length > 0) {
        lines.push(PICTURE_COPY.tooMany(waiting.length));
      }
      if (lines.length > 0) {
        this.host.tell(chatId, [...new Set(lines)].join(" "));
      }
    });
  }

  // The box shows and keeps what the daemon made of the picture, not what came in.
  private async finish(
    chatId: string,
    draft: Draft,
    key: number,
    picture: ChatPicture,
  ): Promise<void> {
    if (!draft.holds(key)) {
      this.forget(chatId, picture);
      return;
    }
    let bytes: ChatPictureResult | null = null;
    try {
      bytes = await this.bytesOf(chatId, picture.id);
    } finally {
      if (bytes === null || !draft.holds(key)) {
        this.forget(chatId, picture);
      }
    }
    draft.putPicture(key, { isReady: true, picture, bytes });
  }

  private forget(chatId: string, picture: ChatPicture): void {
    void this.host
      .req("chat.dropPicture", { chatId, pictureId: picture.id })
      .catch(() => undefined);
  }

  takeOut(chatId: string, key: number): void {
    const draft = this.host.draft(chatId);
    const found = draft.getPictures().find((p) => p.key === key);
    draft.dropPicture(key);
    if (found?.picture != null) {
      this.forget(chatId, found.picture);
    }
  }

  onDisconnected(): void {
    for (const [, draft] of this.host.drafts()) {
      draft.setPictures(
        draft
          .getPictures()
          .map((p) => (p.bytes === null ? p : { ...p, isReady: false })),
      );
    }
  }

  // ST6: a new connection holds nothing, so the box's pictures are added again.
  onConnected(): void {
    for (const [chatId, draft] of this.host.drafts()) {
      const keys = draft.getPictures().flatMap((p) => (p.bytes ? [p.key] : []));
      if (keys.length > 0) {
        void this.next(() => this.addAgain(chatId, draft, keys));
      }
    }
  }

  private async addAgain(
    chatId: string,
    draft: Draft,
    keys: readonly number[],
  ): Promise<void> {
    for (const key of keys) {
      const was = draft.getPictures().find((p) => p.key === key);
      if (was === undefined || was.isReady || was.bytes === null) {
        continue;
      }
      try {
        const picture = await this.hand(chatId, was.bytes.data, true);
        if (picture.sha256 === was.picture?.sha256 && draft.holds(key)) {
          draft.putPicture(key, { ...was, isReady: true, picture });
        } else {
          await this.finish(chatId, draft, key, picture);
        }
      } catch (e) {
        if (isDropped(e)) {
          return;
        }
        draft.dropPicture(key);
        this.host.tell(chatId, requestErrorCopy(e));
      }
    }
  }

  // ST5: a queued or returned message comes back whole: its pictures' bytes first, then the message itself.
  async takeBack(chatId: string, entry: QueuedMessage): Promise<void> {
    const bytes = new Map<string, ChatPictureResult>();
    const unread: number[] = [];
    try {
      for (const picture of entry.pictures ?? []) {
        try {
          bytes.set(picture.id, await this.bytesOf(chatId, picture.id));
        } catch (e) {
          if (reasonOf(e) !== "pictureUnreadable") {
            throw e;
          }
          unread.push(picture.number);
        }
      }
      const r = await this.host.req<ChatUnqueueResult>("chat.unqueue", {
        chatId,
        queueId: entry.queueId,
      });
      this.putBack(chatId, { ...entry, ...r }, bytes, true);
      if (unread.length > 0) {
        this.host.tell(chatId, PICTURE_COPY.leftOut(unread));
      }
    } catch (e) {
      if (isDropped(e) && entry.pictures !== undefined) {
        const lost = this.lost.get(chatId) ?? [];
        this.lost.set(chatId, [...lost, { entry, bytes }]);
      }
      throw e;
    }
  }

  private putBack(
    chatId: string,
    entry: QueuedMessage,
    bytes: ReadonlyMap<string, ChatPictureResult>,
    isReady: boolean,
  ): void {
    const draft = this.host.draft(chatId);
    draft.appendRestored(entry.spans);
    const back: DraftPicture[] = [];
    for (const picture of entry.pictures ?? []) {
      const of = bytes.get(picture.id);
      if (of === undefined) {
        this.forget(chatId, picture);
      } else {
        back.push({ ...this.reading(), isReady, picture, bytes: of });
      }
    }
    draft.setPictures([...draft.getPictures(), ...back]);
  }

  // WI7: what was sent stays in the box until the daemon says whether it has it.
  onUnanswered(
    chatId: string,
    text: string,
    sent: readonly DraftPicture[],
  ): void {
    this.unanswered.set(chatId, { text, sent });
  }

  isUnanswered(chatId: string): boolean {
    return this.unanswered.has(chatId);
  }

  private findUnanswered(
    chatId: string,
    isThere: (pictureId: string) => boolean,
  ): void {
    const found = this.unanswered.get(chatId);
    if (found === undefined) {
      return;
    }
    this.unanswered.delete(chatId);
    if (found.sent.some(({ picture }) => picture && isThere(picture.id))) {
      for (const { key } of found.sent) {
        this.takeOut(chatId, key);
      }
      this.host.arrived(chatId, found.text);
    }
    // The box looks again whether it can send.
    const draft = this.host.draft(chatId);
    draft.setPictures([...draft.getPictures()]);
  }

  // ST5: once the queue and the chat are known again, a message that stands in neither had left the queue for this box.
  findLost(
    chatId: string,
    queued: readonly QueuedMessage[],
    isInChat: (pictureId: string) => boolean,
  ): void {
    this.findUnanswered(
      chatId,
      (id) =>
        isInChat(id) ||
        queued.some((q) => q.pictures?.some((p) => p.id === id) === true),
    );
    const lost = this.lost.get(chatId);
    if (lost === undefined) {
      return;
    }
    this.lost.delete(chatId);
    for (const { entry, bytes } of lost) {
      const isThere =
        queued.some((q) => q.queueId === entry.queueId) ||
        (entry.pictures ?? []).some((p) => isInChat(p.id));
      if (!isThere) {
        this.putBack(chatId, entry, bytes, false);
      }
    }
    const draft = this.host.draft(chatId);
    const keys = draft
      .getPictures()
      .flatMap((p) => (p.isReady || p.bytes === null ? [] : [p.key]));
    void this.next(() => this.addAgain(chatId, draft, keys));
  }

  async removeQueued(chatId: string, entry: QueuedMessage): Promise<void> {
    const r = await this.host.req<ChatUnqueueResult>("chat.unqueue", {
      chatId,
      queueId: entry.queueId,
    });
    for (const picture of r.pictures ?? []) {
      this.forget(chatId, picture);
    }
  }

  onChatGone(chatId: string): void {
    this.lost.delete(chatId);
    this.unanswered.delete(chatId);
    this.host.draft(chatId).setPictures([]);
  }

  // WI4, WA2: a picture of the chat by its own address; one is read at a time, and one that is out of view by then isn't.
  show(
    chatId: string,
    pictureId: string,
    onDone: (address: string | null, error: unknown) => void,
  ): () => void {
    let isWanted = true;
    let address: string | null = null;
    this.reads = this.reads.then(async () => {
      if (!isWanted) {
        return;
      }
      try {
        const bytes = await this.bytesOf(chatId, pictureId);
        // The view may have let go of it meanwhile.
        if (isWanted as boolean) {
          address = addressOf(bytes);
          onDone(address, null);
        }
      } catch (e) {
        if (isWanted as boolean) {
          onDone(null, e);
        }
      }
    });
    return () => {
      isWanted = false;
      if (address !== null) {
        URL.revokeObjectURL(address);
      }
    };
  }
}
