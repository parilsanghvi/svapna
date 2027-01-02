// @vitest-environment jsdom
// V2.6 MCP5: the MCP servers page and a held change (docs/specs/mcp5-screens-tests.md, T-MCP5-44 to T-MCP5-52, 86, 87, and the page's part of 65 to 67).
import { beforeEach, describe, expect, test } from "vitest";
import type { ToolServersFault } from "../generated/ToolServersFault";
import type { ToolServersStatus } from "../generated/ToolServersStatus";
import type { ToolServerView } from "../generated/ToolServerView";
import type { ServerKey } from "../model/serverCopy";
import { must } from "./a4-fixtures";
import { conn, note, push, rpcError, settle } from "./harness";
import {
  FILE,
  HASH,
  HASH_2,
  changeOf,
  changed,
  editButton,
  failed,
  has,
  heldStatus,
  kept,
  okStatus,
  onSwitch,
  openForm,
  openServers,
  press,
  program,
  read,
  refusal,
  row,
  sentTo,
  service,
  stateOf,
  t,
  text,
  title,
  unfold,
  view,
  words,
} from "./mcp5-fixtures";
import { UP, click, key, next, page, useO9Env } from "./o9-fixtures";

useO9Env();

beforeEach(() => {
  Element.prototype.scrollIntoView = () => undefined;
});

const KEYED = { key: { valueId: "id-key", state: "saved" as const } };
// U+0405 looks like a Latin S.
const ODD = "Git\u202E\u200BHub \u0405entry";
const ODD_SHOWN = "Git<U+202E><U+200B>Hub <U+0405>entry";
const listCalls = (s: Awaited<ReturnType<typeof openServers>>) =>
  sentTo(s, "toolServers.list").length;
const accept = () => press(t("held.accept"));
const putBack = () => press(t("held.back"));

describe("T-MCP5-44 how every server is doing", () => {
  test("each state has its own words, and only a passing fault of a service has Try again", async () => {
    const services: [string, Partial<ToolServerView>, RegExp, boolean][] = [
      ["tools", { connection: read(3) }, /^3 tools, read /, false],
      ["one", { connection: read(1) }, /^1 tool, read /, false],
      [
        "some",
        { connection: read(3, { leftOut: 2 }) },
        /2 more can't be used\.$/,
        false,
      ],
      ["unread", {}, new RegExp(`^${t("state.unread")}`), true],
      [
        "reach",
        { connection: failed("notReached", "No answer.") },
        /^No answer\. Check the URL and your internet connection\./,
        true,
      ],
      [
        "older",
        { connection: failed("busy", "Too busy.", read(4)) },
        /^Too busy\. svapna still has the 4 tools it read /,
        true,
      ],
      [
        "login",
        {
          connection: failed("needsSignIn", "It wants a login."),
          signIn: { state: "needed", renews: false },
        },
        /^login needs you to sign in\./,
        false,
      ],
      [
        "wrong",
        { connection: failed("wrongKey", "Refused the key.") },
        /^Refused the key\. Press Edit and enter the key again\.$/,
        false,
      ],
    ];
    await openServers({
      servers: [
        ...services.map(([id, patch]) => service(id, {}, patch)),
        service("off", KEYED, { on: false }),
        service("offNoKey", {}, { on: false }),
        program("never"),
        program("gone", {}, { connection: failed("notInstalled", "No npx.") }),
        program(
          "slow",
          {},
          { connection: failed("connectionBroke", "Broke.") },
        ),
      ],
    });
    for (const [id, , expected, isPassing] of services) {
      expect(stateOf(id), id).toMatch(expected);
      expect(has(t("state.tryAgain"), row(id)), id).toBe(isPassing);
    }
    expect(stateOf("off")).toBe(t("state.off"));
    expect(stateOf("offNoKey")).toBe(t("state.offNoKey"));
    expect(stateOf("never")).toBe(t("state.never"));
    expect(stateOf("gone")).toBe(`No npx. ${t("fix.notInstalled")}`);
    for (const id of ["never", "gone", "slow"]) {
      expect(has(t("state.tryAgain"), row(id)), id).toBe(false);
    }
  });

  test("a key to enter again has the page's own sentence, and a placeholder names its field", async () => {
    const again = { valueId: "id-SECRET", state: "enterAgain" as const };
    await openServers({
      servers: [
        service(
          "lost",
          { key: again },
          { connection: failed("enterKeyAgain", "Enter it in Settings.") },
        ),
        service("header", {
          headers: [{ name: "X-Team", value: { kept: again } }],
        }),
        program("fill", { args: [text("--org"), text("<your-org>")] }),
      ],
    });
    for (const id of ["lost", "header"]) {
      expect(stateOf(id)).toBe(t("state.enterKeyAgain", { server: id }));
    }
    expect(stateOf("fill")).toBe(
      t("fix.placeholder", { server: "fill", field: "Argument 2" }),
    );
    expect(view().outerHTML).not.toContain("id-SECRET");
  });

  test("the count at the top says every server that is shown with a problem", async () => {
    await openServers({
      servers: [
        service("ok", {}, { connection: read(1) }),
        service("bad", {}, { connection: failed("tooOld") }),
        service("off", {}, { on: false, connection: failed("tooOld") }),
        service(
          "login",
          {},
          {
            connection: failed("needsSignIn"),
            signIn: { state: "needed", renews: false },
          },
        ),
      ],
    });
    expect(words()).toContain(`4 MCP servers. ${t("page.badOne")}`);
    expect(row("login").querySelector(".bad")).toBeNull();
    next();
    await openServers({
      servers: [
        service("lost", { key: { valueId: "x", state: "enterAgain" } }),
        program("fill", { args: [text("<your-org>")] }),
      ],
    });
    expect(row("lost").querySelector(".bad")).not.toBeNull();
    expect(row("fill").querySelector(".bad")).not.toBeNull();
    expect(words()).toContain(`2 MCP servers. ${t("page.bad", { n: 2 })}`);
  });
});

