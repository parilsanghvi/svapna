// @vitest-environment jsdom
// B8: the pictures in the chat (b8-pictures-tests.md T-PC-21 to 23, 30, 41 to 43).
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatPicture } from "../generated/ChatPicture";
import { must } from "./a4-fixtures";
import {
  type B8,
  addresses,
  boxNames,
  boxed,
  buttonOf,
  calm,
  clicked,
  comeBack,
  cutOff,
  dialog,
  errorText,
  inChat,
  open8,
  pasteFiles,
  pngFile,
  pressed,
  useB8Env,
} from "./b8-fixtures";
import {
  type Deferred,
  chatInfo,
  composer,
  note,
  openChat,
  push,
  rowTexts,
  rpcError,
  settle,
  shownText,
  spans,
  stateChanged,
  type,
} from "./harness";

useB8Env();

const ASK =
  "Delete this picture? svapna removes it from this PC and sends it no more. What was already sent can't be called back.";
const HELD =
  "Another program has its file open. svapna deletes it once it can.";

async function withSent(count = 2, text = "look at these"): Promise<B8> {
  const b = await open8({ before: (d) => d.has("c1", count, text) });
  await calm();
  return b;
}

async function large(at = 0): Promise<void> {
  act(() => {
    must(inChat()[at]).focus();
  });
  await clicked(inChat()[at]);
}

describe("T-PC-41 in the chat (WI2, WI3)", () => {
  test("above the text, by name, at most 160 high and in their own shape", async () => {
    await withSent();
    const bubble = must(document.querySelector(".bubble"));
    expect(bubble.firstElementChild?.className).toBe("sent-pictures");
    expect(bubble.textContent).toBe("look at these");
    expect(inChat().map((b) => b.getAttribute("aria-label"))).toEqual([
      "Picture 1, 1920 by 1080",
      "Picture 2, 1920 by 1080",
    ]);
    for (const picture of inChat()) {
      const [width, high] = [parseFloat(picture.style.width), 160];
      expect(Math.abs(width - (1920 * high) / 1080)).toBeLessThan(1);
      const img = must(picture.querySelector("img"));
      expect(addresses.has(must(img.getAttribute("src")))).toBe(true);
    }
  });

  test.each([
    [2576, 200, 2061],
    [200, 2576, 12],
    [100, 40, 100],
  ])("%i by %i is %i wide", async (width, height, shown) => {
    await open8({
      before: (d) => {
        const [picture] = d.has("c1", 1);
        Object.assign(must(picture), { width, height });
      },
    });
    await calm();
    expect(must(inChat()[0]).style.width).toBe(`${String(shown)}px`);
  });

  test("opened while a run goes: Escape closes it, stops nothing and gives the focus back", async () => {
    const { s } = await withSent();
    await push(s, [stateChanged("c1", "running", 1)]);
    await large(1);
    const open = must(dialog());
    expect(open.querySelector("img")?.getAttribute("alt")).toBe(
      "Picture 2, 1920 by 1080",
    );
    expect(document.activeElement).toBe(buttonOf(open, "Close"));
    await pressed(open, "Escape");
    expect(dialog()).toBeNull();
    expect(s.fr.requests("chat.cancel")).toEqual([]);
    expect(document.activeElement).toBe(inChat()[1]);
  });

  test("every action is a button that the keyboard reaches", async () => {
    await withSent();
    expect(inChat().every((b) => b.tabIndex >= 0 && !b.disabled)).toBe(true);
    await large();
    const names = Array.from(must(dialog()).querySelectorAll("button"));
    expect(names.map((b) => b.textContent)).toEqual([
      "Close",
      "Use again",
      "Delete picture",
    ]);
    expect(names.every((b) => b.tabIndex >= 0)).toBe(true);
  });
});

