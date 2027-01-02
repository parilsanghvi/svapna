// @vitest-environment jsdom
// B8: the pictures in the message box (b8-pictures-tests.md T-PC-01, 04, 12, 16, 40).
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import { must } from "./a4-fixtures";
import {
  type B8,
  NEEDS_WORDS,
  WARNING,
  boxNames,
  boxNumbers,
  boxed,
  calm,
  clicked,
  enter,
  errorText,
  inChat,
  jpgFile,
  noteText,
  readingText,
  open8,
  outOf,
  pasteClip,
  pasteFiles,
  pngFile,
  pressed,
  sendButton,
  stopText,
  useB8Env,
  went,
} from "./b8-fixtures";
import {
  backspace,
  chatInfo,
  composer,
  edit,
  openChat,
  paste,
  push,
  rpcError,
  settle,
  shownText,
  spans,
  stateChanged,
  type,
} from "./harness";

useB8Env();

const PICTURE = "<img src='https://shop.example/x.png'>";
const LONG = "a line\n".repeat(40);

describe("T-PC-01 what a paste brings (IN1)", () => {
  test.each([
    ["a screenshot", { files: [pngFile()] }, 1],
    ["a browser's picture", { html: PICTURE, files: [pngFile()] }, 1],
    ["Word's", { text: " ", html: PICTURE, files: [pngFile()] }, 1],
    ["only line breaks", { text: "\r\n\n", files: [pngFile()] }, 1],
    ["a file from Explorer", { files: [pngFile()] }, 1],
    ["two files", { files: [pngFile(), jpgFile()] }, 2],
  ])("%s: a picture", async (_, clip, count) => {
    const { s } = await open8();
    type(composer(), "half a sen");
    expect(pasteClip(clip)).toBe(false);
    await calm();
    expect(boxed()).toHaveLength(count);
    expect(s.store.draft("c1").spans()).toEqual(spans(["half a sen", "typed"]));
  });

  test.each([
    ["cells from Excel", { text: "1\t2", html: "<td>1", files: [pngFile()] }],
    ["plain text", { text: "words" }],
  ])("%s: text, as today", async (_, clip) => {
    const { s } = await open8();
    type(composer(), "half ");
    expect(pasteClip(clip)).toBe(true);
    edit(composer(), clip.text, "insertFromPaste");
    await calm();
    expect(boxed()).toHaveLength(0);
    expect(s.fr.requests("chat.addPicture")).toEqual([]);
    expect(s.store.draft("c1").spans()).toEqual(
      spans(["half ", "typed"], [clip.text, "pasted"]),
    );
  });

  test("a long text with a picture folds as today", async () => {
    await open8();
    expect(pasteClip({ text: LONG, files: [pngFile()] })).toBe(false);
    await calm();
    expect(boxed()).toHaveLength(0);
    expect(composer().value).not.toBe("");
  });
});

describe("T-PC-04 some good, some bad, and one too many (IN2)", () => {
  test("three good files and a PDF", async () => {
    await open8();
    const pdf = new File(["%PDF"], "x.png", { type: "image/png" });
    await pasteFiles(pngFile("a"), pdf, pngFile("b"), pngFile("c"));
    expect(boxed()).toHaveLength(3);
    expect(errorText()).toBe("svapna takes PNG and JPEG pictures only.");
  });

  test("seven good ones: five and a line about two", async () => {
    await open8();
    await pasteFiles(...["a", "b", "c", "d", "e", "f", "g"].map(pngFile));
    expect(boxed()).toHaveLength(5);
    expect(errorText()).toBe(
      "A message takes at most 5 pictures, so 2 pictures weren't added.",
    );
  });

  test("seven with two bad ones: the good ones fill the box", async () => {
    await open8();
    const bad = () => new File(["GIF8"], "x.gif");
    const good = ["a", "b", "c", "d", "e"].map(pngFile);
    await pasteFiles(bad(), bad(), ...good);
    expect(boxed()).toHaveLength(5);
    expect(errorText()).toBe("svapna takes PNG and JPEG pictures only.");
  });

  test("four in the box and two more", async () => {
    const { s } = await open8();
    await pasteFiles(...["a", "b", "c", "d"].map(pngFile));
    expect(errorText()).toBeUndefined();
    await pasteFiles(pngFile("e"), pngFile("f"));
    expect(boxed()).toHaveLength(5);
    expect(errorText()).toContain("1 picture wasn't added");
    expect(s.fr.requests("chat.addPicture")).toHaveLength(5);
  });

  test("a file over 10 MB is refused unread", async () => {
    const { s } = await open8();
    const size = 10 * 1024 * 1024 + 1;
    await pasteFiles(new File([new Uint8Array(size)], "big.png"));
    expect(boxed()).toHaveLength(0);
    expect(errorText()).toBe("That picture's file is over 10 MB.");
    expect(s.fr.requests("chat.addPicture")).toEqual([]);
  });

  test.each([
    ["pictureTooManyPixels", /too many pixels/],
    ["pictureStaysTooLarge", /stays too large/],
    ["pictureTooSlow", /too long to read/],
    ["picturesOff", /until it starts anew/],
    ["picturesFull", /holds as many pictures as it can/],
  ])("the daemon's %s is said in words", async (reason, words) => {
    const { s } = await open8();
    s.fr.on("chat.addPicture", () => {
      throw rpcError(-32602, reason);
    });
    type(composer(), "text");
    await pasteFiles(pngFile());
    expect(errorText()).toMatch(words);
    expect(errorText()).not.toContain(reason);
    expect(boxed()).toHaveLength(0);
    expect(composer().value).toBe("text");
  });
});