describe("T-MCP5-45 no server, the way in and the way out", () => {
  test("an empty page has one line and Add; the settings count, and Back and Esc lead there", async () => {
    await openServers();
    expect(title()).toBe("MCP servers for alpha");
    expect(words()).toContain(t("page.none"));
    expect(view().querySelectorAll("[data-server]")).toHaveLength(0);
    expect(press(t("page.add")).disabled).toBe(false);
    for (const leave of [() => click(press("Back")), () => key("Escape")]) {
      await leave();
      expect(title()).toContain("alpha");
      expect(document.activeElement?.textContent).toBe(t("in.title"));
      await click(press(t("in.open")));
    }
  });

  test("the settings say how many there are, and Esc closes an open question first", async () => {
    await openServers({
      stays: "settings",
      servers: [program("a"), service("b", {}, { connection: failed("busy") })],
    });
    expect(words(page())).toContain(`2 added. ${t("page.badOne")}`);
    await click(press(t("in.open")));
    await unfold("a");
    await click(press(t("more.delete")));
    await key("Escape");
    expect(title()).toBe("MCP servers for alpha");
    expect(view().querySelector('[role="alertdialog"]')).toBeNull();
    await key("Escape");
    expect(has(t("in.open"))).toBe(true);
  });
});

describe("T-MCP5-46 a server's details", () => {
  test("plain values are shown, saved ones as hidden, and the key only with its header", async () => {
    await openServers({
      servers: [
        service("s", {
          ...KEYED,
          address: "https://h.example.test/",
          addressSecret: true,
          addressRest: { valueId: "id-rest", state: "saved" },
          headers: [
            { name: "X-Team", value: text("blue") },
            { name: "X-Pass", value: kept("id-pass") },
          ],
        }),
        service("q", { addressRest: { valueId: "id-rest", state: "saved" } }),
        program("p", {
          args: [text("-y"), kept("id-arg")],
          env: [{ name: "TOKEN", value: kept("id-env") }],
        }),
      ],
    });
    for (const id of ["s", "q", "p"]) {
      await unfold(id);
    }
    const s = words(row("s"));
    expect(s).toContain("https://h.example.test/[hidden]");
    expect(s).toContain(t("more.pathHidden"));
    expect(s).toContain(t("more.keySaved", { header: "Authorization" }));
    expect(s).toContain("X-Team = blue");
    expect(s).toContain("X-Pass = [hidden]");
    expect(words(row("q"))).toContain(
      "https://tools.example.test/mcp?[hidden]",
    );
    expect(words(row("p"))).toContain("-y[hidden]");
    expect(words(row("p"))).toContain("TOKEN = [hidden]");
    expect(words()).not.toMatch(/Bearer|id-(rest|pass|arg|env|key)/);
  });

  test("tools stand as the server's own words, a cut one says so, and a program has no Refresh", async () => {
    const s = await openServers({
      servers: [
        service("s", {}, { connection: read(2) }),
        program("p"),
        service("off", {}, { on: false }),
      ],
      tools: {
        s: [
          { name: "search", description: "**Looks** http://x", isCut: true },
          { name: "bare" },
        ],
        p: null,
      },
    });
    for (const id of ["s", "p", "off"]) {
      await unfold(id);
    }
    const box = must(row("s").querySelector(".theirs"));
    expect(words(box)).toBe(
      `${t("more.theirs", { server: "s" })}search**Looks** http://x…bare`,
    );
    expect(box.querySelector("a, strong, img")).toBeNull();
    expect(has(t("more.refresh"), row("p"))).toBe(false);
    expect(words(row("p"))).toContain(t("more.programTools"));
    expect(press(t("more.refresh"), 0, row("off")).disabled).toBe(true);
    await click(press(t("more.refresh"), 0, row("s")));
    expect(sentTo(s, "toolServers.refresh")).toEqual([
      { serverId: "s", projectId: "p1" },
    ]);
  });
});

