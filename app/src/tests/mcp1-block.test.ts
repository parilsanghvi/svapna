/// <reference types="vite/client" />
// Reading a vendor's settings block (mcp1-servers-and-keys-tests.md T-MCP1-04, 05, 50 and 63): a pure function, so nothing is saved, started or sent.
import { describe, expect, test } from "vitest";
import {
  type BlockProgram,
  type BlockServer,
  type BlockService,
  MAX_BLOCK_BYTES,
  faultText,
  readBlock,
} from "../model/toolServerBlock";
import source from "../model/toolServerBlock.ts?raw";

const KEY = "TESTONLY-key-RtGhBnYuJmKiLoPqAzWsXeDcVfErTy";
const SITE = "https://tools.example.test/mcp";

function servers(block: unknown): BlockServer[] {
  const read = readBlock(JSON.stringify(block));
  if (!read.ok) {
    throw new Error(faultText(read.fault));
  }
  return read.servers;
}

function one(block: unknown): BlockServer {
  const [server, ...others] = servers(block);
  expect(others).toEqual([]);
  if (server === undefined) {
    throw new Error("no server");
  }
  return server;
}

function program(server: BlockServer): BlockProgram {
  if (server.setup.kind !== "program") {
    throw new Error("a service");
  }
  return server.setup;
}

function service(server: BlockServer): BlockService {
  if (server.setup.kind !== "service") {
    throw new Error("a program");
  }
  return server.setup;
}

function withHeaders(headers: Record<string, string>): BlockServer {
  return one({ mcpServers: { linear: { url: SITE, headers } } });
}

function refusal(text: string): { problem: string; text: string } {
  const read = readBlock(text);
  if (read.ok) {
    throw new Error("taken");
  }
  return { problem: read.fault.problem, text: faultText(read.fault) };
}

const GITHUB = {
  command: "npx",
  args: ["-y", "server-github"],
  env: { TOKEN: KEY, HOST: "example" },
};

describe("T-MCP1-04 a vendor's block fills in the form", () => {
  test("a: a program, with its arguments in order and its values", () => {
    const server = one({ mcpServers: { github: GITHUB } });
    expect(server).toEqual({
      name: "github",
      setup: {
        kind: "program",
        command: "npx",
        args: ["-y", "server-github"],
        env: [
          { name: "TOKEN", value: KEY },
          { name: "HOST", value: "example" },
        ],
      },
      unused: [],
      leftEmpty: [],
      toFill: [],
    });
  });

  test("b, c: a service with its key, in both lists' names", () => {
    const headers = { Authorization: `Bearer ${KEY}` };
    for (const block of [
      { mcpServers: { linear: { url: SITE, headers } } },
      { servers: { linear: { type: "http", url: SITE, headers } } },
    ]) {
      const server = one(block);
      expect(server.name).toBe("linear");
      expect(server.unused).toEqual([]);
      const setup = service(server);
      expect(setup.address).toBe(SITE);
      expect(setup.header).toBe("Authorization");
      expect(setup.key.replace(/^Bearer /, "")).toBe(KEY);
    }
  });

  test("d: a bare entry has no name yet", () => {
    const server = one(GITHUB);
    expect(server.name).toBe("");
    expect(program(server).command).toBe("npx");
    expect(service(one({ url: SITE })).key).toBe("");
  });

  test("e: a header with another name keeps it", () => {
    const setup = service(withHeaders({ "X-Api-Key": KEY }));
    expect([setup.header, setup.key]).toEqual(["X-Api-Key", KEY]);
  });

  test("f: every server of a block is listed", () => {
    const listed = servers({
      mcpServers: { github: GITHUB, linear: { url: SITE } },
    });
    expect(listed.map((server) => server.name)).toEqual(["github", "linear"]);
  });

  test.each([
    "Bearer ${input:github_token}",
    "Bearer <YOUR_TOKEN>",
    "Basic <CREDENTIALS>",
    "${TOKEN}",
    "<YOUR_TOKEN>",
    "$TOKEN",
  ])("g: %s is never a key", (placeholder) => {
    const server = withHeaders({ Authorization: placeholder });
    expect(service(server).key).toBe("");
    expect(server.leftEmpty).toEqual(["key"]);
  });

  test("the reader reaches nothing outside itself", () => {
    expect(source).not.toMatch(/\bimport\b|fetch|invoke|localStorage/);
  });
});

