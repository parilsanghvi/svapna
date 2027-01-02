// @vitest-environment jsdom
/// <reference types="vite/client" />
// A4 reaching Auto, the notice and the mode indicator (a4-auto-app-tests.md T-A4-01 to 21, 58 to 64; the bumped-version row of T-A4-05 is in a4-bump.test.tsx).
import { act, fireEvent, render } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatMode } from "../generated/ChatMode";
import type { HelloResult } from "../generated/HelloResult";
import { AUTO_NOTICE, MODE_LABEL, degradedCopy } from "../model/copy";
import { AppStore } from "../model/store";
import { App } from "../ui/App";
import {
  CONNECTED,
  I2,
  I2_ORDER,
  V,
  a4Info,
  clear,
  click,
  closeMenu,
  degradedNote,
  ind,
  indText,
  key,
  modeItems,
  modes,
  must,
  neutral,
  noticeButton,
  noticeStatus,
  notice,
  noticeText,
  nothingSent,
  paa,
  pickMode,
  sent,
  stab,
  track,
  unescaped,
  useA4Env,
  win,
} from "./a4-fixtures";
import {
  FakeRelay,
  type Setup,
  composer,
  connectedStatus,
  conn,
  disconnected,
  ev,
  note,
  openChat,
  push,
  rpcError,
  settle,
  stateChanged,
} from "./harness";

useA4Env();

async function mc(
  s: Setup,
  chatId: string,
  seq: number,
  mode: ChatMode,
): Promise<void> {
  await push(s, [ev(chatId, seq, { type: "modeChanged", mode })]);
}

const SHOWN: Record<ChatMode, string> = {
  ask: "Ask",
  acceptEdits: "Accept edits",
  auto: "Auto",
  plan: "Plan",
};

// The daemon's list from now on: `chatId` as `patch` says, every other chat as it was.
function listed(s: Setup, chatId: string, patch: Partial<ChatInfo>): void {
  s.fr.chats = s.fr.chats.map((c) =>
    c.chatId === chatId ? { ...c, ...patch } : c,
  );
}

function lists(s: Setup): number {
  return sent(s.fr, "chat.list").length;
}

// RELOAD: a state change of a chat this window doesn't know makes it send one chat.list (C21).
async function reload(s: Setup): Promise<void> {
  const before = lists(s);
  const id = `z${String(before)}`;
  s.fr.chats = [...s.fr.chats, a4Info(id, { lastSeq: 1 })];
  await push(s, [stateChanged(id, "idle", 1)]);
  expect(lists(s)).toBe(before + 1);
}

// TURN: one answer's records at `seq` to `seq + 2`, with the state changes that go with them.
async function turn(s: Setup, chatId: string, seq: number): Promise<void> {
  const taskId = `t${String(seq)}`;
  await push(s, [
    ev(chatId, seq, {
      type: "userMessage",
      messageId: `u${String(seq)}`,
      spans: [{ text: "go on", origin: "typed" }],
    }),
    ev(chatId, seq + 1, { type: "taskState", taskId, state: "running" }),
    stateChanged(chatId, "running", seq + 1),
  ]);
  await push(s, [
    ev(chatId, seq + 2, { type: "taskState", taskId, state: "waiting" }),
    stateChanged(chatId, "idle", seq + 2),
  ]);
}

// `chatId`, listed as Ask at 0, set to `mode` and then answered three times: its last record is 10, as the daemon's list now says.
async function setAndAnswered(
  chatId: "c1" | "c4",
  mode: "acceptEdits" | "auto",
): Promise<Setup> {
  const s = await win({ chats: [a4Info(chatId, { mode: "ask" })] });
  await mc(s, chatId, 1, "acceptEdits");
  if (mode === "auto") {
    await mc(s, chatId, 2, "auto");
  }
  const first = mode === "auto" ? 3 : 2;
  for (const seq of [first, first + 3, first + 6]) {
    await turn(s, chatId, seq);
    expect(indText()).toBe(SHOWN[mode]);
  }
  listed(s, chatId, { mode, lastSeq: first + 8 });
  return s;
}

// Four records of a chat in Ask, so its list entry stands at 4.
const FOUR: ChatEvent[] = [
  {
    type: "userMessage",
    messageId: "u1",
    spans: [{ text: "hi", origin: "typed" }],
  },
  { type: "taskState", taskId: "t1", state: "running" },
  { type: "harnessNote", taskId: "t1", text: "a note" },
  { type: "taskState", taskId: "t1", state: "waiting" },
];

async function reconnect(s: Setup): Promise<void> {
  const before = lists(s);
  await push(s, [conn("reconnecting")]);
  await push(s, [CONNECTED]);
  expect(lists(s)).toBeGreaterThan(before);
}

function chatRow(chatId: string): Element | null {
  return document.querySelector(`.chat-item[data-chat="${chatId}"]`);
}

function lastMode(s: Setup): unknown {
  return modes(s.fr).at(-1);
}

// A raw-file read for the static rows; vitest's ?raw imports cover app/src only.
async function readRepo(rel: string): Promise<string> {
  const fs = (await import(/* @vite-ignore */ "node:" + "fs")) as {
    readFileSync: (path: URL, encoding: "utf8") => string;
  };
  // A plain string, since Vite rewrites a template literal inside new URL(…, import.meta.url).
  const path = "../../../" + rel;
  return fs.readFileSync(new URL(path, import.meta.url), "utf8");
}

async function sha256(text: string): Promise<string> {
  const crypto = (await import(/* @vite-ignore */ "node:" + "crypto")) as {
    createHash: (alg: string) => {
      update: (t: string, enc: "utf8") => { digest: (f: "hex") => string };
    };
  };
  return crypto.createHash("sha256").update(text, "utf8").digest("hex");
}

async function rustSources(dir: string): Promise<string[]> {
  const fs = (await import(/* @vite-ignore */ "node:" + "fs")) as {
    readdirSync: (path: URL, o: { recursive: true }) => string[];
  };
  const path = "../../../" + dir;
  return fs
    .readdirSync(new URL(path, import.meta.url), { recursive: true })
    .filter((f) => f.endsWith(".rs"))
    .map((f) => `${dir}/${f.replaceAll("\\", "/")}`);
}

const CLAIMS_MEASURED =
  /\b(svapna|we|it|the judge)\s+(has\s+|was\s+)?measured\b/i;

// N4: the recorded SHA-256 of AUTO_NOTICE for each notice version; a change to the text records a new hash here, and the PR says whether it is material (bump the version) or not.
const NOTICE_SHA256: Record<number, string> = {
  1: "dc82ead6624baf68543a4a1ecbb9870c6f22a279b552a3c230b620aa4907a10a",
  2: "eeab5751e73412ccb7ca75584a8eea7ae45607b357fce03ea24d43adc54e77cb",
};

