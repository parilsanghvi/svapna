// @vitest-environment jsdom
// B8: pictures that come back from the queue, over a lost connection and over a switch (b8-pictures-tests.md T-PC-17, 19, 20, 33).
import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { UserMessageSpan } from "../generated/UserMessageSpan";
import { CONNECTED, must } from "./a4-fixtures";
import {
  type B8,
  CANT_READ,
  HELIUM,
  SONNET,
  WARNING,
  boxNames,
  boxed,
  buttonOf,
  calm,
  clicked,
  comeBack,
  cutOff,
  dialog,
  enter,
  errorText,
  inChat,
  jpgFile,
  noteText,
  open8,
  outOf,
  pasteFiles,
  pngFile,
  sendButton,
  stopText,
  useB8Env,
  went,
} from "./b8-fixtures";
import {
  chatInfo,
  composer,
  disconnected,
  ev,
  openChat,
  push,
  rpcError,
  stateChanged,
  type,
} from "./harness";

useB8Env();

// Messages with these numbers of pictures wait in the queue of a chat that works.
async function queued(counts: number[], list: "pending" | "returned") {
  return open8({
    chats: [chatInfo("c1", list === "pending" ? "running" : "idle")],
    before: (d) => {
      const w = d.world("c1");
      for (const [i, count] of counts.entries()) {
        const pictures = Array.from({ length: count }, (_, n) => {
          const data = btoa(`png:q${String(i)}-${String(n)}`);
          return d.add(w, data).picture;
        });
        w.drafts.clear();
        w[list].push({
          queueId: `old${String(i)}`,
          spans: [{ text: `waits ${String(i)}`, origin: "typed" }],
          ...(count > 0 ? { pictures } : {}),
        });
      }
    },
  });
}

const edit = (at = 0): HTMLButtonElement =>
  buttonOf(must(document.querySelectorAll(".queued li")[at]), "Edit");

const methodsOf = ({ s }: B8): (string | undefined)[] =>
  s.fr.calls
    .map((c) => c.method)
    .filter((m) => m === "chat.picture" || m === "chat.unqueue");

const messages = ({ d }: B8): ChatEvent[] =>
  d.world("c1").events.filter((e) => e.type === "userMessage");

// A message with its pictures is in one place, once: the box, the queue or the chat.
function isInOnePlace(b: B8, text: string, pictures: number): void {
  const w = b.d.world("c1");
  const waits = [...w.pending, ...w.returned].filter((q) =>
    q.spans.some((of) => of.text === text),
  );
  const isInBox = composer().value.includes(text);
  expect(waits.length + (isInBox ? 1 : 0)).toBe(1);
  if (isInBox) {
    expect(boxed()).toHaveLength(pictures);
    expect(sendButton().disabled).toBe(false);
  } else {
    expect(waits[0]?.pictures).toHaveLength(pictures);
    expect(boxed()).toHaveLength(0);
  }
}

