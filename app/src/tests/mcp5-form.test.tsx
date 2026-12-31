// @vitest-environment jsdom
// V2.6 MCP5: the form of an MCP server (docs/specs/mcp5-screens-tests.md, T-MCP5-53 to T-MCP5-61 and 68).
import { act, fireEvent } from "@testing-library/react";
import { beforeEach, describe, expect, test } from "vitest";
import type { NewToolServer } from "../generated/NewToolServer";
import type { ToolServerProblem } from "../generated/ToolServerProblem";
import type { ToolServerSetup } from "../generated/ToolServerSetup";
import type { ServerKey } from "../model/serverCopy";
import { MAX_BLOCK_BYTES } from "../model/toolServerBlock";
import { must } from "./a4-fixtures";
import { RelayFailure, conn, note, push, rpcError, settle } from "./harness";
import {
  KEY,
  SITE,
  type Setup5,
  addRow,
  box,
  changed,
  enter,
  has,
  heldStatus,
  kept,
  lastServer,
  marked,
  nothingSaved,
  okStatus,
  openAdd,
  openEdit,
  openForm,
  openServers,
  pasteJson,
  pickKind,
  press,
  program,
  put,
  refusal,
  row,
  rowsOf,
  save,
  saveButton,
  sentTo,
  service,
  showOptions,
  t,
  text,
  title,
  view,
  words,
} from "./mcp5-fixtures";
import { click, next, useO9Env } from "./o9-fixtures";

useO9Env();

beforeEach(() => {
  Element.prototype.scrollIntoView = () => undefined;
});

// The first wrong field takes the focus with the next frame.
const frame = () =>
  new Promise((done) => {
    requestAnimationFrame(done);
  });

type Sent<K extends "program" | "service"> = Extract<
  NewToolServer["setup"],
  { kind: K }
>;

const sentService = (s: Setup5) => lastServer(s).setup as Sent<"service">;
const sentProgram = (s: Setup5) => lastServer(s).setup as Sent<"program">;
const tooLong = (n: number) => t("err.tooLong", { n: n.toLocaleString() });
const badChar = (char: string) => t("err.badCharacter", { char });

describe("T-MCP5-53 an empty form", () => {
  test("Save is off until something is entered, and off again when it is taken back", async () => {
    await openAdd("program");
    expect(title()).toBe(t("form.add"));
    expect(saveButton().disabled).toBe(true);
    await pickKind("service");
    expect(saveButton().disabled).toBe(true);
    await enter("form.name", "a");
    expect(saveButton().disabled).toBe(false);
    await enter("form.name", "");
    expect(saveButton().disabled).toBe(true);
  });

  test("the risk stands there before anything is pressed, for each kind of server", async () => {
    await openAdd("program");
    const risk = () => words(view().querySelector(".ts-risk"));
    for (const key of ["risk.program", "risk.env", "risk.files"] as const) {
      expect(risk()).toContain(t(key));
    }
    expect(risk()).not.toContain(t("risk.docker"));
    for (const command of ["docker", "C:\\Program Files\\Docker.exe"]) {
      await enter("form.command", command);
      expect(risk()).toContain(t("risk.docker"));
    }
    await pickKind("service");
    expect(risk()).toContain(t("risk.service"));
    for (const [address, isLocal] of [
      ["http://localhost:4100/mcp", true],
      ["http://127.0.0.1/mcp", true],
      ["https://localhost.example.test/mcp", false],
    ] as const) {
      await enter("form.address", address);
      expect(risk().includes(t("risk.local")), address).toBe(isLocal);
      expect(risk().includes(t("risk.service")), address).toBe(!isLocal);
    }
  });

  test("an argument and the URL start in plain, a variable and a header as a secret, the server for this project", async () => {
    await openAdd("program");
    await click(press(t("form.addArg")));
    await click(press(t("form.addEnv")));
    expect(must(rowsOf("args")[0]).secret.checked).toBe(false);
    expect(must(rowsOf("env")[0]).secret.checked).toBe(true);
    expect((box("form.all") as HTMLInputElement).checked).toBe(false);
    expect(words()).toContain(t("form.allHelp", { project: "alpha" }));
    await pickKind("service");
    await showOptions();
    await click(press(t("form.addHeader")));
    expect(must(rowsOf("headers")[0]).secret.checked).toBe(true);
    expect((box("form.addressSecret") as HTMLInputElement).checked).toBe(false);
  });
});