describe("Fixture sanity", () => {
  test("T-A4-01 the A4 tests run at $0 and hold their own oracle", async () => {
    const files = import.meta.glob<string>(["./a4*.tsx"], {
      query: "?raw",
      import: "default",
      eager: true,
    });
    // Vite's glob leaves out the importing file, so this file is read from disk.
    files["./a4-mode.test.tsx"] = await readRepo(
      "app/src/tests/a4-mode.test.tsx",
    );
    const names = Object.keys(files).sort();
    expect(names).toEqual([
      "./a4-bump.test.tsx",
      "./a4-card.test.tsx",
      "./a4-fixtures.tsx",
      "./a4-lines.test.tsx",
      "./a4-mode.test.tsx",
    ]);
    const noticeImporters: string[] = [];
    for (const name of names) {
      const src = files[name] ?? "";
      // This file names the banned patterns in the checks themselves.
      if (name !== "./a4-mode.test.tsx") {
        expect(src, name).not.toMatch(/@tauri-apps\//);
        expect(src, name).not.toMatch(/process\.env/);
        expect(src, name).not.toMatch(/TestDaemon|svapna_daemon|test_support/);
      }
      const fromCopy = /import\s*\{([^}]*)\}\s*from\s*"\.\.\/model\/copy"/.exec(
        src,
      );
      const names2 = (fromCopy?.[1] ?? "")
        .split(",")
        .map((x) => x.trim())
        .filter((x) => x !== "");
      for (const n of names2) {
        expect(
          ["AUTO_NOTICE", "MODE_LABEL", "degradedCopy", "compact"],
          `${name} imports ${n} from copy.ts`,
        ).toContain(n);
      }
      if (names2.includes("AUTO_NOTICE")) {
        noticeImporters.push(name);
      }
    }
    expect(noticeImporters).toEqual(["./a4-mode.test.tsx"]);
    const fixtures = files["./a4-fixtures.tsx"] ?? "";
    expect(fixtures).toContain("Auto's judge is an adviser, not a gate.");
    expect(fixtures).toContain(
      "svapna is running as administrator, so every command would run elevated without a Windows prompt.",
    );
    const s = await win({ chats: [a4Info("c3")], events: paa() });
    expect(
      [...new Set(s.fr.calls.map((c) => c.cmd))].filter(
        (c) =>
          ![
            "daemon_request",
            "daemon_status",
            "attach_events",
            "ack_events",
          ].includes(c),
      ),
    ).toEqual([]);
  });
});