describe("T-MCP1-05 a bad block says why", () => {
  const both = { mcpServers: { github: { command: "npx", url: SITE } } };
  const oneArg = (args: unknown) =>
    JSON.stringify({ mcpServers: { github: { command: "npx", args } } });
  test.each([
    ["not JSON", "npx server", "notJson", "JSON"],
    ["a comment", '{ "mcpServers": {} } // mine', "notJson", "Comments"],
    ["a comma too many", '{ "mcpServers": {}, }', "notJson", "comma"],
    ["nothing", "  ", "empty", "server"],
    ["an empty object", "{}", "empty", "server"],
    ["an empty list", '{ "mcpServers": {} }', "empty", "server"],
    ["neither", '{ "mcpServers": { "github": {} } }', "noServer", "github"],
    ["both", JSON.stringify(both), "commandAndUrl", "github"],
    ["one text as args", oneArg("-y"), "wrongType", "args"],
    ["a number in args", oneArg(["-y", 1]), "wrongType", "args"],
    ["null as args", oneArg(null), "wrongType", "args"],
    ["a list as env", '{ "command": "npx", "env": [] }', "wrongType", "env"],
    ["a number as url", '{ "url": 1 }', "wrongType", "url"],
    [
      "a server twice",
      '{ "mcpServers": { "github": { "url": "a" }, "github": { "url": "b" } } }',
      "nameTwice",
      "github",
    ],
    [
      "a value twice",
      '{ "command": "npx", "env": { "TOKEN": "a", "\\u0054OKEN": "b" } }',
      "nameTwice",
      "TOKEN",
    ],
  ])("%s", (_row, text, problem, named) => {
    const refused = refusal(text);
    expect(refused.problem).toBe(problem);
    expect(refused.text).toContain(named);
  });

  test("the same word in two places is no name twice", () => {
    const env = { command: "url", url: "command" };
    const block = { mcpServers: { url: { command: "url", env } } };
    expect(program(one(block)).env).toHaveLength(2);
  });

  test("a block of 1 MB is read, and a longer one isn't", () => {
    const sized = (size: number) => {
      const empty = JSON.stringify({ command: "npx", args: [""] });
      const filler = "a".repeat(size - empty.length);
      return JSON.stringify({ command: "npx", args: [filler] });
    };
    expect(MAX_BLOCK_BYTES).toBe(1024 * 1024);
    expect(readBlock(sized(MAX_BLOCK_BYTES)).ok).toBe(true);
    expect(refusal(sized(MAX_BLOCK_BYTES + 1)).problem).toBe("tooLarge");
    const wide = `"${"é".repeat(MAX_BLOCK_BYTES / 2)}"`;
    expect(refusal(wide).problem).toBe("tooLarge");
  });

  test("a field svapna doesn't use is named, and approves nothing", () => {
    const extra = { cwd: "C:\\x", disabled: true, autoApprove: ["read"] };
    const read = readBlock(
      JSON.stringify({
        mcpServers: { github: { ...GITHUB, ...extra } },
        inputs: [{ id: "token" }],
      }),
    );
    if (!read.ok) {
      throw new Error(faultText(read.fault));
    }
    expect(read.unused).toEqual(["inputs"]);
    const [server] = read.servers;
    expect(server?.unused).toEqual(["cwd", "disabled", "autoApprove"]);
    expect(JSON.stringify(server?.setup)).not.toMatch(/read|disabled|cwd/);
  });
});