describe("T-MCP5-54 every error at its row, all at once", () => {
  test("a service: one press marks every wrong field, counts them and focuses the first", async () => {
    const s = await openAdd("service");
    await enter("form.name", "n".repeat(65));
    await enter("form.address", "ftp://x.example.test/");
    await enter("form.key", "two\nlines\u00E9");
    await showOptions();
    await enter("form.header", "X:Key");
    await addRow("headers", "", { name: "X-Team" });
    await addRow("headers", "v", { name: "" });
    await addRow("headers", "v", { name: "x-team" });
    await click(press(t("form.more")));
    await save();
    await frame();
    expect(marked()).toEqual([
      tooLong(64),
      t("err.badScheme"),
      badChar("<U+00E9>"),
      badChar(":"),
      t("err.secret"),
      t("err.headerName"),
      t("err.headerTwice"),
    ]);
    expect(words()).toContain(t("save.fix", { n: 7 }));
    expect(document.activeElement).toBe(box("form.name"));
    nothingSaved(s);
  });

  test("a character that can't be seen is named by its code, a space too", async () => {
    await openAdd("service");
    await showOptions();
    await enter("form.header", "X Key");
    await enter("form.key", "a\u00A0b");
    await enter("form.address", SITE);
    await enter("form.name", "n");
    await save();
    expect(marked()).toEqual([badChar("<U+00A0>"), badChar("<U+0020>")]);
  });

  test("a program: the same, and an error goes when its own field is right", async () => {
    const s = await openAdd("program");
    await enter("form.command", "a|b");
    await addRow("args", "one\ntwo");
    await addRow("args", "", { secret: true });
    await addRow("env", "v", { name: "" });
    await addRow("env", "v", { name: "Path" });
    await addRow("env", "", { name: "PATH" });
    await addRow("env", "v".repeat(16_385), { name: "A=B" });
    await save();
    const all = [
      t("err.name"),
      badChar("|"),
      badChar("<U+000A>"),
      t("err.secret"),
      t("err.envName"),
      t("err.twice"),
      t("err.secret"),
      badChar("="),
      tooLong(16_384),
    ];
    expect(marked()).toEqual(all);
    expect(words()).toContain(t("save.fix", { n: all.length }));
    await enter("form.command", "npx");
    expect(marked()).toEqual(all.filter((_, i) => i !== 1));
    nothingSaved(s);
  });

  test("a field's limits: the neighbour that is right is taken, the wrong one has its words", async () => {
    const NAME: [string, string | null][] = [
      ["n".repeat(64), null],
      ["\u{1F600}".repeat(64), null],
      ["   ", t("err.name")],
      ["a\u200Bb", badChar("<U+200B>")],
      ["a\tb", badChar("<U+0009>")],
    ];
    const ADDRESS: [string, string | null][] = [
      ["http://localhost:1/mcp", null],
      ["http://[::1]/mcp", null],
      ["HTTPS://Tools.Example.Test", null],
      ["", t("err.address")],
      ["tools.example.test/mcp", t("err.notAnAddress")],
      ["http://tools.example.test/", t("err.needsHttps")],
      ["http://127.0.0.1.example.test/", t("err.needsHttps")],
      ["https://a:b@tools.example.test/", t("err.login")],
      ["https://tools.example.test/#", t("err.fragment")],
      [`https://t.example.test/${"a".repeat(2_048)}`, tooLong(2_048)],
      ["javascript:alert(1)", t("err.badScheme")],
    ];
    for (const [key, rows] of [
      ["form.name", NAME],
      ["form.address", ADDRESS],
    ] as const) {
      const s = await openAdd("service");
      await enter("form.name", "n");
      await enter("form.address", SITE);
      s.d.refuse = { "toolServers.add": refusal("toolServersUnreadable") };
      for (const [value, expected] of rows) {
        await enter(key, value);
        await save();
        expect(marked(), value.slice(0, 40)).toEqual(
          expected === null ? [] : [expected],
        );
      }
      next();
    }
  });

  test("101 rows and a header the key already has are refused, a full path and an empty plain value taken", async () => {
    const s = await openAdd("service");
    await enter("form.name", "n");
    await enter("form.address", SITE);
    await addRow("headers", "v", { name: "AUTHORIZATION" });
    await save();
    expect(marked()).toEqual([t("err.headerTwice")]);
    next();
    const p = await openAdd("program");
    await pasteJson(
      JSON.stringify({
        command: "C:\\Tools\\x.exe",
        args: Array(101).fill(""),
      }),
    );
    await enter("form.name", "n");
    await save();
    expect(words()).toContain(t("err.tooMany"));
    nothingSaved(p);
    await click(press(`${t("form.remove")}: Argument 101`));
    await save();
    expect(sentProgram(p).args).toHaveLength(100);
    nothingSaved(s);
  });
});

