// @vitest-environment jsdom
// V2.6 MCP6: the form of a server that signs in through the browser (docs/specs/mcp6-sign-in-tests.md, T-MCP6-50).
import { describe, expect, test } from "vitest";
import type { ToolServerSignIn } from "../generated/ToolServerSignIn";
import {
  KEY,
  type Setup5,
  box,
  changed,
  enter,
  notOutside,
  nothingSaved,
  openAdd,
  openForm,
  press,
  refusal,
  save,
  saveButton,
  sentTo,
  t,
  view,
  watchConsole,
  words,
} from "./mcp5-fixtures";
import {
  HOST,
  done,
  files,
  needed,
  openWiki,
  tracker,
  useSignInEnv,
  wiki,
} from "./mcp6-fixtures";
import { next, useO9Env } from "./o9-fixtures";

useO9Env();
useSignInEnv();

const SIGNED = done({ rights: ["pages:read"], needsMore: ["pages:write"] });
const SIGNED_IN = t("form.signedIn", { host: HOST });
// The words without their host, so that they are missed under no other one.
const SIGNS_OUT = t("form.signedIn").split("{host}")[1] ?? "";

const openForm6 = async (signIn: ToolServerSignIn | null): Promise<Setup5> => {
  const s = await openWiki(signIn);
  await openForm("wiki");
  return s;
};

// What stands at the key's own field.
function keyHelp(): string {
  const all = words(box("form.key").closest(".field"));
  expect(all).toContain(t("form.keyHelp"));
  return all;
}

describe("T-MCP6-50 the form", () => {
  test("a new server: the key's help, and nothing about a sign-in", async () => {
    await openAdd("service");
    expect(keyHelp()).not.toContain(SIGNS_OUT);
  });

  test.each([
    ["that hasn't asked for a sign-in", null],
    ["that needs a sign-in", needed],
  ])("a server %s: the key's help alone", async (_, signIn) => {
    await openForm6(signIn);
    expect(keyHelp()).not.toContain(SIGNS_OUT);
  });

  test("a signed-in server: the host and what signs out stand above the key's help", async () => {
    await openForm6(SIGNED);
    const all = keyHelp();
    expect(all).toContain(SIGNED_IN);
    expect(all.indexOf(SIGNED_IN)).toBeLessThan(all.indexOf(t("form.keyHelp")));
    await enter("form.key", KEY);
    expect(keyHelp()).toContain(SIGNED_IN);
  });

  test("Save sends the same for a signed-in server as for any other, also after a key was typed and removed", async () => {
    const edits: unknown[] = [];
    for (const [signIn, types] of [
      [null, false],
      [SIGNED, false],
      [SIGNED, true],
    ] as const) {
      const s = await openForm6(signIn);
      if (types) {
        await enter("form.key", KEY);
        await enter("form.key", "");
        expect(saveButton().disabled).toBe(true);
      }
      await enter("form.name", "Wiki of the team");
      await save();
      edits.push(...sentTo(s, "toolServers.edit"));
      expect(sentTo(s, "toolServers.signOut")).toEqual([]);
      expect(sentTo(s, "toolServers.signIn")).toEqual([]);
      next();
    }
    expect(edits).toEqual([
      {
        serverId: "wiki",
        base: "hash-of-wiki",
        server: {
          name: "Wiki of the team",
          allProjects: false,
          confirmName: false,
          setup: {
            kind: "service",
            address: "https://wiki.example.com/mcp",
            addressSecret: false,
            header: "Authorization",
            headers: [],
            key: null,
            keepAddressRest: null,
          },
        },
      },
      edits[0],
      edits[0],
    ]);
  });

  test.each([
    ["a sign-in that finishes", needed, SIGNED],
    ["a sign-out", SIGNED, needed],
  ])(
    "%s while the form is open: Save says what happened, and what was entered stays",
    async (_, before, after) => {
      const s = await openForm6(before);
      await enter("form.name", "mine");
      await enter("form.key", KEY);
      s.d.servers = [wiki(after, { hash: "their-hash" }), tracker, files];
      await changed(s);
      expect(words().includes(SIGNED_IN)).toBe(after === SIGNED);
      s.d.refuse = { "toolServers.edit": refusal("outOfDate") };
      await save();
      await save();
      expect(sentTo(s, "toolServers.edit").map((one) => one.base)).toEqual([
        "hash-of-wiki",
        "hash-of-wiki",
      ]);
      expect(words()).toContain(t("save.moved"));
      expect(press(t("save.reload")).disabled).toBe(false);
      expect(box("form.name").value).toBe("mine");
      expect(box("form.key").value).toBe(KEY);
    },
  );

  test("a key that was typed leaves the form of a signed-in server only with Save", async () => {
    const said = watchConsole();
    const s = await openForm6(SIGNED);
    await enter("form.key", KEY);
    notOutside(s, [KEY]);
    nothingSaved(s);
    expect(view().outerHTML.replace(/ value="[^"]*"/g, "")).not.toContain(KEY);
    expect(said()).not.toContain(KEY);
    await save();
    expect(JSON.stringify(sentTo(s, "toolServers.edit"))).toContain(KEY);
  });
});
