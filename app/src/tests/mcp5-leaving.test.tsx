// @vitest-environment jsdom
// V2.6 MCP5: what is entered stays in the form, and no way out loses it without a question (docs/specs/mcp5-screens-tests.md, T-MCP5-58 and T-MCP5-62 to T-MCP5-66).
import { fireEvent } from "@testing-library/react";
import { beforeEach, describe, expect, test } from "vitest";
import { must } from "./a4-fixtures";
import { conn, disconnected, push, settle } from "./harness";
import {
  HASH,
  HASH_2,
  KEY,
  SITE,
  type Setup5,
  addRow,
  box,
  changeOf,
  changed,
  editButton,
  enter,
  has,
  heldStatus,
  kept,
  lastServer,
  marked,
  notOutside,
  nothingSaved,
  nowhere,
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
  question,
  refusal,
  row,
  rowsOf,
  save,
  saveButton,
  sentTo,
  service,
  t,
  text,
  title,
  view,
  watchConsole,
  words,
} from "./mcp5-fixtures";
import {
  UP,
  button,
  chatRow,
  click,
  gear,
  key,
  next,
  useO9Env,
} from "./o9-fixtures";

useO9Env(["pick_folder"]);

beforeEach(() => {
  Element.prototype.scrollIntoView = () => undefined;
});

const NEW_FOLDER = "C:\\work\\new";
const sidebar = () => must(document.querySelector("nav.sidebar"));
const inSidebar = (name: string) =>
  must(
    Array.from(sidebar().querySelectorAll("button")).find((one) =>
      one.textContent.trim().startsWith(name),
    ),
  );
const kindOf = (s: Setup5) => s.store.getSnapshot().mainView.kind;
const picks = (s: Setup5) => s.fr.commands("pick_folder").length;

async function ctrlN(): Promise<void> {
  fireEvent.keyDown(document.body, { key: "n", ctrlKey: true });
  await settle();
}

async function escape(): Promise<void> {
  (document.activeElement as HTMLElement | null)?.blur();
  await key("Escape");
}

// Every way out of the form, and how to see that it was gone.
const WAYS: [string, () => Promise<void>, (s: Setup5) => void][] = [
  ["Back", () => click(press("Back")), onList],
  ["Esc", escape, onList],
  ["Cancel", () => click(press(t("save.cancel"))), onList],
  [
    "another chat",
    () => click(chatRow("c2")),
    (s) => {
      expect(kindOf(s)).toBe("chat");
      expect(s.store.getSnapshot().openChatId).toBe("c2");
    },
  ],
  [
    "New chat",
    () => click(inSidebar("New chat")),
    (s) => {
      expect(picks(s)).toBe(1);
    },
  ],
  [
    "Ctrl+N",
    ctrlN,
    (s) => {
      expect(picks(s)).toBe(1);
    },
  ],
  [
    "Ctrl+Shift+N",
    async () => {
      fireEvent.keyDown(document.body, {
        key: "N",
        ctrlKey: true,
        shiftKey: true,
      });
      await settle();
    },
    (s) => {
      expect(kindOf(s)).toBe("chat");
    },
  ],
  [
    "the gear",
    () => click(gear("beta")),
    (s) => {
      expect(s.store.getSnapshot().mainView).toEqual({
        kind: "settings",
        projectId: "p2",
      });
    },
  ],
  [
    "its own gear",
    () => click(gear("alpha")),
    (s) => {
      expect(kindOf(s)).toBe("settings");
    },
  ],
  [
    "Memory",
    () => click(inSidebar("Memory")),
    (s) => {
      expect(kindOf(s)).toBe("memory");
    },
  ],
  [
    "Search all chats",
    async () => {
      fireEvent.keyDown(document.body, { key: "k", ctrlKey: true });
      await settle();
      await put(
        must(document.querySelector<HTMLInputElement>(".palette input")),
        "retry",
      );
      await click(must(document.querySelector('.palette [id$="-search"]')));
    },
    (s) => {
      expect(kindOf(s)).toBe("search");
    },
  ],
];

function onList(s: Setup5): void {
  expect(kindOf(s)).toBe("servers");
  expect(title()).toBe("MCP servers for alpha");
}