describe("T-PC-17 queued with pictures (ST5)", () => {
  test("pulled back: the bytes first, then the message leaves the queue", async () => {
    const b = await queued([2], "pending");
    await calm();
    await clicked(edit());
    expect(methodsOf(b).slice(0, 3)).toEqual([
      "chat.picture",
      "chat.picture",
      "chat.unqueue",
    ]);
    expect(composer().value).toBe("waits 0");
    expect(boxNames()).toEqual([
      "Picture 1, 1920 by 1080",
      "Picture 2, 1920 by 1080",
    ]);
    expect(b.d.world("c1").pending).toEqual([]);
    expect(b.s.store.draft("c1").getPictures()).toMatchObject([
      { bytes: { data: btoa("png:q0-0") } },
      { bytes: { data: btoa("png:q0-1") } },
    ]);
  });

  test("pulled back, then the daemon is killed: text and pictures are still there", async () => {
    const b = await queued([2], "pending");
    await calm();
    await clicked(edit());
    await cutOff(b);
    b.d.startsAnew();
    expect(boxed()).toHaveLength(2);
    await comeBack(b);
    await push(b.s, [stateChanged("c1", "idle", 0)]);
    isInOnePlace(b, "waits 0", 2);
    await enter();
    expect(messages(b)).toMatchObject([{ pictures: [{}, {}] }]);
  });

  test("the bytes can't be fetched: the message stays in the queue", async () => {
    const b = await queued([2], "pending");
    await calm();
    let asked = 0;
    b.d.before = (method) => {
      asked += method === "chat.picture" ? 1 : 0;
      if (method === "chat.picture" && asked === 2) {
        throw rpcError(-32603);
      }
    };
    await clicked(edit());
    expect(b.s.fr.requests("chat.unqueue")).toEqual([]);
    expect(b.d.world("c1").pending).toHaveLength(1);
    expect(boxed()).toHaveLength(0);
    expect(composer().value).toBe("");
  });

  test("one of them is damaged: the rest comes back, and a line names it", async () => {
    const b = await queued([3], "pending");
    await calm();
    b.d.unreadable.add(2);
    await clicked(edit());
    expect(composer().value).toBe("waits 0");
    expect(boxNames()).toEqual([
      "Picture 1, 1920 by 1080",
      "Picture 3, 1920 by 1080",
    ]);
    expect(errorText()).toBe("Picture 2 can't be read, so it was left out.");
  });

  test("removed: the files go at once", async () => {
    const b = await queued([2], "pending");
    await calm();
    await clicked(
      buttonOf(must(document.querySelector(".queued li")), "Remove"),
    );
    expect(b.d.world("c1").files.size).toBe(0);
    expect(boxed()).toHaveLength(0);
  });

  test("another window was quicker: nothing comes into this box", async () => {
    const b = await queued([1], "pending");
    await calm();
    b.s.fr.on("chat.unqueue", () => {
      throw rpcError(-32602, "unknownQueueEntry");
    });
    await clicked(edit());
    expect(boxed()).toHaveLength(0);
    expect(composer().value).toBe("");
    expect(b.d.world("c1").files.size).toBe(1);
  });

  test("after a Stop all seventeen are in the box, and Send is off until twelve are out", async () => {
    const b = await open8({ chats: [chatInfo("c1", "running")] });
    type(composer(), "my own");
    await pasteFiles(pngFile("a"), pngFile("b"));
    const w = b.d.world("c1");
    const own = new Set(w.drafts);
    for (const n of [0, 1, 2]) {
      const pictures = Array.from({ length: 5 }, (_, i) => {
        const data = btoa(`png:${String(n)}${String(i)}`);
        return b.d.add(w, data).picture;
      });
      w.returned.push({
        queueId: `r${String(n)}`,
        spans: [{ text: `waited ${String(n)}`, origin: "typed" }],
        pictures,
      });
    }
    w.drafts.clear();
    own.forEach((id) => w.drafts.add(id));
    await push(b.s, [stateChanged("c1", "idle", 0)]);
    b.d.tellQueue("c1");
    await calm();
    await calm();
    expect(boxed()).toHaveLength(17);
    expect(composer().value).toBe("my own\nwaited 0\nwaited 1\nwaited 2");
    expect(w.returned).toEqual([]);
    for (let left = 17; left > 5; left -= 1) {
      expect(sendButton().disabled).toBe(true);
      expect(stopText()).toContain("at most 5 pictures");
      await clicked(outOf(boxed()[0]));
    }
    expect(stopText()).toBeUndefined();
    expect(sendButton().disabled).toBe(false);
    await enter();
    expect(messages(b)).toHaveLength(1);
  });

  // The connection ends, or the daemon is killed, at each of these requests, before it is done or right after.
  const cuts: [string, string, number, boolean][] = [
    ["before the first bytes", "chat.picture", 1, false],
    ["after half of them", "chat.picture", 2, false],
    ["with the last bytes here", "chat.unqueue", 1, false],
    ["with the message gone from the queue", "chat.unqueue", 1, true],
  ];
  test.each(
    (["pending", "returned"] as const).flatMap((list) =>
      cuts.flatMap((cut) =>
        [false, true].map((isFirst) => [list, isFirst, ...cut] as const),
      ),
    ),
  )(
    "%s, the answer before the queue: %s, %s: one place, once",
    async (list, isFirst, _, method, nth, isDone) => {
      const b = await open8();
      b.d.isAnswerFirst = isFirst;
      const w = b.d.world("c1");
      const pictures = ["a", "b"].map(
        (n) => b.d.add(w, btoa(`png:${n}`)).picture,
      );
      w.drafts.clear();
      let seen = 0;
      const answer = (p: Record<string, unknown>) => {
        const at = w[list].findIndex((e) => e.queueId === p.queueId);
        const [entry] = w[list].splice(at, 1);
        for (const { id } of entry?.pictures ?? []) {
          w.files.delete(id);
        }
      };
      b.d.before = (now) => {
        seen += now === method ? 1 : 0;
        if (now === method && seen === nth) {
          if (isDone) {
            answer({ queueId: "q" });
          }
          b.d.drop();
          b.d.startsAnew();
        }
      };
      w[list].push({
        queueId: "q",
        spans: [{ text: "waits here", origin: "typed" }],
        pictures,
      });
      b.d.tellQueue("c1");
      await calm();
      if (list === "pending") {
        await clicked(edit());
      }
      expect(b.d.isUp).toBe(false);
      await cutOff(b);
      await comeBack(b);
      await calm();
      isInOnePlace(b, "waits here", 2);
    },
  );
});