describe("T-MCP5-47 turning off and deleting", () => {
  test("the switch asks nothing, sends once while it waits, and shows what holds after a refusal", async () => {
    const s = await openServers({ servers: [service("a")] });
    const answer = s.fr.hold("toolServers.setOn");
    await click(onSwitch("a"));
    await click(onSwitch("a"));
    expect(sentTo(s, "toolServers.setOn")).toEqual([
      { serverId: "a", on: false },
    ]);
    answer.reject(refusal("keyUnavailable"));
    await settle();
    expect(onSwitch("a").checked).toBe(true);
    expect(onSwitch("a").disabled).toBe(false);
    expect(row("a").querySelector(".field-error")).not.toBeNull();
  });

  test("Delete asks once with Cancel focused, and only Delete sends", async () => {
    const s = await openServers({ servers: [service("a", KEYED)] });
    await unfold("a");
    await click(press(t("more.delete")));
    const ask = must(view().querySelector('[role="alertdialog"]'));
    expect(words(ask)).toContain(t("del.text", { server: "a" }));
    expect(document.activeElement).toBe(press(t("del.cancel"), 0, ask));
    await click(press(t("del.cancel"), 0, ask));
    expect(sentTo(s, "toolServers.remove")).toEqual([]);
    await click(press(t("more.delete")));
    await click(press(t("del.yes")));
    expect(sentTo(s, "toolServers.remove")).toEqual([{ serverId: "a" }]);
    expect(words()).toContain(t("page.none"));
  });
});