const canCreate = (s: Setup5): void => {
  s.fr.folder = NEW_FOLDER;
  s.fr.on("chat.create", () => ({ chatId: "c2" }));
  s.fr.on("chat.search", () => ({
    chats: [],
    cut: false,
    unread: 0,
    stopped: false,
  }));
};

const SAVED = service("s", {
  key: { valueId: "id-key", state: "saved" },
  headers: [{ name: "X-Team", value: text("blue") }],
});

describe("T-MCP5-62 every way out asks once", () => {
  test.each(WAYS)(
    "%s: Stay is focused and keeps everything, Esc stays, Leave goes there once",
    async (_, go, there) => {
      const s = await openAdd("service");
      canCreate(s);
      await enter("form.name", "n");
      await enter("form.key", KEY);
      for (const stay of [
        () => click(press(t("leave.stay"))),
        () => key("Escape"),
      ]) {
        await go();
        expect(words(question())).toContain(t("leave.text"));
        expect(document.activeElement).toBe(press(t("leave.stay")));
        expect(picks(s)).toBe(0);
        await stay();
        expect(question()).toBeNull();
        expect(kindOf(s)).toBe("servers");
        expect(box("form.name").value).toBe("n");
        expect(box("form.key").value).toBe(KEY);
      }
      await go();
      await click(press(t("leave.leave")));
      there(s);
      nothingSaved(s);
      nowhere(s, [KEY]);
    },
  );

  test("each kind of input counts, in a new server and in a saved one", async () => {
    const inputs: [string, () => Promise<void>][] = [
      ["a tick", () => click(box("form.all"))],
      ["a letter", () => enter("form.name", "x")],
      ["a new row", () => click(press(t("form.addArg")))],
    ];
    const inEdit: typeof inputs = [
      ...inputs.slice(0, 2),
      ["a removed row", () => click(press(`${t("form.remove")}: X-Team`))],
      ["the key given up", () => click(press(t("edit.newKey")))],
      ["the key removed", () => click(press(t("edit.removeKey")))],
      ["the URL's tick", () => click(box("form.addressSecret"))],
    ];
    for (const [isEdit, all] of [
      [false, inputs],
      [true, inEdit],
    ] as const) {
      for (const [name, input] of all) {
        await openServers({ servers: [SAVED] });
        await openForm(isEdit ? "s" : null);
        if (name === "a removed row") {
          await click(press(t("form.more")));
        }
        await input();
        await click(press("Back"));
        expect(question(), name).not.toBeNull();
        next();
      }
    }
  });

  test("JSON in the box that isn't in the form yet counts too", async () => {
    const open: string[] = [];
    for (const [name, input] of [
      ["typed", () => put(box("form.paste"), '{"command": "npx"')],
      ["broken", () => pasteJson('{"command": "npx",}')],
      [
        "several",
        () =>
          pasteJson(
            JSON.stringify({
              mcpServers: { a: { command: "a" }, b: { command: "b" } },
            }),
          ),
      ],
    ] as const) {
      await openAdd("program");
      await input();
      await click(press("Back"));
      if (question() === null) {
        open.push(name);
      }
      next();
    }
    expect(open).toEqual([]);
  });

  test("a new chat that isn't made after all leaves the form guarded as before", async () => {
    const s = await openAdd("service");
    s.fr.folder = null;
    await enter("form.key", KEY);
    await click(inSidebar("New chat"));
    await click(press(t("leave.leave")));
    expect(picks(s)).toBe(1);
    if (kindOf(s) === "servers" && has(t("save.save"))) {
      await click(chatRow("c2"));
      expect(kindOf(s)).toBe("servers");
      expect(question()).not.toBeNull();
    }
  });

  test("New chat while svapna reconnects doesn't take the guard away", async () => {
    const s = await openAdd("service");
    await enter("form.key", KEY);
    await push(s, [conn("connecting")]);
    await ctrlN();
    if (question() !== null) {
      await click(press(t("leave.leave")));
    }
    if (kindOf(s) === "servers" && has(t("save.save"))) {
      await click(chatRow("c2"));
      expect(kindOf(s)).toBe("servers");
      expect(question()).not.toBeNull();
    }
  });
});

