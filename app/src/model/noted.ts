// What the user notes for later: the commands' refusals, each project's waiting list and its preferences box (V2.5 D10b CP, WL, PB).
import type { InvalidParamsData } from "../generated/InvalidParamsData";
import type { PendingListResult } from "../generated/PendingListResult";
import type { ProjectPreferencesResult } from "../generated/ProjectPreferencesResult";
import type { SpanOrigin } from "../generated/SpanOrigin";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import { isRelayError, reasonOf } from "../relay/types";
import { relayTag } from "./copy";
import { Draft, type EditResult } from "./draft";
import { say, tell } from "./dreamCopy";
import {
  type Box,
  type BoxRefusal,
  type CommandRefusal,
  type DreamsHost,
  NO_BOX,
  NO_LIST,
  type NotedList,
  faultOf,
  movedLine,
  sameSpans,
} from "./dreams";
import { escapeCode } from "./escape";
import { type Words, wordsText } from "./memoryCopy";
import { type Landed, Reads } from "./reads";

const listKey = (projectId: string): string => `list:${projectId}`;
const boxKey = (projectId: string): string => `box:${projectId}`;

const dataOf = (e: unknown): Partial<InvalidParamsData> =>
  isRelayError(e) ? (e.data ?? {}) : {};

const isLost = (e: unknown): boolean => relayTag(e) === "disconnected";

function commandRefusal(e: unknown): CommandRefusal {
  const { name, codePoint } = dataOf(e);
  const words = (): Words => {
    switch (reasonOf(e)) {
      case "pasted":
        return say("CP2.pasted");
      case "tooLong":
        return say("CP2.tooLong");
      case "badText":
        return say("CP2.badText", { mark: escapeCode(codePoint ?? 0) });
      case "secret":
        return say("CP2.secret", name ?? "");
      case "listFull":
        return say("CP2.listFull");
      case "onboardingChat":
        return say("CP2.onboardingChat");
      case "secretsUnavailable":
        return say("CP2.secretsUnavailable");
      case "dreamStateBusy":
        return say("CP2.dreamStateBusy");
      case "dreamStateUnavailable":
        return say("CP2.dreamStateUnavailable");
      default:
        return say("CP2.other");
    }
  };
  return { words: words(), see: reasonOf(e) === "listFull" };
}

function boxRefusal(e: unknown): BoxRefusal {
  const { name, codePoint, line = null } = dataOf(e);
  const words = (at: number): Words => {
    switch (reasonOf(e)) {
      case "pasted":
        return line === null ? say("CP2.pasted") : say("PB1.pasted", at);
      case "tooLong":
        return line === null ? say("CP2.tooLong") : say("PB2.tooLong", at);
      case "badText":
        return say("PB2.badText", at, { mark: escapeCode(codePoint ?? 0) });
      case "secret":
        return say("PB2.secret", at, name ?? "");
      case "listFull":
        return say("CP2.listFull");
      case "dreamStateBusy":
        return say("RU3.busy");
      default:
        return say("PB2.other");
    }
  };
  return { line, words };
}

export const refusalWords = ({ line, words }: BoxRefusal): Words =>
  words(line ?? 1);

export class NotedThings {
  private readonly reads = new Reads();
  private readonly watched = new Map<string, number>();
  private readonly drafts = new Map<string, Draft>();
  private readonly dropping = new Set<string>();
  // What a save under way holds, and the boxes another window changed meanwhile.
  private readonly sent = new Map<string, readonly UserMessageSpan[]>();
  private readonly overtaken = new Set<string>();
  // The item "See the list" is about, until the list's next answer.
  private toSee: { projectId: string; itemId: string } | null = null;
  private presses = 0;
  private link = 0;

  constructor(private readonly host: DreamsHost) {}

  onDisconnected(): void {
    this.link += 1;
    this.reads.cut();
    this.dropping.clear();
    this.sent.clear();
    this.overtaken.clear();
    this.host.set({
      boxes: Object.fromEntries(
        Object.entries(this.host.dreams().boxes).map(([id, box]) => [
          id,
          { ...box, saving: false },
        ]),
      ),
    });
  }

  onConnected(): void {
    for (const key of this.watched.keys()) {
      this.readKey(key);
    }
  }

  onChanged(projectId: string): void {
    for (const key of [listKey(projectId), boxKey(projectId)]) {
      if (this.watched.has(key)) {
        this.readKey(key);
      }
    }
  }

  // While a view shows it, what it shows is read again whenever it changed.
  private watch(key: string): () => void {
    this.watched.set(key, (this.watched.get(key) ?? 0) + 1);
    if (this.host.connected()) {
      this.readKey(key);
    }
    return () => {
      const left = (this.watched.get(key) ?? 1) - 1;
      if (left === 0) {
        this.watched.delete(key);
      } else {
        this.watched.set(key, left);
      }
    };
  }