describe("T-MCP5-55 Save sends exactly what was entered", () => {
  test("a service with everything, after a program was filled in first", async () => {
    const s = await openAdd("program");
    await enter("form.command", "MARK-1");
    await addRow("args", "MARK-2");
    await pickKind("service");
    await enter("form.name", "Tracker");
    await enter("form.address", `${SITE}?team=1`);
    await click(box("form.addressSecret"));
    await enter("form.key", KEY);
    await addRow("headers", "blue", { name: "X-Team", secret: false });
    await addRow("headers", "gone", { name: "X-Gone" });
    await addRow("headers", "hush", { name: "X-Pass" });
    await click(press(`${t("form.remove")}: X-Gone`));
    await click(box("form.all"));
    await save();
    expect(sentTo(s, "toolServers.add")).toEqual([
      {
        projectId: "p1",
        server: {
          name: "Tracker",
          confirmName: false,
          allProjects: true,
          setup: {
            kind: "service",
            address: `${SITE}?team=1`,
            addressSecret: true,
            keepAddressRest: null,
            header: "Authorization",
            key: { value: KEY },
            headers: [
              { name: "X-Team", value: { text: "blue" } },
              { name: "X-Pass", value: { secret: { value: "hush" } } },
            ],
          },
        },
      },
    ]);
    expect(words(row("added"))).toContain("Tracker");
    expect(sentTo(s, "toolServers.refresh")).toHaveLength(1);
  });

  test("a program with everything, after a service was filled in first; Save twice sends one", async () => {
    const s = await openAdd("service");
    await enter("form.address", "https://mark.example.test/");
    await enter("form.key", KEY);
    await pickKind("program");
    await enter("form.name", "Files");
    await enter("form.command", "npx");
    await addRow("args", "-y");
    await addRow("args", "");
    await addRow("args", "s1", { secret: true });
    await addRow("env", "s2", { name: "TOKEN" });
    await addRow("env", "x y", { name: "MODE", secret: false });
    const answer = s.fr.hold("toolServers.add");
    await save();
    expect(saveButton().disabled).toBe(true);
    await save();
    expect(sentTo(s, "toolServers.add")).toEqual([
      {
        projectId: "p1",
        server: {
          name: "Files",
          confirmName: false,
          allProjects: false,
          setup: {
            kind: "program",
            command: "npx",
            args: [{ text: "-y" }, { text: "" }, { secret: { value: "s1" } }],
            env: [
              { name: "TOKEN", value: { secret: { value: "s2" } } },
              { name: "MODE", value: { text: "x y" } },
            ],
          },
        },
      },
    ]);
    answer.resolve({ serverId: "x" });
    await settle();
    expect(title()).toBe("MCP servers for alpha");
    expect(sentTo(s, "toolServers.refresh")).toEqual([]);
  });

  test("a secret of several lines keeps its lines, or the form says that it can't", async () => {
    const pem = ["-----BEGIN MADE UP-----", "abc", "-----END-----"].join("\n");
    const s = await openAdd("program");
    await enter("form.name", "n");
    await enter("form.command", "npx");
    await addRow("env", "", { name: "CERT" });
    const box = must(must(rowsOf("env")[0]).value);
    act(() => {
      fireEvent.paste(box, { clipboardData: { getData: () => pem } });
    });
    await settle();
    await save();
    const sent = sentTo(s, "toolServers.add")[0]?.server;
    if (sent === undefined) {
      expect(marked()).toHaveLength(1);
    } else {
      expect(sentProgram(s).env[0]?.value).toEqual({ secret: { value: pem } });
    }
  });

  test("a new service's tools are read even when the list's own event comes in between", async () => {
    const s = await openAdd("service");
    await enter("form.name", "Tracker");
    await enter("form.address", SITE);
    const own = s.fr.hold("toolServers.list");
    const events = s.fr.hold("toolServers.list");
    await save();
    await changed(s);
    for (const list of [own, events]) {
      list.resolve({ status: okStatus(), servers: s.d.servers });
      await settle();
    }
    expect(words(row("added"))).toContain("Tracker");
    expect(sentTo(s, "toolServers.refresh")).toHaveLength(1);
  });
});