test("T-PC-12 no file name, and the number in the box is the one in the chat (IN8)", async () => {
  const { s, d } = await open8();
  const named = (name: string) =>
    new File([`png:${name.length.toString()}`], `${name} LEAK-1.png`);
  await pasteFiles(named("my diagnosis"));
  await clicked(outOf(boxed()[0]));
  expect(d.world("c1").files.size).toBe(0);
  await pasteFiles(named("one"), named("second"));
  expect(boxNames()).toEqual([
    "Picture 2, 1920 by 1080",
    "Picture 3, 1920 by 1080",
  ]);
  const numbers = boxNumbers();
  type(composer(), "look");
  await enter();
  const [sent] = s.fr.requests("chat.send");
  const files = d.world("c1").files;
  const sentNumbers = (sent?.pictures as string[]).map((id) =>
    String(files.get(id)?.picture.number),
  );
  expect(sentNumbers).toEqual(numbers);
  expect(inChat().map((b) => b.getAttribute("aria-label"))).toEqual([
    "Picture 2, 1920 by 1080",
    "Picture 3, 1920 by 1080",
  ]);
  expect(document.documentElement.outerHTML).not.toContain("LEAK-1");
  expect(JSON.stringify(s.fr.calls)).not.toContain("LEAK-1");
});