  private readKey(key: string): void {
    const at = key.indexOf(":");
    const projectId = key.slice(at + 1);
    if (key.slice(0, at) === "list") {
      this.readList(projectId);
    } else {
      this.readBox(projectId);
    }
  }

  // --- /remember ---

  // Whether the words were noted; false leaves them in the box.
  async remember(
    chatId: string,
    spans: UserMessageSpan[],
    isOpen: () => boolean,
  ): Promise<boolean> {
    this.leaveRefusal(chatId);
    try {
      await this.host.req("pending.add", { chatId, spans });
      return true;
    } catch (e) {
      if (!isLost(e)) {
        this.refuse(chatId, commandRefusal(e), isOpen());
      }
      return false;
    }
  }

  nothingToNote(chatId: string): void {
    this.refuse(chatId, { words: say("CP1.empty"), see: false }, true);
  }

  refuseCommand(chatId: string, words: CommandRefusal["words"]): void {
    this.refuse(chatId, { words, see: false }, true);
  }

  private refuse(
    chatId: string,
    refusal: CommandRefusal,
    aloud: boolean,
  ): void {
    this.host.set({
      refusals: { ...this.host.dreams().refusals, [chatId]: refusal },
    });
    if (aloud) {
      this.host.say(wordsText(refusal.words), true);
    }
  }

  leaveRefusal(chatId: string): void {
    const { refusals } = this.host.dreams();
    if (refusals[chatId] !== undefined) {
      this.host.set({
        refusals: Object.fromEntries(
          Object.entries(refusals).filter(([id]) => id !== chatId),
        ),
      });
    }
  }

  // --- The waiting list ---

  private list(projectId: string): NotedList {
    return this.host.dreams().lists[projectId] ?? NO_LIST;
  }

  private setList(projectId: string, patch: Partial<NotedList>): void {
    this.host.set({
      lists: {
        ...this.host.dreams().lists,
        [projectId]: { ...this.list(projectId), ...patch },
      },
    });
  }

  watchList = (projectId: string): (() => void) =>
    this.watch(listKey(projectId));

  // CP2: "See the list" puts the focus on this item once the list was read.
  see(projectId: string, itemId: string): void {
    this.toSee = { projectId, itemId };
    if (this.watched.has(listKey(projectId))) {
      this.readList(projectId);
    }
  }

  readList(projectId: string): void {
    this.reads.read(
      listKey(projectId),
      () => this.host.req<PendingListResult>("pending.list", { projectId }),
      (landed) => {
        this.landList(projectId, landed);
      },
      () => this.watched.has(listKey(projectId)),
    );
  }

  private landList(projectId: string, landed: Landed<PendingListResult>): void {
    if ("error" in landed) {
      const fault = faultOf(landed.error);
      this.setList(projectId, { fault });
      this.host.say(
        tell(
          fault.kind === "state" ? "RU3.dreamStateUnavailable" : "RU3.failed",
        ),
        true,
      );
      return;
    }
    const { items } = landed.value;
    const { rows, goTo } = this.list(projectId);
    const here = new Set(items.map((i) => i.id));
    const { toSee } = this;
    const isSeen = toSee?.projectId === projectId;
    if (isSeen) {
      this.toSee = null;
      this.presses += 1;
    }
    this.setList(projectId, {
      items,
      fault: null,
      rows: Object.fromEntries(
        Object.entries(rows).filter(([id]) => here.has(id)),
      ),
      goTo: isSeen ? { n: this.presses, id: toSee.itemId } : goTo,
    });
  }

  private setRow(projectId: string, itemId: string, words: Words | null): void {
    const rows = Object.entries(this.list(projectId).rows).filter(
      ([id]) => id !== itemId,
    );
    this.setList(projectId, {
      rows: Object.fromEntries(
        words === null ? rows : [...rows, [itemId, words]],
      ),
    });
  }

  async remove(projectId: string, itemId: string): Promise<void> {
    if (!this.host.connected() || this.dropping.has(itemId)) {
      return;
    }
    const { link } = this;
    this.dropping.add(itemId);
    this.setRow(projectId, itemId, null);
    try {
      await this.host.req("pending.drop", { itemId });
      if (link !== this.link) {
        return;
      }
      this.dropping.delete(itemId);
      const isAsked = this.reads.drop(listKey(projectId));
      const { items } = this.list(projectId);
      this.setList(projectId, {
        items: items?.filter((i) => i.id !== itemId) ?? null,
      });
      this.host.say(tell("WL2.removed"), false);
      if (isAsked) {
        this.readList(projectId);
      }
    } catch (e) {
      if (link !== this.link || isLost(e)) {
        return;
      }
      this.dropping.delete(itemId);
      const fault = faultOf(e);
      if (fault.kind === "state") {
        this.setList(projectId, { fault });
        return;
      }
      const words = say(
        reasonOf(e) === "dreamStateBusy" ? "RU3.busy" : "PB2.other",
      );
      this.setRow(projectId, itemId, words);
      this.host.say(wordsText(words), true);
    }
  }