describe("T-MCP1-50 what is left out is named, and no text shows a key", () => {
  test.each(["${TOKEN}", "$TOKEN", "<token>"])(
    "an environment value %s is left empty",
    (placeholder) => {
      const env = { TOKEN: placeholder, HOST: "example" };
      const server = one({ command: "npx", env });
      expect(program(server).env).toEqual([
        { name: "TOKEN", value: "" },
        { name: "HOST", value: "example" },
      ]);
      expect(server.leftEmpty).toEqual(["env.TOKEN"]);
    },
  );

  test("a placeholder inside a longer text stays and is named", () => {
    const server = one({
      command: "npx",
      args: ["--token=${TOKEN}", "-y", "<path>", "--key=$KEY"],
      env: { URL: "https://${HOST}/x", PRICE: "a < b" },
    });
    const setup = program(server);
    expect(setup.args).toEqual([
      "--token=${TOKEN}",
      "-y",
      "<path>",
      "--key=$KEY",
    ]);
    expect(setup.env[0]?.value).toBe("https://${HOST}/x");
    expect(server.leftEmpty).toEqual([]);
    expect(server.toFill).toEqual(["args.0", "args.2", "args.3", "env.URL"]);
    const far = one({ url: "https://<host>/mcp" });
    expect(service(far).address).toBe("https://<host>/mcp");
    expect(far.toFill).toEqual(["url"]);
  });

  test.each([
    ["broken beside the key", `{ "env": { "TOKEN": "${KEY}" "B": 1 } }`],
    ["broken inside the key", `{ "env": { "TOKEN": "${KEY}`],
    ["a bare key", KEY],
    [
      "a wrong type beside it",
      `{ "command": "npx", "env": { "A": "${KEY}", "B": 1 } }`,
    ],
    [
      "a header that is no text",
      `{ "url": "${SITE}", "headers": { "A": "${KEY}", "B": 1 } }`,
    ],
    [
      "a name twice",
      `{ "command": "npx", "env": { "A": "${KEY}", "A": "${KEY}" } }`,
    ],
  ])("no text of a refusal shows the key: %s", (_row, text) => {
    const refused = refusal(text);
    const said = JSON.stringify([refused, readBlock(text)]);
    for (let at = 0; at + 6 <= KEY.length; at += 1) {
      expect(said).not.toContain(KEY.slice(at, at + 6));
    }
  });
});

describe("T-MCP1-63 further headers", () => {
  const team = "blue-herons";

  test.each<[Record<string, string>, string]>([
    [{ "X-Team": team, Authorization: `Bearer ${KEY}` }, "Authorization"],
    [{ authorization: `Bearer ${KEY}`, "X-Team": team }, "authorization"],
  ])("Authorization is the key wherever it stands: %#", (headers, name) => {
    const server = withHeaders(headers);
    const setup = service(server);
    expect(setup.header).toBe(name);
    expect(setup.key).toContain(KEY);
    expect(setup.headers).toEqual([{ name: "X-Team", value: team }]);
    expect([server.unused, server.leftEmpty, server.toFill]).toEqual([
      [],
      [],
      [],
    ]);
  });

  test("the only header is the key, and of two others none is", () => {
    const only = service(withHeaders({ "X-Team": team }));
    expect([only.header, only.key, only.headers]).toEqual(["X-Team", team, []]);
    const two = withHeaders({ "X-Team": team, "X-Key": KEY });
    const setup = service(two);
    expect([setup.header, setup.key]).toEqual(["Authorization", ""]);
    expect(setup.headers).toEqual([
      { name: "X-Team", value: team },
      { name: "X-Key", value: KEY },
    ]);
    expect(two.unused).toEqual([]);
    expect(two.leftEmpty).toEqual([]);
  });

  test("all of them keep their order", () => {
    const names = ["X-C", "X-A", "Authorization", "X-B"];
    const setup = service(
      withHeaders(Object.fromEntries(names.map((name) => [name, `v ${name}`]))),
    );
    expect(setup.headers).toEqual(
      ["X-C", "X-A", "X-B"].map((name) => ({ name, value: `v ${name}` })),
    );
  });

  test.each(["${TEAM}", "$TEAM", "<team>"])(
    "a header %s is left empty, named, and leaves the key alone",
    (placeholder) => {
      const headers = { Authorization: `Bearer ${KEY}`, "X-Team": placeholder };
      const server = withHeaders(headers);
      const setup = service(server);
      expect(setup.key).toContain(KEY);
      expect(setup.headers).toEqual([{ name: "X-Team", value: "" }]);
      expect(server.leftEmpty).toEqual(["headers.X-Team"]);
      expect(server.toFill).toEqual([]);
    },
  );

  test("a placeholder inside a header stays and is named, and one in the key leaves the header alone", () => {
    const headers = { Authorization: "Bearer <token>", "X-Team": "v-${TEAM}" };
    const server = withHeaders({ ...headers, "X-Plain": team });
    const setup = service(server);
    expect(setup.key).toBe("");
    expect(setup.headers).toEqual([
      { name: "X-Team", value: "v-${TEAM}" },
      { name: "X-Plain", value: team },
    ]);
    expect(server.leftEmpty).toEqual(["key"]);
    expect(server.toFill).toEqual(["headers.X-Team"]);
  });

  test("a type of sse is noted, and no other", () => {
    const old = one({ type: "sse", url: SITE });
    expect(service(old).isOldForm).toBe(true);
    expect(service(old).address).toBe(SITE);
    expect(old.unused).toEqual([]);
    for (const type of [undefined, "http", "streamable-http"]) {
      expect(service(one({ type, url: SITE })).isOldForm).toBe(false);
    }
  });
});