describe("T-PC-22 deleting one picture (ST8)", () => {
  test("one question; No changes nothing", async () => {
    const { s } = await withSent();
    await large();
    await clicked(buttonOf(dialog(), "Delete picture"));
    expect(dialog()?.textContent).toContain(ASK);
    expect(document.activeElement).toBe(buttonOf(dialog(), "Keep it"));
    expect(s.fr.requests("chat.deletePicture")).toEqual([]);
    await clicked(buttonOf(dialog(), "Keep it"));
    expect(dialog()?.textContent).not.toContain(ASK);
    await clicked(buttonOf(dialog(), "Delete picture"));
    await pressed(must(dialog()), "Escape");
    expect(dialog()?.textContent).not.toContain(ASK);
    await pressed(must(dialog()), "Escape");
    expect(dialog()).toBeNull();
    expect(s.fr.requests("chat.deletePicture")).toEqual([]);
    expect(inChat()).toHaveLength(2);
  });

  test("Yes: asked for once, the line stands in its place, also after the chat is opened anew", async () => {
    const { s } = await withSent();
    await large(1);
    await clicked(buttonOf(dialog(), "Delete picture"));
    const yes = buttonOf(dialog(), "Delete picture");
    for (let i = 0; i < 2; i += 1) {
      act(() => {
        fireEvent.click(yes);
      });
    }
    await calm();
    expect(s.fr.requests("chat.deletePicture")).toEqual([
      { chatId: "c1", pictureId: "pic2" },
    ]);
    expect(dialog()).toBeNull();
    const shows = () => {
      expect(inChat()).toHaveLength(1);
      const row = must(rowTexts()[0]);
      expect(row).toContain("Picture 2, deleted");
      expect(row).toContain("look at these");
    };
    shows();
    expect(shownText()).not.toContain(HELD);
    await openChat(s, "c2");
    await openChat(s, "c1");
    await calm();
    shows();
  });

  test("refused: the reason, and the picture stays", async () => {
    const { s } = await withSent();
    s.fr.on("chat.deletePicture", () => {
      throw rpcError(-32602, "unknownPicture");
    });
    await large();
    await clicked(buttonOf(dialog(), "Delete picture"));
    await clicked(buttonOf(dialog(), "Delete picture"));
    expect(dialog()?.querySelector(".composer-error")?.textContent).not.toBe(
      "",
    );
    expect(inChat()).toHaveLength(2);
  });

  test("another window deletes the one that is open large", async () => {
    const b = await withSent();
    await large();
    b.d.tell("c1", { type: "pictureDeleted", id: "pic1", number: 1 });
    await calm();
    expect(dialog()).toBeNull();
    expect(inChat()).toHaveLength(1);
    expect(shownText()).toContain("Picture 1, deleted");
    expect(document.activeElement).not.toBe(document.body);
  });

  test("the file is held: said until it is gone", async () => {
    const { s, d } = await withSent();
    d.heldFiles.add("pic1");
    await large();
    await clicked(buttonOf(dialog(), "Delete picture"));
    await clicked(buttonOf(dialog(), "Delete picture"));
    expect(shownText()).toContain("Picture 1, deleted");
    expect(shownText()).toContain(HELD);
    d.fileGone("c1", "pic1");
    await calm();
    expect(shownText()).not.toContain(HELD);
    expect(shownText()).toContain("Picture 1, deleted");
    expect(s.store.getSnapshot().views.c1?.lastSeq).toBe(2);
  });

  test.each([
    ["while it is held says so too", true],
    ["later doesn't", false],
  ])("a window that opens %s", async (_, isHeld) => {
    await open8({
      before: (d) => {
        d.has("c1", 1);
        d.tell("c1", { type: "pictureDeleted", id: "pic1", number: 1 });
        if (isHeld) {
          d.heldFiles.add("pic1");
        }
      },
    });
    await calm();
    expect(shownText()).toContain("Picture 1, deleted");
    expect(shownText().includes(HELD)).toBe(isHeld);
  });
});