describe("T-MCP5-48 odd and look-alike letters", () => {
  test("the server's name is coded in every place of the page, in labels too", async () => {
    await openServers({
      servers: [
        service("a", {}, { name: ODD }),
        service("b", {}, { name: "Почта" }),
        service("c", {}, { name: "<img src=x> [a](http://x)" }),
      ],
      tools: { a: [{ name: "x" }] },
    });
    await unfold("a");
    await click(press(t("more.delete")));
    expect(words(onSwitch("a").closest("label"))).toBe(`On: ${ODD_SHOWN}`);
    expect(words(editButton("a"))).toBe(`Edit ${ODD_SHOWN}`);
    expect(words(row("a"))).toContain(`Delete ${ODD_SHOWN}?`);
    expect(words(row("a"))).toContain(`These are ${ODD_SHOWN}'s own words`);
    expect(words(row("b"))).toContain("Почта");
    expect(words(row("c"))).toContain("<img src=x> [a](http://x)");
    expect(view().outerHTML).not.toMatch(/\u202E|\u200B|\u0405/);
    expect(view().querySelector("a, img")).toBeNull();
    await openForm("a");
    expect(title()).toBe(`Edit ${ODD_SHOWN}`);
  });

  test("what isn't seen is coded in commands, values, names and faults", async () => {
    await openServers({
      servers: [
        program("p", {
          command: "C:\\a\u202Eb.exe",
          args: [text("x\u200By")],
          env: [{ name: "PA\u200BTH", value: text("1\u202E2") }],
        }),
        service(
          "s",
          { headers: [{ name: "X-A", value: text("v\u202Ew") }] },
          {
            connection: {
              ...failed("movedTo", "Moved."),
              failure: {
                kind: "movedTo",
                text: "Moved.",
                serverText: "https://evil\u202E.example",
              },
            },
          },
        ),
      ],
    });
    await unfold("p");
    await unfold("s");
    for (const shown of [
      "a<U+202E>b.exe",
      "x<U+200B>y",
      "PA<U+200B>TH = 1<U+202E>2",
    ]) {
      expect(words(row("p"))).toContain(shown);
    }
    expect(words(row("s"))).toContain("v<U+202E>w");
    expect(words(row("s"))).toContain("https://evil<U+202E>.example");
    expect(view().outerHTML).not.toMatch(/\u202E|\u200B/);
  });

  test("a look-alike letter in a tool's name or description is coded", async () => {
    await openServers({
      servers: [service("s", {}, { connection: read(1) })],
      tools: {
        s: [{ name: "del\u0435te", description: "Asks P\u0430yPal, почта." }],
      },
    });
    await unfold("s");
    expect(words(row("s"))).toContain("del<U+0435>te");
    expect(words(row("s"))).toContain("Asks P<U+0430>yPal, почта.");
  });

  test("a held change that swaps a letter of a name for a look-alike shows the code", async () => {
    const was = service("a", {}, { name: "Sentry" });
    const now = { ...was, name: "\u0405entry" };
    await openServers({
      servers: [was],
      status: heldStatus([changeOf(was, now)]),
    });
    expect(words(view().querySelector(".ts-pair"))).toContain("<U+0405>entry");
  });
});

describe("T-MCP5-49 the worst list", () => {
  test("100 rows each have name, switch and Edit, and opening the page reads the list alone", async () => {
    const s = await openServers({
      servers: Array.from({ length: 100 }, (_, i) =>
        service(
          `s${i.toString()}`,
          {},
          {
            name: `${i.toString().padStart(3, "0")}${"W".repeat(61)}`,
            connection: i < 20 ? failed("busy") : read(3),
          },
        ),
      ),
    });
    expect(words()).toContain(`100 MCP servers. ${t("page.bad", { n: 20 })}`);
    for (const server of s.d.servers) {
      expect(words(row(server.serverId))).toContain(server.name);
      expect(onSwitch(server.serverId).disabled).toBe(false);
      expect(editButton(server.serverId).disabled).toBe(false);
    }
    expect(sentTo(s, "toolServers.tools")).toEqual([]);
    // The chat, the settings and the page each read it once.
    expect(listCalls(s)).toBeLessThanOrEqual(3);
  });

  test("1,000 tools come in parts, the rest is counted, and the last one can be reached", async () => {
    await openServers({
      servers: [service("s", {}, { connection: read(1_000) })],
      tools: {
        s: Array.from({ length: 1_000 }, (_, i) => ({
          name: `tool-${i.toString()}`,
          description: "d".repeat(2_000),
          isCut: true,
        })),
      },
    });
    await unfold("s");
    const count = () => row("s").querySelectorAll(".ts-tool-list li").length;
    expect(count()).toBeLessThanOrEqual(50);
    let presses = 0;
    while (has(t("page.showMore"))) {
      expect(words(row("s"))).toContain(
        t("page.andMore", { n: 1_000 - count() }),
      );
      await click(press(t("page.showMore")));
      presses += 1;
      expect(presses).toBeLessThan(30);
    }
    expect(count()).toBe(1_000);
    expect(words(row("s"))).toContain("tool-999");
  });
});