describe("T-MCP5-56 a pasted block", () => {
  test("a program: filled in, nothing sent, values hidden, and what is open is named without a value", async () => {
    const s = await openAdd("program");
    await pasteJson(
      JSON.stringify({
        mcpServers: {
          files: {
            command: "npx",
            args: ["-y", "${workspaceFolder}/x", "<your-org>"],
            env: { TOKEN: "MARK-1", LATER: "${LATER}" },
            disabled: false,
          },
        },
      }),
    );
    expect(box("form.name").value).toBe("files");
    expect(box("form.command").value).toBe("npx");
    expect(rowsOf("args").map((one) => one.value?.value)).toEqual([
      "-y",
      "./x",
      "<your-org>",
    ]);
    const [token, later] = rowsOf("env");
    expect(token?.secret.checked).toBe(true);
    expect(token?.value?.type).toBe("password");
    expect(token?.value?.value).toBe("MARK-1");
    expect(later?.value?.value).toBe("");
    const told = words(view().querySelector(".notice"));
    expect(told).toContain(t("form.leftEmpty", { fields: "LATER" }));
    expect(told).toContain(t("form.toFill", { fields: "Argument 3" }));
    expect(told).toContain(t("form.unused", { fields: "disabled" }));
    expect(told).toContain("${workspaceFolder}");
    expect(words()).not.toContain("MARK-1");
    expect(has(t("form.fill"))).toBe(false);
    nothingSaved(s);
    await save();
    expect(marked()).toEqual([t("err.secret")]);
  });

  test("a service: the key without its placeholder, further headers open, the old form said", async () => {
    await openAdd("program");
    await pasteJson(
      JSON.stringify({
        type: "sse",
        url: "https://${HOST}/mcp",
        headers: {
          "X-Team": "MARK-2",
          Authorization: "Bearer <token>",
          "X-Org": "MARK-3",
        },
      }),
    );
    expect(box("form.address").value).toBe("https://${HOST}/mcp");
    expect(box("form.key").value).toBe("");
    expect(rowsOf("headers").map((one) => one.name?.value)).toEqual([
      "X-Team",
      "X-Org",
    ]);
    const told = words(view().querySelector(".notice"));
    expect(told).toContain(t("form.leftEmpty", { fields: "Key" }));
    expect(told).toContain(t("form.toFill", { fields: "URL" }));
    expect(told).toContain(t("form.sse"));
    expect(words()).not.toMatch(/MARK-[23]/);
  });

  test("text that can't be read stays in the box, and its fault quotes nothing of it", async () => {
    const s = await openAdd("program");
    for (const bad of [
      '{"env": {"TOKEN": "MARK-1",}}',
      '{"mcpServers": {"a": {"command": 1, "env": {"T": "MARK-1"}}}}',
      `"${"M".repeat(MAX_BLOCK_BYTES)}"`,
    ]) {
      await pasteJson(bad);
      expect(box("form.paste").value).toBe(bad);
      const [fault, ...others] = marked();
      expect(others).toEqual([]);
      expect(must(fault)).not.toMatch(/MARK|MMM/);
    }
    await put(box("form.paste"), '{"command": "npx"}');
    expect(marked()).toEqual([]);
    expect(box("form.command").value).toBe("");
    await click(press(t("form.fill")));
    expect(box("form.command").value).toBe("npx");
    nothingSaved(s);
  });
});

describe("T-MCP5-57 several servers in a block", () => {
  test("all are listed by name without a value, and the one picked fills in the form", async () => {
    await openAdd("program");
    await pasteJson(
      JSON.stringify({
        mcpServers: {
          one: { command: "C:\\x\\a.exe", env: { T: "MARK-1" } },
          "tw\u202Eo": { url: `${SITE}?k=MARK-2`, headers: { A: "MARK-3" } },
        },
      }),
    );
    const list = () => view().querySelector(".choice.stacked");
    expect(words(list())).toContain("one · Program · a.exe");
    expect(words(list())).toContain(
      "tw<U+202E>o · Service · tools.example.test",
    );
    expect(view().outerHTML).not.toMatch(/MARK-/);
    await click(must(list()?.querySelector("input")));
    expect(list()).toBeNull();
    expect(box("form.name").value).toBe("one");
    expect(must(rowsOf("env")[0]).value?.value).toBe("MARK-1");
  });

  test("a look-alike letter in a pasted name is coded in the list", async () => {
    await openAdd("program");
    await pasteJson(
      JSON.stringify({
        mcpServers: {
          Sentry: { command: "a" },
          "\u0405entry": { command: "b" },
        },
      }),
    );
    expect(words(view().querySelector(".choice.stacked"))).toContain(
      "<U+0405>entry",
    );
  });
});