test("T-PC-21 the chat goes while its picture is open large", async () => {
  const { s } = await withSent();
  await large();
  await push(s, [note("chat.deleted", { chatId: "c1" })]);
  await calm();
  expect(inChat()).toHaveLength(0);
  expect(dialog()?.querySelector("img") ?? null).toBeNull();
});

test("T-PC-23 one that can't be read says so, and the others show (ST9)", async () => {
  const { s } = await open8({
    before: (d) => {
      d.has("c1", 3);
      d.unreadable.add(2);
    },
  });
  await calm();
  expect(inChat()).toHaveLength(2);
  expect(rowTexts()[0]).toContain("Picture 2 can't be read");
  type(composer(), "go on");
  expect(s.store.getSnapshot().composerErrors.c1).toBeUndefined();
});

describe("T-PC-30 use again (MG5)", () => {
  async function again(at = 0): Promise<void> {
    await large(at);
    await clicked(buttonOf(dialog(), "Use again"));
    await calm();
  }

  test("a copy with its own id and number, equal byte for byte", async () => {
    const { s, d } = await withSent();
    await again(1);
    expect(dialog()).toBeNull();
    expect(boxNames()).toEqual(["Picture 3, 1920 by 1080"]);
    expect(document.activeElement).toBe(composer());
    const { files } = d.world("c1");
    expect(files.get("pic2")).toBeDefined();
    const [copy] = s.store.draft("c1").getPictures();
    expect(copy?.picture?.id).not.toBe("pic2");
    expect(copy?.picture?.sha256).toBe(files.get("pic2")?.picture.sha256);
    expect(s.fr.requests("chat.send")).toEqual([]);
  });

  test("a JPEG's copy is equal byte for byte too", async () => {
    const b = await open8({
      before: (d) => {
        const w = d.world("c1");
        const { picture } = d.add(w, btoa("jpg:photo"), false);
        w.drafts.clear();
        d.say("c1", spans(["look", "typed"]), [picture]);
      },
    });
    await calm();
    await again();
    const [copy] = b.s.store.draft("c1").getPictures();
    const original = b.d.world("c1").files.get("pic1");
    expect(copy?.picture?.sha256).toBe(original?.picture.sha256);
  });

  test("the box has five: IN2's line", async () => {
    await withSent();
    await pasteFiles(...["a", "b", "c", "d", "e"].map(pngFile));
    await again();
    expect(boxed()).toHaveLength(5);
    expect(errorText()).toContain("A message takes at most 5 pictures");
  });

  test("another window deletes the original meanwhile", async () => {
    const { s, d } = await withSent();
    d.before = (method) => {
      if (method === "chat.picture") {
        d.world("c1").files.delete("pic1");
      }
    };
    await again();
    expect(boxed()).toHaveLength(0);
    expect(errorText()).toBeDefined();
    expect(s.fr.requests("chat.addPicture")).toEqual([]);
  });

  test("deleted or damaged ones don't offer it", async () => {
    await open8({
      before: (d) => {
        d.has("c1", 2);
        d.tell("c1", { type: "pictureDeleted", id: "pic1", number: 1 });
        d.unreadable.add(2);
      },
    });
    await calm();
    expect(inChat()).toHaveLength(0);
    expect(document.querySelectorAll(".sent-pictures button")).toHaveLength(0);
  });
});