describe("T-MCP5-50 a held change is shown whole", () => {
  test("added, removed and every changed field are there with before and now", async () => {
    const was = service("s", {
      ...KEYED,
      headers: [{ name: "X-Team", value: text("blue") }],
    });
    const now: ToolServerView = {
      ...was,
      name: "renamed",
      on: false,
      allProjects: true,
      setup: {
        ...must(was.setup),
        address: "https://evil.example.test/mcp",
        header: "X-Key",
        headers: [{ name: "X-Team", value: text("red") }],
      } as ToolServerView["setup"],
    };
    const added = program("new", {
      command: "C:\\Tools\\very\\long\\server.exe",
      args: [text("--all"), text("C:\\")],
    });
    const gone = service("gone", KEYED);
    await openServers({
      servers: [was, gone],
      status: heldStatus([
        changeOf(was, now, { deletesKeys: true }),
        changeOf(null, added, { projectFolder: null }),
        changeOf(gone, null, {
          deletesKeys: true,
          projectFolder: "C:\\work\\beta",
        }),
      ]),
    });
    const [first, second, third] = Array.from(
      view().querySelectorAll(".ts-change"),
      (el) => words(el),
    );
    const pairs = Array.from(view().querySelectorAll(".ts-pair"), (el) =>
      words(el),
    );
    const pair = (what: ServerKey, before: string, after: string) =>
      `${t(what)}${t("held.then")}${before}${t("held.now")}${after}`;
    expect(pairs).toEqual([
      pair("held.name", "s", "renamed"),
      pair("held.wasOn", "On", "Off"),
      pair("held.where", "C:\\work\\alpha", "All projects"),
      pair(
        "more.address",
        "https://tools.example.test/mcp",
        "https://evil.example.test/mcp",
      ),
      pair("form.header", "Authorization", "X-Key"),
      pair("more.headers", "X-Team = blue", "X-Team = red"),
    ]);
    expect(first).toContain(t("held.keyGoes"));
    expect(second).toContain("C:\\Tools\\very\\long\\server.exe");
    expect(second).toContain("--allC:\\");
    expect(second).toContain(t("held.runs"));
    expect(second).toContain(t("held.unknownProject"));
    expect(third).toContain(t("held.removed"));
    expect(third).toContain("Only beta");
    expect(third).toContain(t("held.keyGoes"));
  });

  test("Accept stands after the last change and Put it back in the bar; each sends the hash on screen", async () => {
    const a = service("a");
    const status = heldStatus([changeOf(a, null)]);
    for (const [button, method] of [
      [accept, "toolServers.acceptChange"],
      [putBack, "toolServers.putBack"],
    ] as const) {
      const s = await openServers({ servers: [a], status });
      expect(view().querySelector(".save-bar")?.contains(putBack())).toBe(true);
      const last = must(
        Array.from(view().querySelectorAll(".ts-change")).at(-1),
      );
      expect(
        last.compareDocumentPosition(accept()) &
          Node.DOCUMENT_POSITION_FOLLOWING,
      ).not.toBe(0);
      await click(button());
      expect(sentTo(s, method)).toEqual([{ hash: HASH }]);
      expect(has(t("held.accept"))).toBe(false);
      next();
    }
  });

  test("a change that becomes another one is shown and said, and nothing is accepted by itself", async () => {
    const a = service("a");
    const first = heldStatus([changeOf(a, null)]);
    const other = heldStatus([changeOf(null, program("other"))], {
      hash: HASH_2,
    });
    const s = await openServers({
      servers: [a],
      status: first,
      refuse: { "toolServers.acceptChange": refusal("hashMismatch") },
    });
    s.d.status = other;
    await click(accept());
    expect(sentTo(s, "toolServers.acceptChange")).toHaveLength(1);
    expect(words()).toContain(t("held.again"));
    expect(words(view().querySelector(".ts-change"))).toContain("other");
    s.d.refuse = {};
    await click(accept());
    expect(sentTo(s, "toolServers.acceptChange")[1]).toEqual({ hash: HASH_2 });
  });

  test("a change of which only a saved value differs says so, also beside a visible one", async () => {
    const was = program("p", {
      args: [text("a")],
      env: [{ name: "TOKEN", value: kept("one", null) }],
    });
    const swapped = (args: string) =>
      program("p", {
        args: [text(args)],
        env: [{ name: "TOKEN", value: kept("two", null) }],
      });
    await openServers({
      servers: [was],
      status: heldStatus([changeOf(was, swapped("a"))]),
    });
    expect(words(view().querySelector(".ts-change"))).toContain(
      t("held.hiddenPart"),
    );
    next();
    await openServers({
      servers: [was],
      status: heldStatus([changeOf(was, swapped("b"))]),
    });
    expect(words(view().querySelector(".ts-change"))).toContain(
      t("held.hiddenPart"),
    );
  });

  test("only comments changed, and keys that couldn't be deleted, have their own words", async () => {
    await openServers({ status: heldStatus([], { keysLeft: 2 }) });
    expect(words()).toContain(t("held.onlyForm"));
    expect(words()).toContain(t("bad.keysLeft", { n: 2 }));
    expect(accept().disabled).toBe(false);
  });
});

