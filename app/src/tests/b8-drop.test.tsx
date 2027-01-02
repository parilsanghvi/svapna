// @vitest-environment jsdom
// B8: pictures dropped on the window or picked in the dialog (b8-pictures-tests.md T-PC-02, 04).
import { act, screen } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import type { BatchItem } from "../relay/types";
import { must } from "./a4-fixtures";
import { useScrolls } from "./b2-fixtures";
import {
  type B8,
  boxed,
  calm,
  clicked,
  dialog,
  errorText,
  inChat,
  open8,
  pressed,
  useB8Env,
} from "./b8-fixtures";
import {
  chatInfo,
  composer,
  conn,
  openChat,
  push,
  rpcError,
  settle,
  setup,
  shownText,
  spans,
  type,
} from "./harness";

useB8Env();
useScrolls();

const WITH_PICTURES = "Drop a folder to start a chat, or pictures to add them";
const FOLDER_ONLY = "Drop a folder to start a chat";
const NOT_ONE = "Drop one folder to start a chat in it.";

const drag = (over: boolean): BatchItem => ({ kind: "folderDrag", over });
const pictures = (count: number, token = 7): BatchItem => ({
  kind: "picturesDropped",
  set: { token, count },
});
const layer = (): string | undefined =>
  document.querySelector(".drop-layer")?.textContent;
const added = ({ s }: B8): unknown[] =>
  s.fr.commands("add_dropped_picture").map((c) => c.params);

async function drop({ s }: B8, count: number): Promise<void> {
  await push(s, [drag(true)]);
  await push(s, [drag(false), pictures(count)]);
  await calm();
}

async function pick(): Promise<void> {
  act(() => {
    window.dispatchEvent(
      new KeyboardEvent("keydown", { key: "k", ctrlKey: true, bubbles: true }),
    );
  });
  await settle();
  const rows = Array.from(document.querySelectorAll('[role="option"]'));
  await clicked(rows.find((r) => r.textContent.startsWith("Add a picture")));
}