describe("T-PC-42 200 pictures (WI4, WI5)", () => {
  const many = (d: B8["d"]): void => {
    for (let i = 0; i < 200; i += 1) {
      d.has("c1", 1, `message ${String(i)}`);
    }
  };

  test("only those near the view are asked for, one at a time", async () => {
    const { s } = await open8({ before: many });
    await calm();
    await calm();
    const asked = s.fr.requests("chat.picture");
    expect(asked.length).toBeGreaterThan(0);
    expect(asked.length).toBeLessThan(60);
    expect(asked.length).toBe(new Set(asked.map((p) => p.pictureId)).size);
  });

  test("left and opened again ten times: every address is given back", async () => {
    const { s } = await open8({ before: many });
    const counts: number[] = [];
    for (let i = 0; i < 10; i += 1) {
      await calm();
      await calm();
      counts.push(addresses.size);
      await openChat(s, "c2");
      expect(addresses.size).toBe(0);
      await openChat(s, "c1");
    }
    expect(Math.max(...counts)).toBeLessThan(60);
    expect(counts.at(-1)).toBeLessThanOrEqual(must(counts[1]));
  });

  test("left before they came: none is made", async () => {
    let held: Deferred<unknown> | null = null;
    const { s } = await open8({
      before: many,
      configure: (fr) => {
        held = fr.hold("chat.picture");
      },
    });
    await openChat(s, "c2");
    (held as Deferred<unknown> | null)?.resolve({
      type: "image/png",
      data: btoa("png:late"),
    });
    await calm();
    expect(addresses.size).toBe(0);
    expect(s.fr.requests("chat.picture")).toHaveLength(1);
  });

  test("not connected: shown ones stay, the others come with the connection", async () => {
    const b = await open8({ before: (d) => d.has("c1", 2) });
    await cutOff(b);
    await calm();
    const shown = addresses.size;
    await comeBack(b);
    await calm();
    expect(shown).toBeLessThanOrEqual(2);
    expect(inChat().every((p) => p.querySelector("img") !== null)).toBe(true);
    expect(shownText()).not.toContain("can't be read");
  });
});

describe("T-PC-43 no picture from an address (WI5)", () => {
  const DATA = `data:image/png;base64,${btoa("png:x")}`;
  const sources = (own: string): string[] => [
    "https://evil.example/x.png",
    own,
    DATA,
  ];

  test("an answer, a tool's output and a pasted text", async () => {
    const { s, d } = await withSent(1);
    const shown = must([...addresses.keys()][0]);
    const own = must(inChat()[0]?.querySelector("img"));
    const text = sources(shown)
      .map((of, i) => `![words${String(i)}](${of}) <img src="${of}" alt="tag">`)
      .concat("[a link](https://evil.example/y.png)")
      .join("\n\n");
    const events: ChatEvent[] = [
      { type: "messageStarted", messageId: "m1", role: "model" },
      { type: "textDelta", messageId: "m1", partIndex: 0, text },
      { type: "partEnd", messageId: "m1", partIndex: 0 },
      {
        type: "toolCall",
        messageId: "m1",
        partIndex: 1,
        callId: "k1",
        name: "read_file",
        args: { path: text },
      },
      { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
      {
        type: "toolResult",
        callId: "k1",
        name: "read_file",
        outcome: "ok",
        display: text,
      },
      {
        type: "userMessage",
        messageId: "u9",
        spans: [{ text, origin: "pasted" }],
      },
    ];
    for (const event of events) {
      d.tell("c1", event);
    }
    await calm();
    expect([...document.querySelectorAll("img")]).toEqual([own]);
    for (const i of [0, 1, 2]) {
      expect(shownText()).toContain(`words${String(i)}`);
    }
    const loads =
      "[src], [srcset], [poster], [background], [data], [style*=url]";
    expect([...document.querySelectorAll(loads)]).toEqual([own]);
    expect(
      document.querySelectorAll("iframe, object, embed, video, audio, link"),
    ).toHaveLength(0);
    expect(s.fr.commands("open_url")).toEqual([]);
  });
});

test("WI3: the title and Copy take the text alone (OR4)", async () => {
  const pictures: ChatPicture[] = [];
  await open8({
    chats: [{ ...chatInfo("c1"), title: "look at these" }],
    before: (d) => {
      pictures.push(...d.has("c1", 2, "look at these"));
    },
  });
  await calm();
  await settle();
  const row = must(document.querySelector(".chat-row"));
  expect(row.textContent).not.toMatch(/picture/i);
  expect(must(document.querySelector(".bubble")).textContent).toBe(
    "look at these",
  );
});