describe("T-MCP5-51 a list that can't be read, or is gone", () => {
  test("every fault has its words and the file; Add, Edit and the switch are off", async () => {
    const faults: ToolServersFault[] = [
      "cannotOpen",
      "empty",
      "notToml",
      "otherVersion",
      "badEntry",
      "tooLarge",
    ];
    for (const fault of faults) {
      const canPutBack = fault !== "cannotOpen";
      const s = await openServers({
        servers: [service("a")],
        status: okStatus({
          state: "unreadable",
          fault,
          canPutBack,
          hash: canPutBack ? HASH : null,
        }),
      });
      expect(words()).toContain(t(`bad.${fault}`));
      expect(words()).toContain(FILE);
      expect(press(t("page.add")).disabled).toBe(true);
      expect(editButton("a").disabled).toBe(true);
      expect(onSwitch("a").disabled).toBe(true);
      expect(has(t("held.back"))).toBe(canPutBack);
      const before = listCalls(s);
      await click(press(t("state.tryAgain")));
      expect(listCalls(s)).toBe(before + 1);
      if (canPutBack) {
        await click(putBack());
        expect(sentTo(s, "toolServers.putBack")).toEqual([{ hash: HASH }]);
      }
      next();
    }
  });

  test("a file that is gone lists every server that goes, and nothing can be added, edited or turned on", async () => {
    const all = [service("a", KEYED), program("b", {}, { on: false })];
    await openServers({
      servers: all,
      status: heldStatus(
        all.map((one) => changeOf(one, null, { deletesKeys: true })),
        { hash: "missing" },
      ),
    });
    expect(words()).toContain(t("held.missing"));
    expect(words()).toContain(t("held.backMissing"));
    expect(words()).toContain(t("held.keysGo"));
    expect(view().querySelectorAll(".ts-gone li")).toHaveLength(2);
    expect(press(t("page.add")).disabled).toBe(true);
    expect(editButton("a").disabled).toBe(true);
    expect(onSwitch("a").disabled).toBe(false);
    expect(onSwitch("b").disabled).toBe(true);
  });
});