describe("T-MCP5-63 no question when nothing is lost", () => {
  test.each(WAYS)(
    "%s goes at once from an untouched form",
    async (_, go, there) => {
      for (const id of [null, "s"]) {
        const s = await openServers({ servers: [SAVED] });
        canCreate(s);
        await openForm(id);
        await go();
        there(s);
        next();
      }
    },
  );

  test("what was put back, another kind alone, and a saved form ask nothing", async () => {
    const s = await openAdd("program");
    await enter("form.name", "x");
    await enter("form.name", "");
    await pickKind("service");
    await click(press("Back"));
    onList(s);
    await openForm();
    await enter("form.name", "x");
    await enter("form.command", "npx");
    await save();
    onList(s);
    await click(chatRow("c2"));
    expect(kindOf(s)).toBe("chat");
  });

  test("a server that was deleted elsewhere can't be saved, and leaving it asks nothing", async () => {
    const s = await openEdit(SAVED, {
      refuse: { "toolServers.edit": refusal("unknownServer") },
    });
    await enter("form.name", "x");
    s.d.servers = [];
    await save();
    expect(words()).toContain(t("save.gone"));
    expect(saveButton().disabled).toBe(true);
    await click(chatRow("c2"));
    expect(kindOf(s)).toBe("chat");
  });
});

describe("T-MCP5-58 nothing leaves the form", () => {
  const MARKS = Array.from({ length: 9 }, (_, i) => `MARK-${i.toString()}x`);
  const [url, header, plain, hidden, arg, env, command, broken, other] =
    MARKS as [
      string,
      string,
      string,
      string,
      string,
      string,
      string,
      string,
      string,
    ];

  const fillAll = async () => {
    await pasteJson(`{"mcpServers": {"${broken}": ,}}`);
    await pasteJson(
      JSON.stringify({
        mcpServers: {
          [other]: { command: other, env: { A: other } },
          mine: { url: `https://${url}.example.test/?k=${url}` },
        },
      }),
    );
    await click(
      must(view().querySelectorAll(".choice.stacked input")[1] ?? null),
    );
    await enter("form.key", KEY);
    await addRow("headers", plain, { name: header, secret: false });
    await addRow("headers", hidden, { name: "X-B" });
    await pickKind("program");
    await enter("form.command", command);
    await addRow("args", arg, { secret: true });
    await addRow("env", env, { name: "TOKEN" });
    await pickKind("service");
  };

  test("while it is open and after it is left, by Cancel or by another page", async () => {
    for (const go of [
      () => click(press(t("save.cancel"))),
      () => click(chatRow("c2")),
    ]) {
      const said = watchConsole();
      const s = await openAdd("program");
      await fillAll();
      expect(document.body.innerHTML).not.toContain(other);
      notOutside(s, [KEY, ...MARKS]);
      await go();
      await click(press(t("leave.leave")));
      notOutside(s, [KEY, ...MARKS]);
      nowhere(s, [KEY, ...MARKS]);
      for (const mark of [KEY, ...MARKS]) {
        expect(said()).not.toContain(mark);
      }
      if (kindOf(s) === "servers") {
        await openForm();
        await pickKind("service");
        expect(box("form.key").value).toBe("");
        expect(box("form.address").value).toBe("");
      }
      next();
    }
  });

  test("Save puts them in its one request and nowhere else, also when it is refused", async () => {
    const said = watchConsole();
    const s = await openAdd("program", {
      refuse: { "toolServers.add": refusal("keyNotStored") },
    });
    await fillAll();
    await click(box("form.addressSecret"));
    await save();
    s.d.refuse = {};
    s.fr.on("toolServers.add", () => ({ serverId: "x" }));
    await save();
    onList(s);
    const adds = s.fr.calls.filter((one) => one.method === "toolServers.add");
    expect(adds).toHaveLength(2);
    for (const mark of [url, header, plain, hidden, KEY]) {
      expect(JSON.stringify(adds[1])).toContain(mark);
    }
    for (const mark of [arg, env, command, broken, other]) {
      expect(JSON.stringify(adds)).not.toContain(mark);
    }
    s.fr.calls.splice(
      0,
      s.fr.calls.length,
      ...s.fr.calls.filter((one) => one.method !== "toolServers.add"),
    );
    notOutside(s, [KEY, ...MARKS]);
    nowhere(s, [KEY, ...MARKS]);
    for (const mark of [KEY, ...MARKS]) {
      expect(said()).not.toContain(mark);
    }
  });

  test("no field is filled in or spell-checked by the browser, and a secret isn't in the page's code", async () => {
    await openAdd("service");
    await enter("form.key", KEY);
    await addRow("headers", hidden, { name: "X-B" });
    const fields = Array.from(
      view().querySelectorAll<HTMLInputElement>(
        "textarea, input:not([type=checkbox], [type=radio])",
      ),
    );
    expect(fields.length).toBeGreaterThan(5);
    for (const field of fields) {
      expect(field.getAttribute("autocomplete")).toBe("off");
      expect(field.getAttribute("spellcheck")).toBe("false");
    }
    for (const el of view().querySelectorAll("*")) {
      const attributes = Array.from(el.attributes)
        .filter(({ name }) => name !== "value")
        .map(({ value }) => value);
      expect(attributes.join(" ")).not.toMatch(/TESTONLY|MARK/);
    }
    expect(words()).not.toMatch(/TESTONLY|MARK/);
    expect(box("form.key").type).toBe("password");
  });
});