describe("T-PC-16 a picture needs words (ST4, WI8)", () => {
  const withPicture = async (o?: Parameters<typeof open8>[0]): Promise<B8> => {
    const b = await open8(o);
    await pasteFiles(pngFile());
    return b;
  };

  test.each([
    ["nothing", ""],
    ["spaces and line breaks", "  \n \n"],
  ])("a picture with %s", async (_, words) => {
    const { s } = await withPicture();
    if (words !== "") {
      type(composer(), words);
    }
    expect(sendButton().disabled).toBe(true);
    expect(stopText()).toBe(NEEDS_WORDS);
    await enter();
    expect(went(s.fr)).toEqual([]);
    expect(boxed()).toHaveLength(1);
  });

  test("a folded pasted part alone is enough", async () => {
    const { s } = await withPicture();
    paste(composer(), LONG);
    await settle();
    expect(stopText()).toBeUndefined();
    await clicked(sendButton());
    expect(s.fr.requests("chat.send")).toMatchObject([
      { message: spans([LONG, "pasted"]), pictures: ["pic1"] },
    ]);
  });

  test("Enter in a chat that waits for Enter resumes nothing", async () => {
    const { s } = await open8({
      chats: [chatInfo("c1", "stopped")],
      before: (d) => {
        d.has("c1", 0);
        d.tell("c1", { type: "taskState", taskId: "t1", state: "running" });
        d.tell("c1", {
          type: "error",
          kind: "interruptedByRestart",
          message: "x",
        });
        d.tell("c1", {
          type: "taskState",
          taskId: "t1",
          state: "stopped",
          reason: "interruptedByRestart",
        });
      },
    });
    expect(composer().placeholder).toBe("Press Enter to resume");
    await pasteFiles(pngFile());
    expect(sendButton().disabled).toBe(true);
    await enter();
    await clicked(sendButton());
    expect(s.fr.requests("chat.resume")).toEqual([]);
    expect(went(s.fr)).toEqual([]);
    await clicked(outOf(boxed()[0]));
    await enter();
    expect(s.fr.requests("chat.resume")).toHaveLength(1);
  });

  test("Up: nothing with a picture, and the last text without its pictures in an empty box", async () => {
    await open8({ before: (d) => d.has("c1", 2, "the last words") });
    await pasteFiles(pngFile());
    await pressed(composer(), "ArrowUp");
    expect(composer().value).toBe("");
    await clicked(outOf(boxed()[0]));
    await pressed(composer(), "ArrowUp");
    expect(composer().value).toBe("the last words");
    expect(boxed()).toHaveLength(0);
  });

  test.each(["/remember the blue one", "/settings", "/search blue"])(
    "%s doesn't run",
    async (command) => {
      const { s } = await withPicture();
      const before = s.fr.calls.length;
      type(composer(), command);
      await enter();
      await enter();
      const methods = s.fr.calls.slice(before).map((c) => c.method ?? c.cmd);
      expect(methods.filter((m) => m !== "ack_events")).toEqual([]);
      expect(shownText()).toContain("svapna's own commands take no pictures.");
      expect(composer().value.trim()).toBe(command);
      expect(boxed()).toHaveLength(1);
      expect(s.store.getSnapshot().mainView.kind).toBe("chat");
    },
  );

  test("a path is sent as text", async () => {
    const { s } = await withPicture();
    type(composer(), "/src/main.rs looks wrong");
    await enter();
    expect(s.fr.requests("chat.send")).toMatchObject([
      {
        message: spans(["/src/main.rs looks wrong", "typed"]),
        pictures: ["pic1"],
      },
    ]);
  });
});