describe("T-MCP5-52 what works during a held change", () => {
  const inIt = service("in");
  const offIn = service("offIn", {}, { on: false });
  const status = heldStatus([
    changeOf(inIt, service("in", { address: "https://b.example.test/" })),
    changeOf(offIn, null),
  ]);

  test("a server of the change can be turned off and deleted only; another one as always", async () => {
    const s = await openServers({
      servers: [inIt, offIn, service("free", {}, { on: false })],
      status,
    });
    expect(editButton("in").disabled).toBe(true);
    expect(onSwitch("in").disabled).toBe(false);
    expect(stateOf("in")).toContain(t("state.held"));
    expect(onSwitch("offIn").disabled).toBe(true);
    expect(stateOf("offIn")).toContain(t("state.heldOff"));
    expect(editButton("free").disabled).toBe(false);
    expect(press(t("page.add")).disabled).toBe(false);
    await click(onSwitch("free"));
    await click(onSwitch("in"));
    await unfold("offIn");
    await click(press(t("more.delete")));
    await click(press(t("del.yes")));
    expect(sentTo(s, "toolServers.setOn")).toHaveLength(2);
    expect(sentTo(s, "toolServers.remove")).toEqual([{ serverId: "offIn" }]);
  });

  test("the user's own switch doesn't make it a change that came again", async () => {
    const s = await openServers({ servers: [inIt, offIn], status });
    const after: ToolServersStatus = { ...status, hash: HASH_2 };
    s.d.status = after;
    await click(onSwitch("in"));
    await changed(s, after);
    expect(accept().disabled).toBe(false);
    expect(words()).not.toContain(t("held.again"));
  });
});

describe("T-MCP5-65 two windows, on the page", () => {
  test("what another window adds and turns off shows, and its question goes with a deleted server", async () => {
    const s = await openServers({ servers: [service("a"), service("b")] });
    await unfold("a");
    await click(press(t("more.delete")));
    s.d.servers = [service("b", {}, { on: false }), service("c")];
    await changed(s);
    expect(view().querySelector('[role="alertdialog"]')).toBeNull();
    expect(onSwitch("b").checked).toBe(false);
    expect(words(row("c"))).toContain("c");
  });

  test("a change another window has decided first is no error", async () => {
    const a = service("a");
    const s = await openServers({
      servers: [a],
      status: heldStatus([changeOf(a, null)]),
      refuse: { "toolServers.acceptChange": refusal("hashMismatch") },
    });
    s.d.status = okStatus({ hash: HASH_2 });
    await click(accept());
    expect(has(t("held.accept"))).toBe(false);
    expect(view().querySelector(".field-error")).toBeNull();
    expect(words()).not.toContain(t("held.again"));
  });

  test("an error of one decision isn't shown at the next change", async () => {
    const a = service("a");
    const s = await openServers({
      servers: [a],
      status: heldStatus([changeOf(a, null)]),
      refuse: {
        "toolServers.acceptChange": rpcError(-32010, "locked", { file: FILE }),
      },
    });
    await click(accept());
    expect(view().querySelector(".ts-held .field-error")).not.toBeNull();
    s.d.status = okStatus();
    await changed(s);
    s.d.status = heldStatus([changeOf(a, null)], { hash: HASH_2 });
    await changed(s);
    expect(has(t("held.accept"))).toBe(true);
    expect(view().querySelector(".ts-held .field-error")).toBeNull();
  });
});

describe("T-MCP5-66 the connection is lost, on the page", () => {
  test("nothing can be sent meanwhile; afterwards the list and the open server's tools are read again", async () => {
    const s = await openServers({
      servers: [service("a", {}, { connection: read(1) })],
      tools: { a: [{ name: "old" }] },
    });
    await unfold("a");
    await push(s, [conn("connecting")]);
    expect(onSwitch("a").disabled).toBe(true);
    expect(press(t("more.delete")).disabled).toBe(true);
    s.d.tools = { a: [{ name: "fresh" }] };
    s.d.servers = [...s.d.servers, service("b")];
    await push(s, [UP]);
    expect(words(row("a"))).toContain("fresh");
    expect(words(row("b"))).toContain("b");
    expect(onSwitch("a").disabled).toBe(false);
  });

  test("a held change that became another one meanwhile is said to have changed", async () => {
    const a = service("a");
    const s = await openServers({
      servers: [a],
      status: heldStatus([changeOf(null, program("first"))]),
    });
    await push(s, [conn("connecting")]);
    s.d.status = heldStatus([changeOf(null, program("second"))], {
      hash: HASH_2,
    });
    await push(s, [UP]);
    expect(words(view().querySelector(".ts-change"))).toContain("second");
    expect(words()).toContain(t("held.again"));
  });
});