const SAVED = service("s", {
  key: { valueId: "id-key", state: "saved" },
  addressRest: { valueId: "id-rest", state: "saved" },
  headers: [
    { name: "X-Team", value: text("blue") },
    { name: "X-Pass", value: kept("id-pass") },
  ],
});
const SAVED_PROGRAM = program("p", {
  args: [text("-y"), kept("id-arg")],
  env: [{ name: "TOKEN", value: kept("id-env") }],
});

describe("T-MCP5-59 a saved secret stays a secret", () => {
  test("a new name alone sends every saved value as keep, and the page never holds an id", async () => {
    const s = await openEdit(SAVED);
    await showOptions();
    expect(view().outerHTML).not.toMatch(/id-(key|rest|pass)/);
    expect(words()).not.toContain("Bearer");
    expect(words()).toContain(t("edit.saved"));
    await enter("form.name", "other");
    await save();
    expect(sentTo(s, "toolServers.edit")).toEqual([
      {
        serverId: "s",
        base: "hash-of-s",
        server: {
          name: "other",
          confirmName: false,
          allProjects: false,
          setup: {
            kind: "service",
            address: SITE,
            addressSecret: false,
            keepAddressRest: "id-rest",
            header: "Authorization",
            key: { keep: "id-key" },
            headers: [
              { name: "X-Team", value: { text: "blue" } },
              { name: "X-Pass", value: { secret: { keep: "id-pass" } } },
            ],
          },
        },
      },
    ]);
  });

  test("another scheme, host or port sends nothing that was saved, and asks for each secret first", async () => {
    for (const address of [
      "https://tools.example.test.evil.test/mcp",
      "https://tools.example.test:444/mcp",
      "https://sub.tools.example.test/mcp",
      "http://localhost/mcp",
    ]) {
      const s = await openEdit(SAVED);
      await enter("form.address", address);
      expect(words()).toContain(t("edit.restGone"));
      expect(marked()).toEqual([t("edit.host")]);
      await save();
      expect(marked()).toEqual([t("edit.host"), t("err.again")]);
      nothingSaved(s);
      await enter("form.key", KEY);
      await put(must(must(rowsOf("headers")[1]).value), "again");
      await save();
      const sent = sentService(s);
      expect(JSON.stringify(sent)).not.toMatch(/"keep"|id-/);
      expect(sent.keepAddressRest).toBeNull();
      expect(sent.key).toEqual({ value: KEY });
      next();
    }
  });

  test("the same place written otherwise, another path, and the way back keep them", async () => {
    for (const steps of [
      ["HTTPS://TOOLS.example.test:443/mcp"],
      ["https://tools.example.test/other"],
      ["https://evil.example.test/mcp", SITE],
      ["", `${SITE}/`],
    ]) {
      const s = await openEdit(SAVED);
      for (const step of steps) {
        await enter("form.address", step);
      }
      if (steps.at(-1) === SITE) {
        await enter("form.name", "x");
      }
      await save();
      const sent = sentService(s);
      expect(sent.key).toEqual({ keep: "id-key" });
      expect(sent.keepAddressRest).toBe("id-rest");
      expect(sent.headers[1]?.value).toEqual({ secret: { keep: "id-pass" } });
      next();
    }
  });

  test("an unticked saved value starts empty, is asked for, and never goes out as keep in plain", async () => {
    const s = await openEdit(SAVED_PROGRAM);
    await click(must(rowsOf("args")[1]).secret);
    await click(must(rowsOf("env")[0]).secret);
    expect(must(rowsOf("args")[1]).value?.value).toBe("");
    expect(must(rowsOf("env")[0]).value?.value).toBe("");
    await save();
    expect(marked()).toEqual([t("edit.untick"), t("edit.untick")]);
    nothingSaved(s);
    await put(must(must(rowsOf("args")[1]).value), "plain-1");
    await click(must(rowsOf("env")[0]).secret);
    expect(must(rowsOf("env")[0]).value).toBeNull();
    await save();
    expect(sentProgram(s).args).toEqual([{ text: "-y" }, { text: "plain-1" }]);
    expect(sentProgram(s).env).toEqual([
      { name: "TOKEN", value: { secret: { keep: "id-env" } } },
    ]);
  });

  test("a new key, no key and a new value replace the saved ones", async () => {
    const s = await openEdit(SAVED);
    await click(press(t("edit.newKey")));
    expect(document.activeElement).toBe(box("form.key"));
    await save();
    expect(marked()).toEqual([t("err.secret")]);
    await enter("form.key", KEY);
    await showOptions();
    await click(press(`${t("edit.newValue")}: X-Pass`));
    await put(must(must(rowsOf("headers")[1]).value), "fresh");
    await click(press(t("edit.removeRest")));
    await save();
    const sent = sentService(s);
    expect(sent.key).toEqual({ value: KEY });
    expect(sent.headers[1]?.value).toEqual({ secret: { value: "fresh" } });
    expect(sent.keepAddressRest).toBeNull();
    next();
    const none = await openEdit(SAVED);
    await click(press(t("edit.removeKey")));
    await save();
    expect(sentService(none).key).toBeNull();
  });

  test("a saved variable or header that gets another name isn't sent with the old one's value", async () => {
    const wrong: string[] = [];
    for (const [server, list, at, id] of [
      [SAVED_PROGRAM, "env", 0, "id-env"],
      [SAVED, "headers", 1, "id-pass"],
    ] as const) {
      const s = await openEdit(server);
      if (list === "headers") {
        await showOptions();
      }
      await put(must(must(rowsOf(list)[at]).name), "X-Other");
      await save();
      if (JSON.stringify(sentTo(s, "toolServers.edit")).includes(id)) {
        wrong.push(id);
      } else {
        expect(marked()).toEqual([t("err.again")]);
      }
      next();
    }
    expect(wrong).toEqual([]);
  });

  test("another letter case of its name keeps a saved value", async () => {
    const s = await openEdit(SAVED_PROGRAM);
    await put(must(must(rowsOf("env")[0]).name), "Token");
    await save();
    expect(sentProgram(s).env).toEqual([
      { name: "Token", value: { secret: { keep: "id-env" } } },
    ]);
  });

  test("the tick of the URL changed: the saved part isn't kept, and that is said before Save", async () => {
    const s = await openEdit(SAVED);
    await click(box("form.addressSecret"));
    await enter("form.address", "https://tools.example.test/");
    expect(words()).toContain(t("edit.restAgain"));
    await save();
    expect(sentService(s).keepAddressRest).toBeNull();
    expect(sentService(s).key).toEqual({ keep: "id-key" });
    next();
    const hidden = await openEdit(
      service("h", {
        address: "https://tools.example.test/",
        addressSecret: true,
        addressRest: { valueId: "id-rest", state: "saved" },
      }),
    );
    await click(box("form.addressSecret"));
    await save();
    expect(sentService(hidden).addressSecret).toBe(false);
    expect(sentService(hidden).keepAddressRest).toBeNull();
  });

  test("a value svapna lost is asked for, and not sent as keep", async () => {
    const lost: ToolServerSetup = {
      ...SAVED.setup,
      key: { valueId: "id-key", state: "enterAgain" },
    } as ToolServerSetup;
    const s = await openEdit({ ...SAVED, setup: lost });
    await enter("form.name", "x");
    await save();
    expect(marked()).toEqual([t("err.again")]);
    nothingSaved(s);
    await enter("form.key", KEY);
    await save();
    expect(sentService(s).key).toEqual({ value: KEY });
  });
});