const CHANGE = heldStatus([changeOf(null, program("outside"))]);

// Fills a form, and lets an outside change stop its Save.
async function stopped(): Promise<Setup5> {
  const s = await openAdd("service", { servers: [service("a")] });
  await enter("form.name", "mine");
  await enter("form.address", SITE);
  await enter("form.key", KEY);
  await addRow("headers", "hush", { name: "X-Pass" });
  s.d.status = CHANGE;
  s.d.refuse = { "toolServers.add": refusal("toolServersHeld") };
  await changed(s);
  await save();
  expect(words()).toContain(t("save.held"));
  await click(press(t("held.see")));
  return s;
}

const whole = () => [
  box("form.name").value,
  box("form.address").value,
  box("form.key").value,
  rowsOf("headers")[0]?.value?.value,
  rowsOf("headers")[0]?.secret.checked,
];
const FULL = ["mine", SITE, KEY, "hush", true];

describe("T-MCP5-64 the list changes while the form is open", () => {
  test("over the form stands only the change; Back and Esc return to the whole form", async () => {
    await stopped();
    for (const back of [() => click(press("Back")), escape]) {
      expect(words()).toContain(t("held.formOpen"));
      expect(words(view().querySelector(".ts-change"))).toContain("outside");
      expect(has(t("page.add"))).toBe(false);
      expect(view().querySelector("[data-server]")).toBeNull();
      await back();
      expect(question()).toBeNull();
      expect(whole()).toEqual(FULL);
      await save();
      await click(press(t("held.see")));
    }
  });

  test("Accept and Put it back both lead back to the form, and Save works then", async () => {
    for (const [decide, method] of [
      ["held.accept", "toolServers.acceptChange"],
      ["held.back", "toolServers.putBack"],
    ] as const) {
      const s = await stopped();
      s.d.refuse = {};
      await click(press(t(decide)));
      expect(sentTo(s, method)).toEqual([{ hash: HASH }]);
      expect(whole()).toEqual(FULL);
      await save();
      onList(s);
      expect(words(row("added"))).toContain("mine");
      next();
    }
  });

  test("a chat pressed while the change is over the form asks where the user can see it", async () => {
    const s = await stopped();
    await click(chatRow("c2"));
    expect(kindOf(s)).toBe("servers");
    expect(question()).not.toBeNull();
    await click(press(t("leave.leave")));
    expect(kindOf(s)).toBe("chat");
  });

  test("a change that comes while the form is open changes nothing of it", async () => {
    const s = await openEdit(SAVED);
    await enter("form.name", "mine");
    s.d.status = heldStatus([changeOf(SAVED, null)], { hash: HASH_2 });
    await changed(s);
    expect(box("form.name").value).toBe("mine");
    expect(title()).toBe("Edit s");
    expect(saveButton().disabled).toBe(false);
  });
});