describe("T-PC-19 the connection or the daemon goes (ST6, WA1)", () => {
  async function three(): Promise<B8> {
    const b = await open8({
      chats: [chatInfo("c1")],
      before: (d) => {
        d.has("c1", 1);
        const w = d.world("c1");
        const { picture } = d.add(w, btoa("png:queued"));
        w.drafts.clear();
        w.returned.push({
          queueId: "q",
          spans: [{ text: "from the queue", origin: "typed" }],
          pictures: [picture],
        });
      },
    });
    await calm();
    act(() => {
      must(inChat()[0]).click();
    });
    await calm();
    await clicked(buttonOf(dialog(), "Use again"));
    await pasteFiles(jpgFile());
    expect(boxed()).toHaveLength(3);
    return b;
  }
  const shas = ({ s }: B8) =>
    s.store
      .draft("c1")
      .getPictures()
      .map((p) => p.picture?.sha256);

  test("dropped, twice: all three are added again as they were, and go together", async () => {
    const b = await three();
    const before = shas(b);
    for (let i = 0; i < 2; i += 1) {
      await cutOff(b);
      expect(boxNames()).toEqual(Array(3).fill("Reading a picture"));
      expect(sendButton().disabled).toBe(true);
      await enter();
      await comeBack(b);
    }
    expect(shas(b)).toEqual(before);
    const again = b.s.fr.requests("chat.addPicture").slice(-3);
    expect(again.every((p) => p.again === true)).toBe(true);
    expect(went(b.s.fr)).toEqual([]);
    await enter();
    expect(messages(b).at(-1)).toMatchObject({ pictures: [{}, {}, {}] });
  });

  test("killed: all three are still there, and the box shows what the new daemon keeps", async () => {
    const b = await three();
    await cutOff(b);
    b.d.startsAnew();
    await comeBack(b);
    expect(boxed()).toHaveLength(3);
    const { files } = b.d.world("c1");
    for (const { picture, bytes } of b.s.store.draft("c1").getPictures()) {
      expect(files.get(must(picture).id)?.data).toBe(bytes?.data);
    }
    await enter();
    expect(messages(b).at(-1)).toMatchObject({ pictures: [{}, {}, {}] });
  });

  test("Send pressed before all three are in sends nothing, then or later", async () => {
    const b = await three();
    await cutOff(b);
    const held = b.s.fr.hold("chat.addPicture");
    await comeBack(b);
    await enter();
    await clicked(sendButton());
    expect(went(b.s.fr)).toEqual([]);
    const data = btoa("png:queued");
    held.resolve(b.d.add(b.d.world("c1"), data));
    await calm();
    await calm();
    expect(went(b.s.fr)).toEqual([]);
    expect(sendButton().disabled).toBe(false);
  });

  test("in a chat that isn't on screen too", async () => {
    const b = await open8();
    type(composer(), "later");
    await pasteFiles(pngFile());
    await openChat(b.s, "c2");
    await cutOff(b);
    await comeBack(b);
    await openChat(b.s, "c1");
    await calm();
    expect(boxed()).toHaveLength(1);
    await enter();
    expect(messages(b)).toMatchObject([{ pictures: [{}] }]);
  });

  test("another window filled the task meanwhile: refused at Send, and all of it stays", async () => {
    const b = await three();
    await cutOff(b);
    await comeBack(b);
    b.s.fr.on("chat.send", () => {
      throw rpcError(-32602, "picturesFull");
    });
    await enter();
    expect(errorText()).toContain("holds as many pictures as it can");
    expect(boxed()).toHaveLength(3);
    expect(composer().value).toContain("from the queue");
  });
});