const ON_PROGRAM: [string, ToolServerProblem, ServerKey, number][] = [
  ["name", "nameTaken", "err.nameTaken", 0],
  ["command", "notABareNameOrFullPath", "err.path", 1],
  ["args.1", "badCharacter", "err.badCharacterAny", 3],
  ["env.b", "empty", "err.secret", 7],
];

describe("T-MCP5-60 each refusal of the daemon", () => {
  const fill = async (): Promise<Setup5> => {
    const s = await openAdd("program");
    await enter("form.name", "n");
    await enter("form.command", "npx");
    await addRow("args", "one");
    await addRow("args", "two");
    await addRow("env", "1", { name: "A" });
    await addRow("env", "2", { name: "B" });
    return s;
  };

  test("a field's refusal stands at that very row, once, and Save works again", async () => {
    const s = await fill();
    const boxes = () =>
      Array.from(
        view().querySelectorAll<HTMLInputElement>(
          "textarea:not([data-focus=paste]), input[type=password]",
        ),
      );
    for (const [field, problem, key, at] of ON_PROGRAM) {
      s.d.refuse = {
        "toolServers.add": refusal("invalidServer", { field, problem }),
      };
      await save();
      expect(marked(), field).toEqual([t(key)]);
      expect(boxes()[at]?.getAttribute("aria-invalid"), field).toBe("true");
      expect(words()).toContain(t("save.fixOne"));
      expect(saveButton().disabled).toBe(false);
    }
    expect(boxes().map((one) => one.value)).toEqual([
      "n",
      "npx",
      "one",
      "two",
      "A",
      "1",
      "B",
      "2",
    ]);
    s.d.refuse = {};
    await save();
    expect(title()).toBe("MCP servers for alpha");
  });

  test("a service's own refusals stand at the URL, the header and the further header", async () => {
    const s = await openAdd("service");
    await enter("form.name", "n");
    await enter("form.address", SITE);
    await addRow("headers", "1", { name: "X-A" });
    await addRow("headers", "2", { name: "Cookie" });
    for (const [field, problem, key] of [
      ["address", "needsHttps", "err.needsHttps"],
      ["header", "reservedHeader", "err.header"],
      ["headers", "reservedHeader", "err.header"],
      ["headers.cookie", "twice", "err.headerTwice"],
    ] as const) {
      s.d.refuse = {
        "toolServers.add": refusal("invalidServer", { field, problem }),
      };
      await save();
      expect(marked(), field).toEqual([t(key)]);
    }
    expect(rowsOf("headers")[1]?.name?.getAttribute("aria-invalid")).toBe(
      "true",
    );
  });

  test("the others stand by the buttons in their own words, and what was entered stays", async () => {
    const s = await fill();
    const whole = (field: string) =>
      refusal("invalidServer", { field, problem: "tooMany" });
    for (const [no, key] of [
      [whole("servers"), "save.servers"],
      [whole("values"), "save.values"],
      [whole("file"), "save.full"],
      [refusal("toolServersUnreadable"), "save.unreadable"],
      [refusal("keyNotStored"), "save.keyNotStored"],
      [refusal("keyUnavailable"), "save.keyUnavailable"],
      [refusal("toolServersHeld"), "save.held"],
    ] as const) {
      s.d.refuse = { "toolServers.add": no };
      await save();
      expect(words(view().querySelector('[role="alert"]')), key).toContain(
        t(key),
      );
      expect(marked()).toEqual([]);
      expect(saveButton().disabled).toBe(false);
    }
    for (const no of [
      rpcError(-32603),
      refusal("unknownProject"),
      refusal("somethingNew"),
      new RelayFailure(-32000, "The disk is full."),
    ]) {
      s.d.refuse = { "toolServers.add": no };
      await save();
      const line = words(view().querySelector('[role="alert"]'));
      expect(line).not.toBe("");
      expect(line).not.toMatch(/somethingNew|unknownProject|-3\d{4}/);
    }
    expect(box("form.command").value).toBe("npx");
  });

  test("a refusal that says to correct a field always marks one", async () => {
    const s = await openEdit(SAVED_PROGRAM);
    await enter("form.name", "x");
    const unmarked: string[] = [];
    for (const [reason, field] of [
      ["enterKeyAgain", "args.1"],
      ["enterKeyAgain", "env.TOKEN"],
      ["invalidServer", "record"],
    ] as const) {
      s.d.refuse = {
        "toolServers.edit": refusal(reason, {
          field,
          ...(reason === "invalidServer" ? { problem: "tooLong" } : {}),
        }),
      };
      await save();
      const says = words().includes(t("save.fixOne"));
      if (
        says &&
        view().querySelector(".settings-body .field-error") === null
      ) {
        unmarked.push(field);
      }
    }
    expect(unmarked).toEqual([]);
  });

  test("a saved key the daemon can't use is marked at the key", async () => {
    const s = await openEdit(SAVED, {
      refuse: {
        "toolServers.edit": refusal("enterKeyAgain", { field: "key" }),
      },
    });
    await enter("form.name", "x");
    await save();
    expect(sentTo(s, "toolServers.edit")).toHaveLength(1);
    expect(words(view().querySelector(".settings-body"))).toContain(
      t("err.again"),
    );
  });
});