describe("T-MCP5-65 two windows, with a form open", () => {
  test("edited there: Save says so and overwrites nothing; Reload shows the new state", async () => {
    const s = await openEdit(SAVED);
    await enter("form.name", "mine");
    const theirs = service(
      "s",
      { address: "https://new.example.test/" },
      { name: "theirs", hash: "their-hash" },
    );
    s.d.servers = [theirs];
    await changed(s);
    s.d.refuse = { "toolServers.edit": refusal("outOfDate") };
    await save();
    expect(words()).toContain(t("save.moved"));
    expect(box("form.name").value).toBe("mine");
    await save();
    expect(sentTo(s, "toolServers.edit").map((one) => one.base)).toEqual([
      "hash-of-s",
      "hash-of-s",
    ]);
    await click(press(t("save.reload")));
    expect(title()).toBe("Edit theirs");
    expect(box("form.name").value).toBe("theirs");
    expect(box("form.address").value).toBe("https://new.example.test/");
    expect(saveButton().disabled).toBe(true);
    s.d.refuse = {};
    await enter("form.name", "again");
    await save();
    expect(sentTo(s, "toolServers.edit").at(-1)?.base).toBe("their-hash");
  });

  test("turned off there is no reason to refuse, and a name taken there is said at the name", async () => {
    const s = await openEdit(SAVED);
    await enter("form.name", "mine");
    s.d.servers = [{ ...SAVED, on: false }, service("b", {}, { name: "mine" })];
    await changed(s);
    s.d.refuse = {
      "toolServers.edit": refusal("invalidServer", {
        field: "name",
        problem: "nameTaken",
      }),
    };
    await save();
    expect(marked()).toEqual([t("err.nameTaken")]);
    s.d.refuse = {};
    await enter("form.name", "mine 2");
    await save();
    onList(s);
    expect(words(row("s"))).toContain("mine 2");
  });

  test("the change decided there leads back to the form with everything in it", async () => {
    const s = await stopped();
    s.d.refuse = {};
    s.d.status = okStatus({ hash: HASH_2 });
    await changed(s);
    expect(whole()).toEqual(FULL);
    await save();
    expect(lastServerName(s)).toBe("mine");
  });

  const lastServerName = (s: Setup5) => {
    const all = sentTo(s, "toolServers.add");
    return (all.at(-1)?.server as { name: string }).name;
  };
});

describe("T-MCP5-66 the connection is lost, with a form open", () => {
  test("everything stays, Save is off and says why, and works after the reconnect", async () => {
    const s = await openAdd("service");
    await enter("form.name", "mine");
    await enter("form.address", SITE);
    await enter("form.key", KEY);
    await push(s, [conn("connecting")]);
    expect(saveButton().disabled).toBe(true);
    expect(words()).toContain(t("save.offline"));
    fireEvent.keyDown(document.body, { key: "s", ctrlKey: true });
    await settle();
    nothingSaved(s);
    await push(s, [UP]);
    expect(box("form.key").value).toBe(KEY);
    nothingSaved(s);
    await save();
    expect(lastServer(s).name).toBe("mine");
  });

  test("a Save whose answer never came isn't sent again by itself, and the form is whole", async () => {
    const s = await openAdd("service");
    await enter("form.name", "mine");
    await enter("form.address", SITE);
    const answer = s.fr.hold("toolServers.add");
    await save();
    await push(s, [conn("connecting")]);
    answer.reject(disconnected());
    await settle();
    await push(s, [UP]);
    expect(sentTo(s, "toolServers.add")).toHaveLength(1);
    expect(box("form.name").value).toBe("mine");
    expect(saveButton().disabled).toBe(false);
    await click(press("Back"));
    expect(question()).not.toBeNull();
  });

  test("an edit after a reconnect still starts from what the form was opened with", async () => {
    const s = await openEdit(
      program("p", { env: [{ name: "A", value: kept("id-a") }] }),
    );
    await enter("form.command", "node");
    await push(s, [conn("connecting")]);
    s.d.servers = [program("p", {}, { hash: "their-hash" })];
    await push(s, [UP]);
    await save();
    expect(sentTo(s, "toolServers.edit")[0]?.base).toBe("hash-of-p");
  });
});

describe("T-MCP5-68 the way back", () => {
  test("after the form the focus is where it was opened, and Back is the first control", async () => {
    await openServers({ servers: [SAVED] });
    await openForm("s");
    expect(button(view(), "Back")).toBe(view().querySelector("button"));
    await click(press("Back"));
    expect(document.activeElement).toBe(editButton("s"));
    await openForm();
    await click(press("Back"));
    expect(document.activeElement).toBe(press(t("page.add")));
  });
});