describe("T-PC-20 taking it out never harms a sent one (ST6, WA1)", () => {
  // The daemon stored the message, and the connection ended before its answer.
  async function lost(
    meanwhile: (b: B8) => Promise<void> = () => Promise.resolve(),
  ): Promise<B8> {
    const b = await open8();
    type(composer(), "look");
    await pasteFiles(pngFile("a"), pngFile("b"));
    let isFirst = true;
    b.d.before = (method) => {
      if (method === "chat.send" && isFirst) {
        isFirst = false;
        const w = b.d.world("c1");
        const pictures = [...w.drafts].map(
          (id) => must(w.files.get(id)).picture,
        );
        w.drafts.clear();
        b.d.say("c1", [{ text: "look", origin: "typed" }], pictures);
        b.d.drop();
      }
    };
    await enter();
    await cutOff(b);
    await meanwhile(b);
    await comeBack(b);
    return b;
  }

  test("the chat shows the message once, with both pictures, and the x harms neither", async () => {
    const b = await lost();
    expect(inChat()).toHaveLength(2);
    for (const li of boxed()) {
      await clicked(outOf(li));
    }
    expect([...b.d.world("c1").sent]).toHaveLength(2);
    for (const id of b.d.world("c1").sent) {
      expect(b.d.world("c1").files.has(id)).toBe(true);
    }
    expect(inChat()).toHaveLength(2);
  });

  test("Send pressed again stores no second message", async () => {
    const b = await lost();
    await enter();
    expect(messages(b)).toHaveLength(1);
  });

  // What a message meets on its way, and when the window hears that its answer is lost.
  const WAYS = (["chat.send", "chat.queue"] as const).flatMap((method) =>
    (["stored", "not stored"] as const).flatMap((what) =>
      (["before", "during", "after"] as const).map(
        (when) => [method, what, when] as const,
      ),
    ),
  );

  test.each(WAYS)(
    "%s was %s, its error comes %s the new connection: one message, and nothing lost",
    async (method, what, when) => {
      const b = await open8();
      if (method === "chat.queue") {
        await push(b.s, [stateChanged("c1", "running", 0)]);
      }
      const w = b.d.world("c1");
      // While a run goes, Stop stands in Send's place.
      const isOff = () => b.s.store.pictureStop("c1") !== null;
      type(composer(), "look");
      await pasteFiles(pngFile("a"), jpgFile("b"));
      const held = b.s.fr.hold(method);
      await enter();
      if (what === "stored") {
        const ids = [...w.drafts];
        const pictures = ids.map((id) => must(w.files.get(id)).picture);
        const spans: UserMessageSpan[] = [{ text: "look", origin: "typed" }];
        w.drafts.clear();
        if (method === "chat.send") {
          b.d.say("c1", spans, pictures);
        } else {
          w.pending.push({ queueId: "q9", spans, pictures });
        }
      }
      const fails = async () => {
        held.reject(disconnected());
        await calm();
      };
      if (when === "before") {
        b.d.drop();
        await fails();
      }
      await cutOff(b);
      if (when === "during") {
        await fails();
      }
      expect(composer().value).toBe("look");
      expect(boxed()).toHaveLength(2);
      expect(method === "chat.queue" || sendButton().disabled).toBe(true);
      b.d.isUp = true;
      await push(b.s, [CONNECTED]);
      if (what === "stored") {
        await enter();
      }
      await calm();
      if (when === "after") {
        await fails();
      }
      await calm();
      const stored = () =>
        messages(b).length + w.pending.length + w.returned.length;
      if (what === "stored") {
        expect(boxed()).toHaveLength(0);
        expect(composer().value).toBe("");
        expect(errorText()).toBeUndefined();
      } else {
        expect(composer().value).toBe("look");
        expect(boxNames()).toHaveLength(2);
        expect(isOff()).toBe(false);
        expect(stored()).toBe(0);
      }
      await enter();
      expect(stored()).toBe(1);
      expect(boxed()).toHaveLength(0);
      const [only] = [...messages(b), ...w.pending];
      expect(only).toMatchObject({ pictures: [{}, {}] });
      expect(w.drafts.size).toBe(0);
    },
  );

  test("words typed after the connection was lost stay, without the pictures that went", async () => {
    const b = await open8();
    type(composer(), "look");
    await pasteFiles(pngFile("a"));
    const w = b.d.world("c1");
    const held = b.s.fr.hold("chat.send");
    await enter();
    const pictures = [...w.drafts].map((id) => must(w.files.get(id)).picture);
    w.drafts.clear();
    b.d.say("c1", [{ text: "look", origin: "typed" }], pictures);
    held.reject(disconnected());
    await cutOff(b);
    type(composer(), ", and this too");
    await comeBack(b);
    expect(boxed()).toHaveLength(0);
    expect(composer().value).toBe("look, and this too");
    await enter();
    expect(messages(b)).toHaveLength(2);
  });

  test("another chat is on screen when the connection comes back: still one message", async () => {
    const b = await lost((of) => openChat(of.s, "c2"));
    await openChat(b.s, "c1");
    await calm();
    expect(boxed()).toHaveLength(0);
    expect(composer().value).toBe("");
    await enter();
    expect(messages(b)).toHaveLength(1);
  });

  test("the queue gave it back meanwhile: it is in the box once", async () => {
    const b = await open8();
    await push(b.s, [stateChanged("c1", "running", 0)]);
    type(composer(), "look");
    await pasteFiles(pngFile("a"));
    const w = b.d.world("c1");
    const held = b.s.fr.hold("chat.queue");
    await enter();
    const pictures = [...w.drafts].map((id) => must(w.files.get(id)).picture);
    w.drafts.clear();
    const spans: UserMessageSpan[] = [{ text: "look", origin: "typed" }];
    w.returned.push({ queueId: "q9", spans, pictures });
    held.reject(disconnected());
    await cutOff(b);
    await comeBack(b);
    await calm();
    expect(boxed()).toHaveLength(1);
    expect(composer().value).toBe("look");
    expect(w.returned).toHaveLength(0);
    await enter();
    expect(messages(b)).toHaveLength(1);
  });

  test("a copy made by Use again is taken out: its original stays", async () => {
    const b = await open8({ before: (d) => d.has("c1", 1) });
    await calm();
    await clicked(inChat()[0]);
    await clicked(buttonOf(dialog(), "Use again"));
    await clicked(outOf(boxed()[0]));
    expect([...b.d.world("c1").files.keys()]).toEqual(["pic1"]);
    expect(inChat()).toHaveLength(1);
  });
});