describe("T-MCP5-61 a name that mixes letters", () => {
  test("the letters are shown as codes, the yes sends the same form, and another name asks anew", async () => {
    const mixed = refusal("invalidServer", {
      field: "name",
      problem: "mixedLetters",
      message: "\u0405",
    });
    const s = await openAdd("program", {
      refuse: { "toolServers.add": mixed },
    });
    await enter("form.name", "\u0405entry");
    await enter("form.command", "npx");
    await save();
    expect(marked()).toEqual([t("err.mixed", { chars: "\u0405 (U+0405)" })]);
    await click(box("err.mixedYes"));
    expect(marked()).toEqual([]);
    await enter("form.name", "\u0405entry2");
    expect(view().textContent).not.toContain(t("err.mixedYes"));
    await save();
    await click(box("err.mixedYes"));
    s.d.refuse = {};
    await save();
    expect(
      sentTo(s, "toolServers.add").map(
        (one) => (one.server as NewToolServer).confirmName,
      ),
    ).toEqual([false, false, true]);
  });

  test("a name that stays in an edit is confirmed already; a new one isn't", async () => {
    const s = await openEdit(program("p", {}, { name: "\u0405entry" }));
    await enter("form.command", "node");
    await save();
    expect(lastServer(s).confirmName).toBe(true);
    next();
    const other = await openEdit(program("p", {}, { name: "\u0405entry" }));
    await enter("form.name", "P\u0430y");
    await save();
    expect(lastServer(other).confirmName).toBe(false);
  });
});