describe("T-PC-40 the box (WI1, WI3, WI7, SE1)", () => {
  test("three while the daemon is slow: nothing goes, now or later", async () => {
    const { s, d } = await open8();
    const held = s.fr.hold("chat.addPicture");
    type(composer(), "look at these");
    await pasteFiles(pngFile("a"), pngFile("b"), pngFile("c"));
    expect(boxNames()).toEqual(Array(3).fill("Reading a picture"));
    expect(boxNumbers()).toEqual([undefined, undefined, undefined]);
    for (const li of boxed()) {
      expect(li.getAttribute("aria-busy")).toBe("true");
      expect(outOf(li).getAttribute("aria-label")).toBe("Take the picture out");
    }
    expect(s.fr.requests("chat.addPicture")).toHaveLength(1);
    expect(sendButton().disabled).toBe(true);
    expect(readingText()).toBe("Reading a picture.");
    expect(noteText()).toBe(WARNING);
    await enter();
    held.resolve(d.add(d.world("c1"), btoa("png:a")));
    await calm();
    expect(boxNames()).toEqual(
      [1, 2, 3].map((n) => `Picture ${String(n)}, 1920 by 1080`),
    );
    expect(went(s.fr)).toEqual([]);
    expect(sendButton().disabled).toBe(false);
    expect(readingText()).toBeUndefined();
    await enter();
    expect(went(s.fr)).toHaveLength(1);
    expect(boxed()).toHaveLength(0);
    expect(composer().value).toBe("");
  });

  test("one is in and one is still read: neither goes without the other", async () => {
    const { s, d } = await open8();
    type(composer(), "look at both");
    await pasteFiles(pngFile("a"));
    const held = s.fr.hold("chat.addPicture");
    await pasteFiles(pngFile("b"));
    expect(boxNumbers()).toEqual(["1", undefined]);
    await enter();
    await clicked(sendButton());
    expect(went(s.fr)).toEqual([]);
    held.resolve(d.add(d.world("c1"), btoa("png:b")));
    await calm();
    expect(went(s.fr)).toEqual([]);
    await enter();
    expect(went(s.fr)).toMatchObject([{ pictures: [{}, {}] }]);
  });

  test("one taken out while it is read stays out and is dropped", async () => {
    const { s, d } = await open8();
    const held = s.fr.hold("chat.addPicture");
    await pasteFiles(pngFile("a"), pngFile("b"));
    await clicked(outOf(boxed()[0]));
    held.resolve(d.add(d.world("c1"), btoa("png:a")));
    await calm();
    expect(boxNumbers()).toEqual(["2"]);
    expect([...d.world("c1").files.keys()]).toHaveLength(1);
  });

  test("taken out by mouse and by Backspace; the text's own Backspace takes none", async () => {
    const { d } = await open8();
    await pasteFiles(pngFile("a"), pngFile("b"), pngFile("c"));
    await clicked(outOf(boxed()[1]));
    expect(boxNumbers()).toEqual(["1", "3"]);
    expect(document.activeElement).toBe(boxed()[1]);
    await pressed(must(boxed()[1]), "Backspace");
    expect(boxNumbers()).toEqual(["1"]);
    expect(document.activeElement).toBe(boxed()[0]);
    expect(d.world("c1").files.size).toBe(1);
    type(composer(), "a");
    backspace(composer());
    backspace(composer());
    await pressed(composer(), "Backspace");
    expect(boxNumbers()).toEqual(["1"]);
    await pressed(must(boxed()[0]), "Delete");
    expect(boxed()).toHaveLength(0);
    expect(document.activeElement).toBe(composer());
  });

  test("SE1's words stand there while a picture is in the box, and only then", async () => {
    await open8();
    expect(shownText()).not.toContain(WARNING);
    type(composer(), "text");
    await pasteFiles(pngFile());
    expect(noteText()).toBe(WARNING);
    const said = composer().getAttribute("aria-describedby") ?? "";
    expect(document.getElementById(said)?.textContent).toContain(WARNING);
    await clicked(outOf(boxed()[0]));
    expect(shownText()).not.toContain(WARNING);
    await pasteFiles(pngFile());
    await enter();
    expect(shownText()).not.toContain(WARNING);
  });

  test("another chat and back: each box keeps its own", async () => {
    const { s } = await open8();
    type(composer(), "for one");
    await pasteFiles(pngFile("a"));
    await openChat(s, "c2");
    expect(boxed()).toHaveLength(0);
    await pasteFiles(pngFile("b"), pngFile("c"));
    await openChat(s, "c1");
    expect(boxed()).toHaveLength(1);
    expect(composer().value).toBe("for one");
    await enter();
    expect(s.fr.requests("chat.send")).toMatchObject([
      { chatId: "c1", pictures: ["pic1"] },
    ]);
    await openChat(s, "c2");
    expect(boxed()).toHaveLength(2);
  });

  test.each([
    ["the daemon refuses", rpcError(-32602, "picturesFull")],
    ["an error inside", rpcError(-32603)],
  ])("a send fails, %s: all of it stays (WI7)", async (_, error) => {
    const { s, d } = await open8();
    type(composer(), "look");
    await pasteFiles(pngFile("a"), jpgFile("b"));
    const names = boxNames();
    const fails = s.fr.hold("chat.send");
    act(() => {
      fireEvent.click(sendButton());
    });
    fails.reject(error);
    await calm();
    expect(errorText()).toBeDefined();
    expect(composer().value).toBe("look");
    expect(boxNames()).toEqual(names);
    expect(d.world("c1").files.size).toBe(2);
    await enter();
    expect(s.fr.requests("chat.send")).toHaveLength(2);
    expect(boxed()).toHaveLength(0);
  });

  test("while a task runs it goes to the queue, with the count in its line", async () => {
    const { s } = await open8();
    await push(s, [stateChanged("c1", "running", 0)]);
    type(composer(), "and this");
    await pasteFiles(pngFile("a"), pngFile("b"));
    await enter();
    expect(s.fr.requests("chat.queue")).toMatchObject([
      { pictures: ["pic1", "pic2"] },
    ]);
    expect(document.querySelector(".queued")?.textContent).toContain(
      "2 pictures",
    );
    expect(boxed()).toHaveLength(0);
  });

  test("a message without a picture is sent as before (PN4)", async () => {
    const { s } = await open8();
    type(composer(), "hi");
    await enter();
    expect(s.fr.requests("chat.send")).toEqual([
      { chatId: "c1", message: spans(["hi", "typed"]) },
    ]);
  });
});