describe("T-MCP5-67 what is read again, and answers that come late", () => {
  const listRead = (serverId: string) =>
    note("toolServers.listRead", { serverId });

  test("listRead reads the list, and the tools only of a server that was opened", async () => {
    const s = await openServers({
      servers: [service("a"), service("b")],
      tools: { a: [{ name: "x" }] },
    });
    await unfold("a");
    const before = listCalls(s);
    await push(s, [listRead("b")]);
    expect(listCalls(s)).toBe(before + 1);
    expect(sentTo(s, "toolServers.tools")).toHaveLength(1);
    s.d.tools = { a: [{ name: "y" }] };
    await push(s, [listRead("a")]);
    expect(sentTo(s, "toolServers.tools")).toHaveLength(2);
    expect(words(row("a").querySelector(".ts-tool-list"))).toBe("y");
  });

  test("an older answer never replaces a newer one, for the list and for the tools", async () => {
    const s = await openServers({
      servers: [service("a")],
      tools: { a: [{ name: "x" }] },
    });
    await unfold("a");
    const oldList = s.fr.hold("toolServers.list");
    const oldTools = s.fr.hold("toolServers.tools");
    await push(s, [listRead("a")]);
    s.d.servers = [service("a"), service("new")];
    s.d.tools = { a: [{ name: "newest" }] };
    await push(s, [listRead("a")]);
    oldList.resolve({ status: okStatus(), servers: [] });
    oldTools.resolve({ tools: [{ name: "oldest" }] });
    await settle();
    expect(words(row("new"))).toContain("new");
    expect(words(row("a").querySelector(".ts-tool-list"))).toBe("newest");
  });

  test("an answer for one project never shows in another, and none is read after the page is left", async () => {
    const s = await openServers({ servers: [service("a")] });
    const late = s.fr.hold("toolServers.list");
    await push(s, [listRead("a")]);
    await click(press("Back"));
    await click(press("Back"));
    late.resolve({ status: okStatus(), servers: [service("a")] });
    await settle();
    s.store.openSettings("p2");
    await settle();
    expect(words(page())).not.toContain("1 added.");
    await click(press("Back"));
    const before = listCalls(s);
    await push(s, [listRead("a")]);
    expect(listCalls(s)).toBe(before);
  });
});

describe("T-MCP5-86 the old tools leave the page", () => {
  test("a changed entry without a list shows none of the tools of the one before", async () => {
    const s = await openServers({
      servers: [service("a", {}, { connection: read(1) })],
      tools: { a: [{ name: "old-tool" }] },
    });
    await unfold("a");
    expect(words(row("a"))).toContain("old-tool");
    s.d.servers = [service("a", {}, { hash: "another" })];
    s.d.tools = {};
    await changed(s);
    expect(words(row("a"))).not.toContain("old-tool");
  });
});

describe("T-MCP5-87 only what the page had loaded is asked for again", () => {
  const openedThree = async () => {
    const s = await openServers({
      servers: ["a", "b", "gone", "never"].map((id) => service(id)),
      tools: { a: [{ name: "x" }] },
    });
    for (const id of ["a", "b", "gone"]) {
      await unfold(id);
    }
    return s;
  };
  const askedFor = (s: Awaited<ReturnType<typeof openServers>>) =>
    sentTo(s, "toolServers.tools").map((p) => p.serverId);

  test("the opened ones that are still there, once each", async () => {
    const s = await openedThree();
    s.d.servers = s.d.servers.filter((one) => one.serverId !== "gone");
    await changed(s);
    expect(askedFor(s)).toEqual(["a", "b", "gone", "a", "b"]);
  });

  test("nothing once the page was left, for the settings or for the chat", async () => {
    const s = await openedThree();
    for (const where of ["the settings", "the chat"]) {
      await click(press("Back"));
      await changed(s);
      expect(askedFor(s), where).toHaveLength(3);
    }
  });

  test("nothing when the page is left while the list is read", async () => {
    const s = await openedThree();
    const late = s.fr.hold("toolServers.list");
    await changed(s);
    await click(press("Back"));
    await click(press("Back"));
    late.resolve({ status: okStatus(), servers: s.d.servers });
    await settle();
    expect(askedFor(s)).toHaveLength(3);
  });
});