  // --- The preferences box ---

  private box(projectId: string): Box {
    return this.host.dreams().boxes[projectId] ?? NO_BOX;
  }

  private setBox(projectId: string, patch: Partial<Box>): void {
    this.host.set({
      boxes: {
        ...this.host.dreams().boxes,
        [projectId]: { ...this.box(projectId), ...patch },
      },
    });
  }

  watchBox = (projectId: string): (() => void) => this.watch(boxKey(projectId));

  boxDraft(projectId: string): Draft {
    let draft = this.drafts.get(projectId);
    if (draft === undefined) {
      draft = new Draft();
      this.drafts.set(projectId, draft);
    }
    return draft;
  }

  private readBox(projectId: string): void {
    this.reads.read(
      boxKey(projectId),
      () =>
        this.host.req<ProjectPreferencesResult>("project.preferences", {
          projectId,
        }),
      (landed) => {
        this.landBox(projectId, landed);
      },
      () => this.watched.has(boxKey(projectId)),
    );
  }

  private landBox(
    projectId: string,
    landed: Landed<ProjectPreferencesResult>,
  ): void {
    if ("error" in landed) {
      const fault = faultOf(landed.error);
      this.setBox(projectId, { fault });
      this.host.say(
        tell(fault.kind === "state" ? "PB.unreadable" : "RU3.failed"),
        true,
      );
      return;
    }
    const { spans } = landed.value;
    const sent = this.sent.get(projectId);
    if (sent !== undefined) {
      if (!sameSpans(sent, spans)) {
        this.overtaken.add(projectId);
      }
      return;
    }
    const { stored, elsewhere } = this.box(projectId);
    const draft = this.boxDraft(projectId);
    const own = draft.spans();
    if (sameSpans(own, stored ?? []) && !sameSpans(own, spans)) {
      draft.load(spans);
      this.setBox(projectId, {
        stored: spans,
        fault: null,
        refusal: null,
        elsewhere: false,
      });
      return;
    }
    const isNew = stored !== null && !sameSpans(stored, spans);
    const isElsewhere = !sameSpans(own, spans) && (elsewhere || isNew);
    this.setBox(projectId, {
      stored: spans,
      fault: null,
      elsewhere: isElsewhere,
    });
    if (isElsewhere && !elsewhere) {
      this.host.say(tell("PB1.changedElsewhere"), false);
    }
  }

  // PB2: a refused line's reason moves with its line, and goes when the line changes.
  editBox(
    projectId: string,
    start: number,
    end: number,
    inserted: string,
    origin: SpanOrigin,
  ): EditResult {
    const draft = this.boxDraft(projectId);
    const old = draft.display();
    const result = draft.applyEdit(start, end, inserted, origin);
    const { refusal } = this.box(projectId);
    if (refusal !== null) {
      const line =
        refusal.line === null
          ? null
          : movedLine(old, refusal.line, start, end, inserted);
      if (line === null) {
        this.setBox(projectId, { refusal: null });
      } else if (line !== refusal.line) {
        this.setBox(projectId, { refusal: { ...refusal, line } });
      }
    }
    return result;
  }

  loadStored(projectId: string): void {
    const { stored } = this.box(projectId);
    if (stored !== null) {
      this.boxDraft(projectId).load(stored);
      this.setBox(projectId, { elsewhere: false, refusal: null });
    }
  }

  async saveBox(projectId: string): Promise<void> {
    if (!this.host.connected() || this.box(projectId).saving) {
      return;
    }
    const { link } = this;
    const spans = this.boxDraft(projectId).spans();
    this.sent.set(projectId, spans);
    this.setBox(projectId, { saving: true, refusal: null });
    try {
      await this.host.req("project.setPreferences", { projectId, spans });
      if (link !== this.link) {
        return;
      }
      this.reads.drop(boxKey(projectId));
      this.setBox(projectId, {
        saving: false,
        stored: spans,
        elsewhere: false,
      });
      this.host.say(tell("PB1.saved"), false);
      this.sent.delete(projectId);
      this.lookAgain(projectId);
    } catch (e) {
      if (link !== this.link || isLost(e)) {
        return;
      }
      const refusal = boxRefusal(e);
      this.setBox(projectId, { saving: false, refusal });
      this.host.say(wordsText(refusalWords(refusal)), true);
      this.sent.delete(projectId);
      this.lookAgain(projectId);
    }
  }

  private lookAgain(projectId: string): void {
    if (this.overtaken.delete(projectId)) {
      this.readBox(projectId);
    }
  }
}