describe("T-MCP1-63 the project's folder", () => {
  const FOLDER = "${workspaceFolder}";

  test("in arguments and environment values it is the folder a program starts in", () => {
    const server = one({
      command: "npx",
      args: [
        FOLDER,
        `${FOLDER}/src`,
        `--root=${FOLDER}`,
        `${FOLDER}/a:${FOLDER}/b`,
        "-y",
      ],
      env: { ROOT: FOLDER, DATA: `${FOLDER}/data` },
    });
    const setup = program(server);
    expect(setup.args).toEqual([".", "./src", "--root=.", "./a:./b", "-y"]);
    expect(setup.env).toEqual([
      { name: "ROOT", value: "." },
      { name: "DATA", value: "./data" },
    ]);
    expect(server.leftEmpty).toEqual([]);
    expect(server.toFill).toEqual([]);
  });

  test("another placeholder beside it is still named", () => {
    const server = one({
      command: "npx",
      args: [`${FOLDER}/\${NAME}`, "${userHome}"],
      env: { DATA: `${FOLDER}/<name>` },
    });
    const setup = program(server);
    expect(setup.args).toEqual(["./${NAME}", "${userHome}"]);
    expect(setup.env).toEqual([{ name: "DATA", value: "./<name>" }]);
    expect(server.toFill).toEqual(["args.0", "args.1", "env.DATA"]);
  });

  test("in the command, the address and a header it stays to be filled in", () => {
    const run = one({ command: `${FOLDER}/server.exe` });
    expect(program(run).command).toBe(`${FOLDER}/server.exe`);
    expect(run.toFill).toEqual(["command"]);
    const headers = { Authorization: KEY, "X-Root": `at ${FOLDER}` };
    const far = one({ url: `https://x.test/${FOLDER}`, headers });
    expect(service(far).address).toBe(`https://x.test/${FOLDER}`);
    expect(service(far).headers).toEqual([
      { name: "X-Root", value: `at ${FOLDER}` },
    ]);
    expect(far.toFill).toEqual(["url", "headers.X-Root"]);
  });

  test.each<[string | number, string[]]>([
    [FOLDER, []],
    [".", []],
    [`${FOLDER}/sub`, ["cwd"]],
    ["C:\\other", ["cwd"]],
    [5, ["cwd"]],
  ])("a cwd of %s", (cwd, unused) => {
    const server = one({ command: "npx", cwd });
    expect(server.unused).toEqual(unused);
    expect(JSON.stringify(server.setup)).not.toContain("cwd");
  });
});