describe("T-PC-33 a model that can't read pictures (MG8)", () => {
  const on = (model: string) => ({ ...chatInfo("c1"), model });
  const blind = () => open8({ chats: [on(HELIUM)], readers: [SONNET] });

  test("the picture first or the switch first: Send is off with its line", async () => {
    const b = await blind();
    type(composer(), "look");
    expect(sendButton().disabled).toBe(false);
    await pasteFiles(pngFile());
    expect(stopText()).toBe(CANT_READ);
    expect(noteText()).toBe(WARNING);
    expect(sendButton().disabled).toBe(true);
    await enter();
    expect(went(b.s.fr)).toEqual([]);
    await push(b.s, [
      ev("c1", 1, { type: "modelChanged", before: HELIUM, model: SONNET }),
    ]);
    await calm();
    expect(stopText()).toBeUndefined();
    await enter();
    expect(messages(b)).toHaveLength(1);
  });

  test("the picture out: the text can go", async () => {
    const b = await blind();
    type(composer(), "look");
    await pasteFiles(pngFile());
    await clicked(outOf(boxed()[0]));
    expect(sendButton().disabled).toBe(false);
    await enter();
    expect(messages(b)).toHaveLength(1);
  });

  test("the daemon refuses, since another window switched: all of it stays", async () => {
    const b = await open8();
    b.s.fr.on("chat.send", () => {
      throw rpcError(-32602, "picturesUnsupported");
    });
    type(composer(), "look");
    await pasteFiles(pngFile());
    await enter();
    expect(errorText()).toBe("This chat's model can't read pictures.");
    expect(boxed()).toHaveLength(1);
    expect(composer().value).toBe("look");
  });

  test("a queued message comes back into the box with the line, and the text behind it too", async () => {
    const b = await open8({
      chats: [on(HELIUM)],
      readers: [SONNET],
      before: (d) => {
        const w = d.world("c1");
        const { picture } = d.add(w, btoa("png:q"));
        w.drafts.clear();
        w.returned.push(
          {
            queueId: "a",
            spans: [{ text: "with one", origin: "typed" }],
            pictures: [picture],
          },
          { queueId: "b", spans: [{ text: "behind it", origin: "typed" }] },
        );
      },
    });
    await calm();
    expect(composer().value).toBe("with one\nbehind it");
    expect(boxed()).toHaveLength(1);
    expect(stopText()).toBe(CANT_READ);
    expect(b.d.world("c1").returned).toEqual([]);
  });
});