describe("T-PC-02 the dialog and the drop (IN1, IN3)", () => {
  test.each([1, 3])("%i dropped on an open chat", async (count) => {
    const b = await open8();
    type(composer(), "half");
    await push(b.s, [drag(true)]);
    expect(layer()).toBe(WITH_PICTURES);
    await push(b.s, [drag(false), pictures(count)]);
    await calm();
    expect(layer()).toBeUndefined();
    expect(boxed()).toHaveLength(count);
    expect(added(b)).toEqual(
      Array.from({ length: count }, (_, index) => ({
        token: 7,
        index,
        chatId: "c1",
      })),
    );
    expect(b.s.fr.requests("chat.addPicture")).toEqual([]);
    expect(b.s.fr.requests("chat.create")).toEqual([]);
    expect(b.s.store.draft("c1").spans()).toEqual(spans(["half", "typed"]));
    expect(document.activeElement).toBe(composer());
  });

  test("the command and two files; cancelled, nothing", async () => {
    const b = await open8();
    b.s.fr.picked = { token: 9, count: 2 };
    await pick();
    expect(boxed()).toHaveLength(2);
    expect(added(b)).toMatchObject([{ token: 9 }, { token: 9 }]);
    b.s.fr.picked = null;
    await pick();
    expect(b.s.fr.commands("pick_pictures")).toHaveLength(2);
    expect(boxed()).toHaveLength(2);
    expect(errorText()).toBeUndefined();
    expect(document.querySelector("main .notice")).toBeNull();
  });

  test("a folder still starts a chat, and a mix only brings DR2's line", async () => {
    const b = await open8();
    await push(b.s, [{ kind: "folderDropped", path: null, slow: false }]);
    expect(shownText()).toContain(NOT_ONE);
    expect(b.s.fr.requests("chat.create")).toEqual([]);
    await push(b.s, [{ kind: "folderDropped", path: "C:\\x", slow: false }]);
    expect(b.s.fr.requests("chat.create")).toEqual([{ folder: "C:\\x" }]);
    expect(boxed()).toHaveLength(0);
  });

  test("a shortcut and a text file each give a line and no picture", async () => {
    const b = await open8();
    b.s.fr.addsDropped = () => Promise.reject(rpcError(-32602, "notAPicture"));
    await drop(b, 2);
    expect(boxed()).toHaveLength(0);
    expect(errorText()).toBe("svapna takes PNG and JPEG pictures only.");
  });

  test("seven: five are asked for, and a line names the rest", async () => {
    const b = await open8();
    await drop(b, 7);
    expect(boxed()).toHaveLength(5);
    expect(added(b)).toHaveLength(5);
    expect(errorText()).toContain("2 pictures weren't added");
  });

  const readOnly = {
    ...chatInfo("c1"),
    folderGone: true,
  } as ChatInfo;
  const places: [string, () => Promise<B8>][] = [
    [
      "on the Memory page",
      async () => {
        const b = await open8();
        act(() => {
          b.s.store.openMemory({ kind: "user" });
        });
        await settle();
        return b;
      },
    ],
    [
      "without an open chat",
      async () => {
        const b = await open8();
        const s = await setup((fr) => {
          fr.chats = [chatInfo("c1")];
        });
        return { s, d: b.d };
      },
    ],
  ];

  test.each(places)("%s nothing is taken (B1's text)", async (_, ready) => {
    const b = await ready();
    await push(b.s, [drag(true)]);
    const texts = Array.from(document.querySelectorAll(".drop-layer"));
    expect(texts.map((t) => t.textContent)).toEqual([FOLDER_ONLY]);
    await push(b.s, [drag(false), pictures(1)]);
    await calm();
    expect(added(b)).toEqual([]);
    expect(boxed()).toHaveLength(0);
    expect(shownText()).toContain(NOT_ONE);
  });

  test("on a chat that can only be read", async () => {
    const b = await open8({ chats: [readOnly] });
    act(() => {
      b.s.store.isReadOnly = () => true;
    });
    await push(b.s, [drag(true)]);
    expect(layer()).toBe(FOLDER_ONLY);
    await push(b.s, [drag(false), pictures(1)]);
    await calm();
    expect(added(b)).toEqual([]);
  });

  test("while a dialog is open: no layer, and nothing is taken", async () => {
    const b = await open8({ before: (d) => d.has("c1", 1) });
    await calm();
    await clicked(inChat()[0]);
    expect(dialog()).not.toBeNull();
    await drop(b, 1);
    expect(layer()).toBeUndefined();
    expect(added(b)).toEqual([]);
    await pressed(must(dialog()), "Escape");
    expect(boxed()).toHaveLength(0);
  });

  test("not connected: nothing is taken", async () => {
    const b = await open8();
    await push(b.s, [conn("reconnecting")]);
    await push(b.s, [drag(true)]);
    expect(layer()).toBeUndefined();
    await push(b.s, [drag(false), pictures(1)]);
    await calm();
    expect(added(b)).toEqual([]);
  });

  test("dropped here, then another chat is opened: they go to the first one's box", async () => {
    const b = await open8();
    await push(b.s, [pictures(2)]);
    await openChat(b.s, "c2");
    await calm();
    expect(boxed()).toHaveLength(0);
    expect(added(b)).toMatchObject([{ chatId: "c1" }, { chatId: "c1" }]);
    await openChat(b.s, "c1");
    expect(boxed()).toHaveLength(2);
  });

  test("a chat deleted meanwhile keeps nothing and shows nothing", async () => {
    const b = await open8();
    b.s.fr.addsDropped = () =>
      Promise.resolve().then(() => {
        throw rpcError(-32001, undefined);
      });
    await push(b.s, [
      pictures(1),
      {
        kind: "notification",
        method: "chat.deleted",
        params: { chatId: "c1" },
      },
    ]);
    await calm();
    expect(boxed()).toHaveLength(0);
    expect(b.s.store.draft("c1").getPictures()).toEqual([]);
    expect(screen.queryByText(/picture/i)).toBeNull();
  });
});