describe("M: reaching Auto", () => {
  test("T-A4-02 the cycle when Auto is available and acknowledged (by Shift+Tab, by the menu, with dev)", async () => {
    for (const [availability, by] of [
      ["on", "stab"],
      ["on", "menu"],
      ["dev", "stab"],
    ] as const) {
      const s = await win({ chats: [a4Info("c4")], availability });
      const go = async (label: "Ask" | "Accept edits" | "Auto") => {
        if (by === "stab") {
          await stab();
        } else {
          await pickMode(label);
        }
      };
      await go("Accept edits");
      expect(sent(s.fr, "chat.setMode")).toEqual([
        { chatId: "c4", mode: "acceptEdits" },
      ]);
      expect(indText()).toBe("Ask");
      await mc(s, "c4", 1, "acceptEdits");
      expect(indText()).toBe("Accept edits");
      await go("Auto");
      expect(lastMode(s)).toBe("auto");
      expect(notice()).toBeNull();
      expect(indText()).toBe("Accept edits");
      await mc(s, "c4", 2, "auto");
      expect(indText()).toBe("Auto");
      await go("Ask");
      expect(sent(s.fr, "chat.setMode")).toEqual([
        { chatId: "c4", mode: "acceptEdits" },
        { chatId: "c4", mode: "auto" },
        { chatId: "c4", mode: "ask" },
      ]);
      clear();
    }
    const proto = AppStore.prototype as unknown as Record<string, unknown>;
    expect(typeof proto.cycleMode).toBe("function");
    expect(proto.toggleMode).toBeUndefined();
  });

  test("T-A4-03 P2.6 M1's guards hold in the cycle", async () => {
    const s = await win({ chats: [a4Info("c4", { mode: "acceptEdits" })] });
    const c = composer();
    act(() => {
      c.focus();
    });
    fireEvent.keyDown(c, { key: "Tab", shiftKey: true, repeat: true });
    fireEvent.keyDown(c, { key: "Tab", shiftKey: true, isComposing: true });
    await settle();
    expect(sent(s.fr, "chat.setMode")).toEqual([]);
    const held = s.fr.hold("chat.setMode");
    await stab();
    await stab();
    expect(sent(s.fr, "chat.setMode")).toEqual([
      { chatId: "c4", mode: "auto" },
    ]);
    held.resolve({});
    await settle();
    clear();

    const d = await win({ chats: [a4Info("c1", { mode: "acceptEdits" })] });
    await push(d, [conn("reconnecting")]);
    await stab();
    await pickMode("Auto");
    await pickMode("Ask");
    await closeMenu();
    expect(notice()).toBeNull();
    nothingSent(d.fr);
    await push(d, [CONNECTED]);
    nothingSent(d.fr);
    expect(notice()).toBeNull();

    await stab();
    expect(notice()).not.toBeNull();
    await stab();
    await pickMode("Ask");
    expect(notice()).not.toBeNull();
    nothingSent(d.fr);
  });

  test("T-A4-04 availability off, absent or unknown: Auto is unreachable, and availability is re-read on reconnect", async () => {
    for (const availability of ["off", undefined, "beta"]) {
      const s = await win({ chats: [a4Info("c4")], availability });
      let seq = 0;
      for (let i = 0; i < 4; i += 1) {
        await stab();
        seq += 1;
        await mc(s, "c4", seq, lastMode(s) as ChatMode);
      }
      for (const label of ["Accept edits", "Ask"] as const) {
        await click(ind());
        expect(modeItems()).toHaveLength(3);
        await pickMode(label);
        seq += 1;
        await mc(s, "c4", seq, lastMode(s) as ChatMode);
      }
      expect(modes(s.fr)).toEqual([
        "acceptEdits",
        "ask",
        "acceptEdits",
        "ask",
        "acceptEdits",
        "ask",
      ]);
      expect(notice()).toBeNull();
      expect(
        Array.from(document.querySelectorAll("button, [role=menuitem]")).some(
          (b) => /\bAuto\b/.test(b.textContent),
        ),
      ).toBe(false);
      clear();
    }

    const h = await win({
      chats: [a4Info("c4", { mode: "acceptEdits" })],
      availability: undefined,
      configure: (fr) => {
        fr.status = connectedStatus({
          daemon: { ...HELLO_WITH_AUTO },
        });
      },
    });
    await stab();
    expect(modes(h.fr)).toEqual(["ask"]);
    clear();

    const r = await win({
      chats: [a4Info("c4", { mode: "acceptEdits", lastSeq: 0 })],
    });
    r.fr.availability = "off";
    await push(r, [conn("reconnecting"), CONNECTED]);
    await stab();
    expect(modes(r.fr)).toEqual(["ask"]);
    await mc(r, "c4", 1, "ask");
    await stab();
    await mc(r, "c4", 2, "acceptEdits");
    r.fr.availability = "on";
    await push(r, [conn("reconnecting"), CONNECTED]);
    await stab();
    expect(modes(r.fr)).toEqual(["ask", "acceptEdits", "auto"]);
  });

  test("T-A4-05 the notice comes first; only the current version counts; autoNotice.status counts per project", async () => {
    const s = await win({ chats: [a4Info("c1")] });
    await stab();
    expect(modes(s.fr)).toEqual(["acceptEdits"]);
    await mc(s, "c1", 1, "acceptEdits");
    await stab();
    expect(notice()).not.toBeNull();
    expect(modes(s.fr)).toEqual(["acceptEdits"]);
    expect(sent(s.fr, "autoNotice.acknowledge")).toEqual([]);
    expect(indText()).toBe("Accept edits");
    clear();

    const byClick = await win({
      chats: [a4Info("c1", { mode: "acceptEdits" })],
    });
    await pickMode("Auto");
    expect(notice()).not.toBeNull();
    nothingSent(byClick.fr);
    clear();

    for (const version of [V - 1, V + 1]) {
      const o = await win({
        chats: [
          a4Info("c1", { mode: "acceptEdits", autoNoticeVersion: version }),
        ],
      });
      await stab();
      expect(notice(), String(version)).not.toBeNull();
      nothingSent(o.fr);
      clear();
    }

    const st = await win({
      chats: [
        a4Info("c1", { mode: "acceptEdits" }),
        a4Info("c2", { mode: "acceptEdits" }),
      ],
    });
    await push(st, [noticeStatus("p9", V)]);
    await stab();
    expect(notice()).not.toBeNull();
    await click(noticeButton("Not now"));
    await stab();
    expect(modes(st.fr)).toEqual(["ask"]);
    await mc(st, "c1", 1, "ask");
    await stab();
    await mc(st, "c1", 2, "acceptEdits");
    await push(st, [noticeStatus("p1", V)]);
    await stab();
    expect(notice()).toBeNull();
    expect(sent(st.fr, "chat.setMode").at(-1)).toEqual({
      chatId: "c1",
      mode: "auto",
    });
    await openChat(st, "c2");
    await stab();
    expect(notice()).toBeNull();
    expect(sent(st.fr, "chat.setMode").at(-1)).toEqual({
      chatId: "c2",
      mode: "auto",
    });
    expect(sent(st.fr, "autoNotice.acknowledge")).toEqual([]);
  });

  test("T-A4-06 Not now and Esc skip Auto for one press only; cancel is prevented (P2.6 U3, coder ruling)", async () => {
    for (const how of ["notNow", "esc"] as const) {
      const s = await win({ chats: [a4Info("c1", { mode: "acceptEdits" })] });
      await stab();
      expect(notice()).not.toBeNull();
      if (how === "notNow") {
        await click(noticeButton("Not now"));
      } else {
        await key("Escape");
      }
      expect(notice()).toBeNull();
      nothingSent(s.fr);
      expect(indText()).toBe("Accept edits");
      await stab();
      expect(sent(s.fr, "chat.setMode")).toEqual([
        { chatId: "c1", mode: "ask" },
      ]);
      await mc(s, "c1", 1, "ask");
      await stab();
      expect(lastMode(s)).toBe("acceptEdits");
      await mc(s, "c1", 2, "acceptEdits");
      await stab();
      expect(notice()).not.toBeNull();
      expect(modes(s.fr)).toEqual(["ask", "acceptEdits"]);
      clear();
    }

    const cn = await win({ chats: [a4Info("c1", { mode: "acceptEdits" })] });
    await stab();
    const dialog = must(notice());
    const cancel = new Event("cancel", { cancelable: true });
    act(() => {
      dialog.dispatchEvent(cancel);
    });
    await settle();
    expect(cancel.defaultPrevented).toBe(true);
    expect(notice()).not.toBeNull();
    nothingSent(cn.fr);
    clear();

    const pc = await win({
      chats: [
        a4Info("c1", { mode: "acceptEdits" }),
        a4Info("c2", { mode: "acceptEdits" }),
      ],
    });
    await stab();
    await click(noticeButton("Not now"));
    await openChat(pc, "c2");
    await stab();
    expect(notice()).not.toBeNull();
    nothingSent(pc.fr);
    clear();

    const first = await win({ chats: [a4Info("c1", { mode: "acceptEdits" })] });
    await stab();
    await click(noticeButton("Not now"));
    clear();
    const restarted = await win({
      chats: [a4Info("c1", { mode: "acceptEdits" })],
    });
    await stab();
    expect(notice()).not.toBeNull();
    nothingSent(first.fr);
    nothingSent(restarted.fr);
    clear();

    const q14 = await win({ chats: [a4Info("c1", { mode: "acceptEdits" })] });
    await stab();
    await click(noticeButton("Not now"));
    await mc(q14, "c1", 1, "ask");
    await mc(q14, "c1", 2, "acceptEdits");
    await stab();
    expect(notice()).not.toBeNull();
    nothingSent(q14.fr);
  });

  test("T-A4-07 Turn on Auto acknowledges, then sets the mode, in that order, once", async () => {
    const s = await win({ chats: [a4Info("c1", { mode: "acceptEdits" })] });
    await stab();
    const ack = s.fr.hold("autoNotice.acknowledge");
    const turnOn = noticeButton("Turn on Auto");
    await click(turnOn);
    await click(turnOn);
    expect(sent(s.fr, "autoNotice.acknowledge")).toEqual([
      { projectId: "p1", version: V },
    ]);
    expect(sent(s.fr, "chat.setMode")).toEqual([]);
    ack.resolve({});
    await settle();
    expect(sent(s.fr, "chat.setMode")).toEqual([
      { chatId: "c1", mode: "auto" },
    ]);
    expect(notice()).toBeNull();
    expect(indText()).toBe("Accept edits");
    const order = s.fr.calls
      .filter((c) => c.cmd === "daemon_request")
      .map((c) => c.method)
      .filter((m) => m === "autoNotice.acknowledge" || m === "chat.setMode");
    expect(order).toEqual(["autoNotice.acknowledge", "chat.setMode"]);
    await mc(s, "c1", 1, "auto");
    expect(indText()).toBe("Auto");
    expect(sent(s.fr, "autoNotice.acknowledge")).toHaveLength(1);
  });

  test("T-A4-08 Turn on Auto when a call fails: plain error lines, never a raw code", async () => {
    const ackErrors: [Error, string | null][] = [
      [
        rpcError(-32602, "staleNotice"),
        "This window and svapna's background service are from different versions. Restart svapna, then try again.",
      ],
      [
        rpcError(-32602, "unknownProject"),
        "svapna couldn't find this chat's project, so Auto can't be turned on here.",
      ],
      [disconnected(), null],
    ];
    for (const [err, line] of ackErrors) {
      const s = await win({ chats: [a4Info("c1", { mode: "acceptEdits" })] });
      await stab();
      s.fr.on("autoNotice.acknowledge", () => {
        throw err;
      });
      await click(noticeButton("Turn on Auto"));
      expect(sent(s.fr, "chat.setMode")).toEqual([]);
      const d = must(notice());
      const shown = must(d.querySelector(".ask-error")).textContent.trim();
      expect(shown).not.toBe("");
      expect(shown).not.toMatch(/staleNotice|unknownProject|-32602|\{/);
      if (line !== null) {
        expect(shown).toBe(line);
      }
      expect(noticeButton("Turn on Auto").disabled).toBe(false);
      clear();
    }
    const modeErrors: [string, string][] = [
      ["noticeNotAcknowledged", "Auto needs the risk notice accepted first."],
      ["autoUnavailable", "Auto isn't available yet."],
    ];
    for (const [reason, line] of modeErrors) {
      const s = await win({
        chats: [a4Info("c1", { mode: "acceptEdits" }), a4Info("c2")],
      });
      await stab();
      s.fr.on("chat.setMode", () => {
        throw rpcError(-32602, reason);
      });
      await click(noticeButton("Turn on Auto"));
      expect(sent(s.fr, "autoNotice.acknowledge")).toHaveLength(1);
      expect(modes(s.fr)).toEqual(["auto"]);
      expect(notice()).toBeNull();
      expect(
        must(document.querySelector(".composer-error")).textContent.trim(),
      ).toBe(line);
      expect(indText()).toBe("Accept edits");
      await openChat(s, "c2");
      expect(document.querySelector(".composer-error")).toBeNull();
      await openChat(s, "c1");
      expect(
        must(document.querySelector(".composer-error")).textContent.trim(),
      ).toBe(line);
      clear();
    }
  });

  test("T-A4-09 Turn on Auto is disabled while disconnected or in flight; Not now always works", async () => {
    const s = await win({ chats: [a4Info("c1", { mode: "acceptEdits" })] });
    await stab();
    await push(s, [conn("reconnecting")]);
    const turnOn = noticeButton("Turn on Auto");
    expect(turnOn.disabled).toBe(true);
    await click(turnOn);
    await click(noticeButton("Not now"));
    expect(notice()).toBeNull();
    await push(s, [CONNECTED]);
    nothingSent(s.fr);
    clear();

    const a = await win({ chats: [a4Info("c1", { mode: "acceptEdits" })] });
    await stab();
    const ack = a.fr.hold("autoNotice.acknowledge");
    await click(noticeButton("Turn on Auto"));
    expect(noticeButton("Turn on Auto").disabled).toBe(true);
    await click(noticeButton("Not now"));
    expect(notice()).toBeNull();
    ack.resolve({});
    await settle();
    expect(sent(a.fr, "autoNotice.acknowledge")).toHaveLength(1);
    expect(sent(a.fr, "chat.setMode")).toEqual([]);
    clear();

    const m = await win({ chats: [a4Info("c1", { mode: "acceptEdits" })] });
    await stab();
    const setMode = m.fr.hold("chat.setMode");
    await click(noticeButton("Turn on Auto"));
    expect(modes(m.fr)).toEqual(["auto"]);
    await click(noticeButton("Not now"));
    expect(notice()).toBeNull();
    setMode.resolve({});
    await settle();
    expect(modes(m.fr)).toEqual(["auto"]);
    expect(sent(m.fr, "autoNotice.acknowledge")).toHaveLength(1);
  });

  test("T-A4-10 leaving Auto goes to Ask; nothing switches a chat out of Auto by itself", async () => {
    const s = await win({ chats: [a4Info("c3")] });
    await stab();
    expect(modes(s.fr)).toEqual(["ask"]);
    clear();
    const c = await win({ chats: [a4Info("c3")] });
    await pickMode("Ask");
    expect(modes(c.fr)).toEqual(["ask"]);
    clear();

    const off = await win({ chats: [a4Info("c3")], availability: "off" });
    expect(indText()).toBe("Auto");
    await push(off, [conn("reconnecting"), CONNECTED]);
    expect(indText()).toBe("Auto");
    nothingSent(off.fr);
    await stab();
    expect(modes(off.fr)).toEqual(["ask"]);
    await mc(off, "c3", 1, "ask");
    await stab();
    await mc(off, "c3", 2, "acceptEdits");
    await stab();
    expect(modes(off.fr)).toEqual(["ask", "acceptEdits", "ask"]);
    clear();

    const old = await win({
      chats: [a4Info("c3", { autoNoticeVersion: V - 1, autoDegraded: [] })],
    });
    expect(indText()).toBe("Auto");
    expect(notice()).toBeNull();
    nothingSent(old.fr);
  });

  test("T-A4-11 another window follows autoNotice.status; the last status in a batch wins", async () => {
    const chats = (): ChatInfo[] => [
      a4Info("c1", { mode: "acceptEdits" }),
      a4Info("c2", { mode: "acceptEdits" }),
    ];
    const a = await win({ chats: chats() });
    const fr2 = new FakeRelay();
    fr2.chats = chats();
    fr2.availability = "on";
    const store2 = new AppStore(fr2);
    const w2 = render(<App store={store2} />);
    await settle();
    const b = track({ fr: fr2, store: store2 });
    await openChat(b, "c2");
    const aRoot = must(document.body.firstElementChild);
    const composerA = must(
      aRoot.querySelector<HTMLTextAreaElement>(
        'textarea[aria-label="Message"]',
      ),
    );
    const composerB = must(
      w2.container.querySelector<HTMLTextAreaElement>(
        'textarea[aria-label="Message"]',
      ),
    );
    await stab({}, composerA);
    await click(noticeButton("Turn on Auto", aRoot));
    expect(sent(a.fr, "autoNotice.acknowledge")).toEqual([
      { projectId: "p1", version: V },
    ]);
    await push(a, [noticeStatus("p1", V)]);
    await push(b, [noticeStatus("p1", V)]);
    neutral();
    await stab({}, composerB);
    expect(notice(w2.container)).toBeNull();
    expect(sent(fr2, "chat.setMode")).toEqual([{ chatId: "c2", mode: "auto" }]);
    expect(sent(fr2, "autoNotice.acknowledge")).toEqual([]);
    clear();

    const l = await win({ chats: [a4Info("c1", { mode: "acceptEdits" })] });
    await push(l, [noticeStatus("p1", V), noticeStatus("p1", V - 1)]);
    await stab();
    expect(notice()).not.toBeNull();
    nothingSent(l.fr);
  });

  test("T-A4-12 no acknowledgement or Auto switch without a press", async () => {
    const s = await win({
      chats: [
        a4Info("c1", { mode: "acceptEdits" }),
        a4Info("c2"),
        a4Info("c3", { lastSeq: 8, state: "running", pendingAsk: true }),
        a4Info("c4", { mode: "acceptEdits" }),
      ],
      open: "c3",
      events: paa(),
    });
    await push(s, [conn("reconnecting"), CONNECTED]);
    await push(s, [noticeStatus("p1", V), noticeStatus("p3", V)]);
    await push(s, [degradedNote("c3", ["noticeChanged"])]);
    for (const c of ["c1", "c2", "c4", "c3"]) {
      await openChat(s, c);
    }
    await push(s, [noticeStatus("p1", null)]);
    expect(sent(s.fr, "autoNotice.acknowledge")).toEqual([]);
    expect(modes(s.fr)).not.toContain("auto");
    nothingSent(s.fr);
  });
});

describe("N: the notice", () => {
  test("T-A4-13 the dialog: modal, Not now first and focused, focus back on close, keys stand down", async () => {
    const s = await win({
      chats: [
        a4Info("c1", {
          mode: "acceptEdits",
          state: "running",
          pendingAsk: true,
        }),
      ],
      events: paa(),
    });
    await stab();
    const c = composer();
    const d = must(notice());
    expect(d.hasAttribute("open")).toBe(true);
    expect(d.getAttribute("role")).toBe("dialog");
    const buttons = Array.from(d.querySelectorAll("button")).map((b) =>
      b.textContent.trim(),
    );
    expect(buttons).toEqual(["Not now", "Turn on Auto"]);
    expect(document.activeElement).toBe(noticeButton("Not now"));
    expect(noticeButton("Not now").className).toContain("ghost");
    expect(noticeButton("Turn on Auto").className).toContain("primary");
    for (const k of ["y", "t", "a", "n"]) {
      await key(k);
    }
    neutral();
    for (const k of ["y", "t", "a", "n"]) {
      await key(k, {}, document.body);
    }
    nothingSent(s.fr);
    act(() => {
      noticeButton("Not now").focus();
    });
    await key("Enter");
    nothingSent(s.fr);
    // jsdom doesn't turn Enter on a focused button into a click; the focused button is Not now, so Enter activates it.
    await click(must(document.activeElement));
    expect(notice()).toBeNull();
    await settle();
    expect(document.activeElement).toBe(c);
    nothingSent(s.fr);
  });

  test("T-A4-14, T-O8-44 the notice is N2's text exactly, in order, plain, with the project's display name escaped", async () => {
    await win({ chats: [a4Info("c1", { mode: "acceptEdits" })] });
    await stab();
    const d = must(notice());
    const want = noticeText("alpha");
    expect(must(d.querySelector("h2")).textContent).toBe(want.heading);
    expect(
      Array.from(d.querySelectorAll("p")).map((p) => p.textContent),
    ).toEqual(want.paragraphs);
    expect(
      Array.from(d.querySelectorAll("li")).map((li) => li.textContent),
    ).toEqual(want.items);
    expect(want.items).toHaveLength(5);
    const [opening, lead, closing] = want.paragraphs as [
      string,
      string,
      string,
    ];
    expect(
      Array.from(d.querySelectorAll("h2, p, li, button")).map((e) =>
        e.textContent.trim(),
      ),
    ).toEqual([
      want.heading,
      opening,
      lead,
      ...want.items,
      closing,
      "Not now",
      "Turn on Auto",
    ]);
    const own = noticeText("<project>");
    expect(AUTO_NOTICE).toBe(
      `${own.heading}\n\n${opening}\n\n${lead}\n${own.items.map((i) => `- ${i}`).join("\n")}\n\n${closing}`,
    );
    expect(d.querySelectorAll("strong, em, a, p code, li code")).toHaveLength(
      0,
    );
    expect(d.textContent).not.toContain("**");
    expect(d.textContent).not.toContain("`");
    clear();

    const hostile = "a\u202Eb <i>x";
    await win({
      chats: [
        a4Info("c1", {
          mode: "acceptEdits",
          folder: `C:\\work\\${hostile}`,
        }),
      ],
    });
    await stab();
    const h2 = must(must(notice()).querySelector("h2"));
    expect(unescaped(h2)).toBe(`Turn on Auto for ${hostile}?`);
    expect(h2.querySelector(".esc")?.textContent).toBe("<U+202E>");
    expect(h2.querySelectorAll("i")).toHaveLength(0);
    clear();

    const marked = "a\u202Eb\u200Bc <img src=x onerror=1> **d**";
    await win({
      chats: [
        a4Info("c1", { mode: "acceptEdits", folder: `C:\\work\\${marked}` }),
      ],
    });
    await stab();
    const m = must(notice());
    expect(unescaped(must(m.querySelector("h2")))).toBe(
      `Turn on Auto for ${marked}?`,
    );
    expect(m.querySelectorAll("img, strong, em, a")).toHaveLength(0);
  });

  test("T-A4-15, T-O8-46, 47 what the notice must and must not say; the same in dev and on", async () => {
    const texts: string[] = [];
    for (const availability of ["dev", "on"]) {
      await win({
        chats: [a4Info("c1", { mode: "acceptEdits" })],
        availability,
      });
      await stab();
      texts.push(must(notice()).textContent);
      clear();
    }
    const [dev, on] = texts as [string, string];
    expect(dev).toBe(on);
    for (const must of [
      "Auto lowers risk; it is not a security boundary",
      "Auto's judge is an adviser, not a gate",
      "it can't catch everything",
      "install command or checks",
      "without the judge",
      "without asking you",
      "in every mode",
      "with your rights and network access",
      "nothing in Auto stops them from downloading or publishing",
      "Auto works as Ask mode does",
      "publishing your work",
      "sending data out",
      "administrator rights",
      "your machine's settings",
      "shared systems",
      "logins other than git's credential manager",
      "The judge checks the command, not what it runs",
      "Allowing a script allows that file, not the other files it loads",
    ]) {
      expect(on).toContain(must);
    }
    expect(on).not.toMatch(
      /svapna measured the judge|Measured is not proved|before turning Auto on/i,
    );
    expect(on).not.toMatch(/measure|proved|proven|\d|%/i);
    expect(on.replace("not a security boundary", "")).not.toMatch(
      /boundary|sandbox|guarantee|Always allow/i,
    );
  });

  test("T-O8-47 no other copy or daemon text says the judge was measured", async () => {
    expect("svapna measured the judge on test cases").toMatch(CLAIMS_MEASURED);
    expect("the judge was measured").toMatch(CLAIMS_MEASURED);
    expect(await readRepo("app/src/model/copy.ts")).not.toMatch(
      CLAIMS_MEASURED,
    );
    const daemon = await rustSources("crates/daemon/src");
    expect(daemon.length).toBeGreaterThan(5);
    for (const f of daemon) {
      expect(await readRepo(f), f).not.toMatch(CLAIMS_MEASURED);
    }
  });

  test("T-A4-16, T-O8-42, 45 the notice text is pinned to its version, and the version matches the protocol crate", async () => {
    const versions = Object.keys(NOTICE_SHA256).map(Number);
    expect(versions).toEqual(Array.from({ length: V }, (_, i) => i + 1));
    expect(new Set(Object.values(NOTICE_SHA256)).size).toBe(V);
    const recorded = NOTICE_SHA256[V];
    expect(
      recorded,
      `no hash recorded for notice version ${String(V)}`,
    ).toBeDefined();
    expect(await sha256(AUTO_NOTICE)).toBe(recorded);
    const changed = AUTO_NOTICE.replace("an adviser", "An adviser");
    expect(changed).not.toBe(AUTO_NOTICE);
    expect(await sha256(changed)).not.toBe(recorded);
    const rust = await readRepo("crates/protocol/src/auto.rs");
    const m = /pub const AUTO_NOTICE_VERSION: u32 = (\d+);/.exec(rust);
    expect(Number(must(m)[1])).toBe(V);
  });
});

describe("O8 V: the bump to notice version 2", () => {
  test("T-O8-49 version 1 stored: the press that would reach Auto opens the new notice, and a chat in Auto only acknowledges", async () => {
    const s = await win({
      chats: [a4Info("c1", { mode: "acceptEdits", autoNoticeVersion: 1 })],
    });
    await stab();
    const items = must(notice()).querySelectorAll("li");
    expect(items).toHaveLength(5);
    expect(items[4]?.textContent).toBe(noticeText("alpha").items[4]);
    nothingSent(s.fr);
    await click(noticeButton("Turn on Auto"));
    expect(
      s.fr.calls
        .filter((c) => c.cmd === "daemon_request")
        .map((c) => c.method)
        .filter((m) => m === "autoNotice.acknowledge" || m === "chat.setMode"),
    ).toEqual(["autoNotice.acknowledge", "chat.setMode"]);
    expect(sent(s.fr, "autoNotice.acknowledge")).toEqual([
      { projectId: "p1", version: 2 },
    ]);
    expect(modes(s.fr)).toEqual(["auto"]);
    clear();

    const a = await win({
      chats: [
        a4Info("c3", { autoNoticeVersion: 1, autoDegraded: ["noticeChanged"] }),
      ],
    });
    expect(ind().textContent).toBe(must(I2.noticeChanged).label);
    nothingSent(a.fr);
    await pickMode("Auto");
    expect(notice()).not.toBeNull();
    await click(noticeButton("Turn on Auto"));
    expect(sent(a.fr, "autoNotice.acknowledge")).toEqual([
      { projectId: "p2", version: 2 },
    ]);
    expect(modes(a.fr)).toEqual([]);
  });

  test("T-O8-51 the A3 and A4 specs carry the approved text and the amendments", async () => {
    const a3 = await readRepo("docs/specs/a3-auto-flow.md");
    const a4 = await readRepo("docs/specs/a4-auto-app.md");
    const clause = (doc: string, start: string): string =>
      must(doc.split("\n").find((l) => l.startsWith(`- **${start}`)));

    const lines = a4.split("\n");
    const n2 = lines.findIndex((l) => l.startsWith("- **N2 Text**"));
    const from = lines.findIndex((l, i) => i > n2 && l.startsWith("  >"));
    const to = lines.findIndex((l, i) => i > from && !l.startsWith("  >"));
    const quoted = lines
      .slice(from, to)
      .map((l) => l.replace(/^ {2}> ?/, ""))
      .join("\n")
      .replace(/\*\*|`/g, "");
    expect(quoted).toBe(AUTO_NOTICE);

    const m3 = clause(a3, "M3 ");
    expect(m3).toMatch(
      /clone-time install and its checks run without asking and without the judge/,
    );
    expect(a3).not.toContain("V1 leaves out the clone-time install line");

    const a4a4 = clause(a4, "A4-A4**");
    expect(a4a4).toContain("the notice has the install-and-checks item");
    expect(a4a4).toContain("Auto's judge is an adviser, not a gate");
    expect(a4).not.toMatch(
      /has no install line|Measured is not proved|Even a measured judge/,
    );

    const released =
      "Paril released Auto on 11 Dec, ahead of A5; the constant is true";
    expect(clause(a3, "M6 ")).toContain(released);
    expect(clause(a4, "M2 ")).toContain(released);
    expect(clause(a4, "N3 ")).not.toMatch(/the measured line above|unmeasured/);
  });
});

// I2's title as the tooltip: a changed notice points at the menu since UI-1 MO6.
function tooltip(cause: string): string {
  return must(I2[cause] ?? I2.unknown).title.replace(
    "Click here to read and accept the new notice.",
    "Click here and choose Auto to read and accept the new notice.",
  );
}

describe("I: the mode indicator", () => {
  test("T-A4-17 labels", async () => {
    expect(MODE_LABEL).toEqual({
      ask: "Ask",
      acceptEdits: "Accept edits",
      auto: "Auto",
      plan: "Plan",
    });
    await win({ chats: [a4Info("c3")] });
    expect(ind().textContent).toBe("Auto");
  });

  test("T-A4-18 one degraded cause: label and title exactly; by note too; only in Auto", async () => {
    for (const cause of [...I2_ORDER, "somethingNew"]) {
      const row = must(I2[cause] ?? I2.unknown);
      await win({
        chats: [
          a4Info("c3", { autoDegraded: [cause] as ChatInfo["autoDegraded"] }),
        ],
      });
      expect(ind().textContent).toBe(row.label);
      expect(ind().title).toBe(tooltip(cause));
      clear();
      const n = await win({ chats: [a4Info("c3")] });
      expect(ind().textContent).toBe("Auto");
      await push(n, [degradedNote("c3", [cause])]);
      expect(ind().textContent).toBe(row.label);
      expect(ind().title).toBe(tooltip(cause));
      await push(n, [degradedNote("c3", [])]);
      expect(ind().textContent).toBe("Auto");
      expect(ind().title).toBe("Shift+Tab");
      clear();
    }
    await win({ chats: [a4Info("c4", { autoDegraded: ["elevated"] })] });
    expect(ind().textContent).toBe("Ask");
  });

  test("T-A4-19 several causes: the label names the first in the table's order; the title lists all, one per line", async () => {
    const t = tooltip;
    const rows: [string[], string, string][] = [
      [
        ["elevated", "noClone"],
        must(I2.noClone).label,
        `${t("noClone")}\n${t("elevated")}`,
      ],
      [
        ["noticeChanged", "elevated"],
        must(I2.elevated).label,
        `${t("elevated")}\n${t("noticeChanged")}`,
      ],
      [
        ["somethingNew", "powershellOnly"],
        must(I2.powershellOnly).label,
        `${t("powershellOnly")}\n${t("unknown")}`,
      ],
    ];
    for (const [causes, label, title] of rows) {
      await win({
        chats: [
          a4Info("c3", { autoDegraded: causes as ChatInfo["autoDegraded"] }),
        ],
      });
      expect(ind().textContent).toBe(label);
      expect(ind().title).toBe(title);
      clear();
    }
    for (const a of I2_ORDER) {
      for (const b of I2_ORDER) {
        if (a === b) {
          continue;
        }
        const first = I2_ORDER.indexOf(a) < I2_ORDER.indexOf(b) ? a : b;
        expect(degradedCopy([a, b]).label).toBe(must(I2[first]).label);
      }
    }
  });

  test("T-A4-20 a changed notice: the menu's Auto opens it and Turn on Auto only acknowledges", async () => {
    const s = await win({
      chats: [a4Info("c3", { autoDegraded: ["noticeChanged"] })],
    });
    await pickMode("Auto");
    expect(notice()).not.toBeNull();
    nothingSent(s.fr);
    await click(noticeButton("Turn on Auto"));
    expect(sent(s.fr, "autoNotice.acknowledge")).toEqual([
      { projectId: "p2", version: V },
    ]);
    expect(sent(s.fr, "chat.setMode")).toEqual([]);
    await push(s, [degradedNote("c3", [])]);
    expect(ind().textContent).toBe("Auto");
    clear();

    const n = await win({
      chats: [a4Info("c3", { autoDegraded: ["noticeChanged"] })],
    });
    await pickMode("Auto");
    await click(noticeButton("Not now"));
    expect(notice()).toBeNull();
    nothingSent(n.fr);
    expect(ind().textContent).toBe(must(I2.noticeChanged).label);
    await stab();
    expect(notice()).toBeNull();
    expect(modes(n.fr)).toEqual(["ask"]);
    clear();

    const n2 = await win({
      chats: [a4Info("c3", { autoDegraded: ["noticeChanged"] })],
    });
    await stab();
    expect(notice()).toBeNull();
    expect(modes(n2.fr)).toEqual(["ask"]);
    clear();

    const both = await win({
      chats: [a4Info("c3", { autoDegraded: ["elevated", "noticeChanged"] })],
    });
    await pickMode("Auto");
    expect(notice()).not.toBeNull();
    nothingSent(both.fr);
    clear();

    const el = await win({
      chats: [a4Info("c3", { autoDegraded: ["elevated"] })],
    });
    await pickMode("Auto");
    expect(notice()).toBeNull();
    expect(modes(el.fr)).toEqual([]);
    await pickMode("Ask");
    expect(modes(el.fr)).toEqual(["ask"]);
    clear();

    const f = await win({
      chats: [a4Info("c3", { autoDegraded: ["noticeChanged"] })],
    });
    f.fr.on("autoNotice.acknowledge", () => {
      throw rpcError(-32602, "staleNotice");
    });
    await pickMode("Auto");
    await click(noticeButton("Turn on Auto"));
    expect(notice()).not.toBeNull();
    expect(must(must(notice()).querySelector(".ask-error")).textContent).toBe(
      "This window and svapna's background service are from different versions. Restart svapna, then try again.",
    );
    expect(sent(f.fr, "chat.setMode")).toEqual([]);
  });

  test("T-A4-21 passing causes and judge models never touch the indicator", async () => {
    await win({
      chats: [a4Info("c3", { lastSeq: 8, state: "running", pendingAsk: true })],
      events: paa({
        stop: { kind: "judgeUnavailable", cause: "timeout" },
        offers: ["allowOnce", "alwaysAllow", "deny"],
      }),
    });
    expect(ind().textContent).toBe("Auto");
    expect(ind().title).toBe("Shift+Tab");
    expect(document.body.textContent).not.toMatch(/unmeasured|weaker/i);
  });
});

describe("I: the shown mode is the newest one known", () => {
  test("T-A4-58 a list reload at the lastSeq of the last state change keeps the chat's mode", async () => {
    for (const mode of ["acceptEdits", "auto"] as const) {
      const s = await setAndAnswered("c4", mode);
      s.fr.on("chat.create", () => {
        s.fr.chats = [a4Info("n1", { title: null }), ...s.fr.chats];
        return { chatId: "n1", projectId: "p9" };
      });
      const before = lists(s);
      await click(
        must(
          Array.from(document.querySelectorAll("nav.sidebar button")).find(
            (b) => /^New chat\b/.test(b.textContent.trim()),
          ),
        ),
      );
      expect(s.store.getSnapshot().openChatId).toBe("n1");
      expect(lists(s)).toBe(before + 1);
      expect(indText()).toBe("Ask");
      await openChat(s, "c4");
      expect(indText()).toBe(SHOWN[mode]);
      clear();

      const r = await setAndAnswered("c4", mode);
      const last = must(r.fr.chats[0]).lastSeq;
      await reload(r);
      expect(indText()).toBe(SHOWN[mode]);
      await reload(r);
      expect(indText()).toBe(SHOWN[mode]);
      await turn(r, "c4", last + 1);
      expect(indText()).toBe(SHOWN[mode]);
      clear();
    }
  });

  test("T-A4-59 the same after a reconnect, when the list is rebuilt", async () => {
    for (const mode of ["acceptEdits", "auto"] as const) {
      const s = await setAndAnswered("c4", mode);
      const last = must(s.fr.chats[0]).lastSeq;
      await reconnect(s);
      expect(indText()).toBe(SHOWN[mode]);
      await turn(s, "c4", last + 1);
      expect(indText()).toBe(SHOWN[mode]);
      listed(s, "c4", { lastSeq: last + 3 });
      await reload(s);
      expect(indText()).toBe(SHOWN[mode]);
      clear();
    }

    const e = await setAndAnswered("c4", "acceptEdits");
    await push(e, [conn("reconnecting")]);
    listed(e, "c4", { mode: "auto", lastSeq: 11 });
    await push(e, [CONNECTED]);
    expect(indText()).toBe("Auto");
  });

  test("T-A4-60 a modeChanged that arrives while the list is in flight: the higher seq wins", async () => {
    const rows: {
      event: ChatMode;
      list: { mode: ChatMode; lastSeq: number };
      turn?: boolean;
      shown: string;
    }[] = [
      {
        event: "acceptEdits",
        list: { mode: "ask", lastSeq: 4 },
        shown: "Accept edits",
      },
      { event: "auto", list: { mode: "ask", lastSeq: 4 }, shown: "Auto" },
      {
        event: "acceptEdits",
        list: { mode: "ask", lastSeq: 4 },
        turn: true,
        shown: "Accept edits",
      },
      {
        event: "auto",
        list: { mode: "ask", lastSeq: 4 },
        turn: true,
        shown: "Auto",
      },
      {
        event: "acceptEdits",
        list: { mode: "acceptEdits", lastSeq: 5 },
        shown: "Accept edits",
      },
      {
        event: "acceptEdits",
        list: { mode: "auto", lastSeq: 6 },
        shown: "Auto",
      },
    ];
    for (const row of rows) {
      const name = JSON.stringify(row);
      const s = await win({ chats: [a4Info("c4")], events: FOUR });
      const held = s.fr.hold("chat.list");
      await reload(s);
      await mc(s, "c4", 5, row.event);
      expect(indText(), name).toBe(SHOWN[row.event]);
      if (row.turn === true) {
        await turn(s, "c4", 6);
      }
      held.resolve({
        chats: s.fr.chats.map((c) =>
          c.chatId === "c4" ? { ...c, ...row.list } : c,
        ),
        autoAvailability: "on",
      });
      await settle();
      expect(chatRow("z1"), name).not.toBeNull();
      expect(indText(), name).toBe(row.shown);
      if (row.list.lastSeq === 6) {
        await mc(s, "c4", 6, row.list.mode);
        expect(indText(), name).toBe(row.shown);
      }
      clear();
    }
  });

  test("T-A4-61 a mode changed elsewhere that only the list knows", async () => {
    const rows: [ChatMode, ChatMode, number][] = [
      ["ask", "acceptEdits", 9],
      ["ask", "auto", 9],
      ["auto", "ask", 9],
      ["ask", "acceptEdits", 8],
      ["ask", "auto", 8],
      ["auto", "ask", 8],
    ];
    for (const [was, now, listSeq] of rows) {
      const name = `${was} to ${now}, listed at ${String(listSeq)}`;
      const s = await win({
        chats: [a4Info("c1"), a4Info("c4", { mode: was })],
      });
      await push(s, [
        stateChanged("c4", "running", 3),
        stateChanged("c4", "idle", 5),
        stateChanged("c4", "running", 8),
        stateChanged("c4", "idle", 9),
      ]);
      listed(s, "c4", { mode: now, lastSeq: listSeq });
      await reload(s);
      await openChat(s, "c4");
      expect(indText(), name).toBe(SHOWN[now]);
      clear();
    }

    const r = await win({ chats: [a4Info("c1"), a4Info("c4")] });
    await push(r, [stateChanged("c4", "idle", 9)]);
    listed(r, "c4", { mode: "auto", lastSeq: 9 });
    await reload(r);
    await openChat(r, "c4");
    await mc(r, "c4", 1, "acceptEdits");
    expect(indText()).toBe("Auto");
  });

  test("T-A4-62 a deleted chat in a late list stays away, and the open chat keeps its mode", async () => {
    const s = await win({
      chats: [a4Info("c4"), a4Info("c1")],
    });
    await mc(s, "c4", 1, "acceptEdits");
    await turn(s, "c4", 2);
    listed(s, "c4", { mode: "acceptEdits", lastSeq: 4 });
    listed(s, "c1", { mode: "auto", lastSeq: 6 });
    const held = s.fr.hold("chat.list");
    await reload(s);
    expect(chatRow("c1")).not.toBeNull();
    await push(s, [note("chat.deleted", { chatId: "c1" })]);
    held.resolve({ chats: s.fr.chats, autoAvailability: "on" });
    await settle();
    expect(chatRow("z1")).not.toBeNull();
    expect(chatRow("c1")).toBeNull();
    expect(indText()).toBe("Accept edits");
    clear();

    const o = await win({ chats: [a4Info("c4")] });
    await mc(o, "c4", 1, "auto");
    await turn(o, "c4", 2);
    const late = o.fr.hold("chat.list");
    await reload(o);
    await push(o, [note("chat.deleted", { chatId: "c4" })]);
    late.resolve({ chats: o.fr.chats, autoAvailability: "on" });
    await settle();
    expect(chatRow("z1")).not.toBeNull();
    expect(chatRow("c4")).toBeNull();
    expect(document.body.textContent).toContain("This chat was deleted");
  });

  test("T-A4-63 after the reload the next Shift+Tab goes on from the shown mode", async () => {
    for (const [mode, next] of [
      ["acceptEdits", "auto"],
      ["auto", "ask"],
    ] as const) {
      const s = await setAndAnswered("c4", mode);
      await reload(s);
      await stab();
      expect(sent(s.fr, "chat.setMode")).toEqual([
        { chatId: "c4", mode: next },
      ]);
      expect(notice()).toBeNull();
      clear();
    }

    const u = await setAndAnswered("c1", "acceptEdits");
    await reload(u);
    await stab();
    expect(notice()).not.toBeNull();
    nothingSent(u.fr);
    clear();

    const e = await win({ chats: [a4Info("c1"), a4Info("c4")] });
    await push(e, [stateChanged("c4", "idle", 9)]);
    listed(e, "c4", { mode: "auto", lastSeq: 9 });
    await reload(e);
    await openChat(e, "c4");
    await stab();
    expect(sent(e.fr, "chat.setMode")).toEqual([{ chatId: "c4", mode: "ask" }]);
  });

  test("T-A4-64 a restart that lost the last records: the fresh list wins over what was seen before the reconnect", async () => {
    const lost = (s: Setup): void => {
      s.fr.on("chat.subscribe", (p) => {
        if (p.afterSeq !== 0) {
          throw rpcError(-32602, "seqAhead", { lastSeq: 0 });
        }
        return { lastSeq: 0 };
      });
    };
    for (const mode of ["auto", "acceptEdits"] as const) {
      const s = await win({ chats: [a4Info("c4", { mode })] });
      await mc(s, "c4", 1, "ask");
      expect(indText()).toBe("Ask");
      lost(s);
      await reconnect(s);
      expect(indText()).toBe(SHOWN[mode]);
      clear();
    }

    const c = await win({ chats: [a4Info("c4", { mode: "auto" })] });
    await turn(c, "c4", 1);
    await mc(c, "c4", 4, "ask");
    expect(indText()).toBe("Ask");
    lost(c);
    const late = c.fr.hold("chat.list");
    await reconnect(c);
    await mc(c, "c4", 1, "acceptEdits");
    expect(indText()).toBe("Accept edits");
    late.resolve({ chats: c.fr.chats, autoAvailability: "on" });
    await settle();
    expect(indText()).toBe("Accept edits");
    clear();

    for (const [mode, next] of [
      ["acceptEdits", "auto"],
      ["auto", "ask"],
    ] as const) {
      for (const fails of [false, true]) {
        const name = `${mode}, the list ${fails ? "fails" : "answers"}`;
        const s = await win({ chats: [a4Info("c4", { mode: "ask" })] });
        await mc(s, "c4", 1, mode);
        listed(s, "c4", { mode, lastSeq: 1 });
        const held = s.fr.hold("chat.list");
        await reconnect(s);
        expect(indText(), name).toBe(SHOWN[mode]);
        await stab();
        expect(modes(s.fr), name).toEqual([next]);
        if (fails) {
          held.reject(rpcError(-32603));
        } else {
          held.resolve({ chats: s.fr.chats, autoAvailability: "on" });
        }
        await settle();
        expect(indText(), name).toBe(SHOWN[mode]);
        clear();
      }
    }
  });
});

const HELLO_WITH_AUTO = {
  protocolVersion: 4,
  daemonVersion: { semver: "0.1.0", buildId: "abc1234def5678" },
  runningTasks: 0,
  autoAvailability: "on",
} as unknown as HelloResult;