describe("T-MCP5-48 odd letters in the form's own labels", () => {
  test("the buttons of a row name a variable with codes, not with the raw text", async () => {
    await openEdit(
      program("p", {
        env: [{ name: "TO\u202EKEN", value: kept("id-env") }],
      }),
    );
    const labels = Array.from(
      view().querySelectorAll("[aria-label]"),
      (el) => el.getAttribute("aria-label") ?? "",
    );
    expect(labels.filter((label) => label.includes("KEN"))).toHaveLength(2);
    expect(labels.join("|")).not.toContain("\u202E");
  });
});

describe("T-MCP5-68 with the keyboard and a screen reader", () => {
  test("adding and removing a row keeps the focus at the rows", async () => {
    await openAdd("program");
    await click(press(t("form.addEnv")));
    expect(document.activeElement).toBe(must(rowsOf("env")[0]).name);
    await click(press(t("form.addEnv")));
    await click(press(t("form.addArg")));
    expect(document.activeElement).toBe(must(rowsOf("args")[0]).value);
    const remove = (at: number) =>
      must(must(rowsOf("env")[at]).el.querySelector(".end button"));
    await click(remove(0));
    expect(document.activeElement).toBe(remove(0));
    await click(remove(0));
    expect(document.activeElement).toBe(press(t("form.addEnv")));
  });

  test("two rows never have controls that sound the same", async () => {
    await openAdd("program");
    await addRow("env", "1", { name: "A" });
    await addRow("env", "2", { name: "B" });
    const [first, second] = rowsOf("env");
    const soundOf = (el: Element) => {
      const own =
        el.getAttribute("aria-label") ??
        words((el as HTMLInputElement).labels?.[0] ?? el);
      const group = el.parentElement?.closest("[role=group], fieldset");
      return `${group?.getAttribute("aria-label") ?? ""} ${own}`;
    };
    const sounds = (el: HTMLElement) =>
      Array.from(el.querySelectorAll("input, textarea, button"), soundOf);
    const both = [...sounds(must(first).el), ...sounds(must(second).el)];
    expect(new Set(both).size).toBe(both.length);
  });

  test("a held change over nothing entered leaves the form usable", async () => {
    const s = await openServers();
    await openForm();
    await push(s, [note("toolServers.changed", heldStatus([]))]);
    await enter("form.name", "n");
    expect(saveButton().disabled).toBe(false);
    await push(s, [conn("connecting")]);
    expect(saveButton().disabled).toBe(true);
    expect(words()).toContain(t("save.offline"));
  });
});
