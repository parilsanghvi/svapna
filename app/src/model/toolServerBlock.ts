// V2.6 MCP1 B: reads the settings block a vendor prints for its tool server; nothing leaves the window, and no fault holds a pasted value.

export const MAX_BLOCK_BYTES = 1024 * 1024;

export type BlockProblem =
  | "tooLarge"
  | "notJson"
  | "empty"
  | "noServer"
  | "commandAndUrl"
  | "wrongType"
  | "nameTwice";

export interface BlockFault {
  problem: BlockProblem;
  field?: string;
}

export interface BlockService {
  kind: "service";
  address: string;
  header: string;
  key: string;
  headers: { name: string; value: string }[];
  // The form of 2024 with two addresses, which svapna doesn't speak.
  isOldForm: boolean;
}

export interface BlockProgram {
  kind: "program";
  command: string;
  args: string[];
  env: { name: string; value: string }[];
}

export interface BlockServer {
  name: string;
  setup: BlockService | BlockProgram;
  // Fields svapna doesn't use, by name.
  unused: string[];
  // Secret fields that held a placeholder and are empty now.
  leftEmpty: string[];
  // Other fields that still hold a placeholder, as pasted.
  toFill: string[];
}

export type Block =
  | { ok: true; servers: BlockServer[]; unused: string[] }
  | { ok: false; fault: BlockFault };

type Fields = Record<string, unknown>;

const DEFAULT_HEADER = "Authorization";
const LISTS = ["mcpServers", "servers"] as const;
const PROGRAM_FIELDS = new Set(["type", "command", "args", "env"]);
const SERVICE_FIELDS = new Set(["type", "url", "headers"]);

// A program starts in the project's folder, so this one is known.
const FOLDER = "${workspaceFolder}";

const WHOLE_PLACEHOLDER = /^(\$\{[^}]*\}|\$[A-Za-z_]\w*|<[^>]*>)$/;
const INNER_PLACEHOLDER = /\$\{[^}]*\}|<[A-Za-z][^<>]*>/;
const NAMED_VARIABLE = /(^|[=:\s])\$[A-Za-z_]\w*/;

class Refusal extends Error {
  readonly fault: BlockFault;

  constructor(problem: BlockProblem, field?: string) {
    super(problem);
    this.fault = field === undefined ? { problem } : { problem, field };
  }
}

function isFields(value: unknown): value is Fields {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function parsed(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    throw new Refusal("notJson");
  }
}

// JSON.parse keeps the last of two equal names without a word.
function refuseNameTwice(json: string): void {
  const tokens = json.match(/"(?:[^"\\]|\\.)*"|[{}[\]:]/g) ?? [];
  const open: (Set<string> | null)[] = [];
  tokens.forEach((token, i) => {
    if (token === "{") open.push(new Set());
    else if (token === "[") open.push(null);
    else if (token === "}" || token === "]") open.pop();
    else if (token !== ":" && tokens[i + 1] === ":") {
      const name = JSON.parse(token) as string;
      const names = open.at(-1);
      if (names?.has(name)) throw new Refusal("nameTwice", name);
      names?.add(name);
    }
  });
}

function textOf(value: unknown, field: string): string {
  if (typeof value !== "string") throw new Refusal("wrongType", field);
  return value;
}

function fieldsOf(value: unknown, field: string): Fields {
  if (value === undefined) return {};
  if (!isFields(value)) throw new Refusal("wrongType", field);
  return value;
}

function withFolder(text: string): string {
  return text.replaceAll(FOLDER, ".");
}

// Environment variables or headers: a value that is only a placeholder is left empty.
function namedValues(
  entries: (readonly [string, string])[],
  group: string,
): {
  values: { name: string; value: string }[];
  empty: string[];
  fill: string[];
} {
  const empty: string[] = [];
  const fill: string[] = [];
  const values = entries.map(([name, value]) => {
    const field = `${group}.${name}`;
    if (WHOLE_PLACEHOLDER.test(value.trim())) {
      empty.push(field);
      return { name, value: "" };
    }
    if (hasPlaceholder(value)) fill.push(field);
    return { name, value };
  });
  return { values, empty, fill };
}

export function hasPlaceholder(text: string): boolean {
  return INNER_PLACEHOLDER.test(text) || NAMED_VARIABLE.test(text);
}

function programOf(entry: Fields): Omit<BlockServer, "name" | "unused"> {
  const args = entry.args === undefined ? [] : entry.args;
  if (!Array.isArray(args)) throw new Refusal("wrongType", "args");
  const texts = args.map((arg) => withFolder(textOf(arg, "args")));
  const command = textOf(entry.command, "command");
  const toFill = hasPlaceholder(command) ? ["command"] : [];
  texts.forEach((text, i) => {
    if (hasPlaceholder(text)) toFill.push(`args.${String(i)}`);
  });
  const env = namedValues(
    Object.entries(fieldsOf(entry.env, "env")).map(
      ([name, value]) =>
        [name, withFolder(textOf(value, `env.${name}`))] as const,
    ),
    "env",
  );
  return {
    setup: { kind: "program", command, args: texts, env: env.values },
    leftEmpty: env.empty,
    toFill: [...toFill, ...env.fill],
  };
}

function keyHeader(names: string[]): string | undefined {
  const authorization = names.find(
    (name) => name.toLowerCase() === DEFAULT_HEADER.toLowerCase(),
  );
  return authorization ?? (names.length === 1 ? names[0] : undefined);
}

function isKeyPlaceholder(key: string): boolean {
  const bare = key.trim().replace(/^bearer\s+/i, "");
  return WHOLE_PLACEHOLDER.test(bare) || INNER_PLACEHOLDER.test(bare);
}

function serviceOf(entry: Fields): Omit<BlockServer, "name" | "unused"> {
  const address = textOf(entry.url, "url");
  const headers = Object.entries(fieldsOf(entry.headers, "headers")).map(
    ([name, value]) => [name, textOf(value, `headers.${name}`)] as const,
  );
  const header = keyHeader(headers.map(([name]) => name));
  const pasted = headers.find(([name]) => name === header)?.[1] ?? "";
  const isEmpty = isKeyPlaceholder(pasted);
  const further = namedValues(
    headers.filter(([name]) => name !== header),
    "headers",
  );
  return {
    setup: {
      kind: "service",
      address,
      header: header ?? DEFAULT_HEADER,
      key: isEmpty ? "" : pasted,
      headers: further.values,
      isOldForm: entry.type === "sse",
    },
    leftEmpty: [...(isEmpty ? ["key"] : []), ...further.empty],
    toFill: [...(hasPlaceholder(address) ? ["url"] : []), ...further.fill],
  };
}

function serverOf(name: string, entry: unknown): BlockServer {
  if (!isFields(entry)) throw new Refusal("wrongType", name);
  const isProgram = entry.command !== undefined;
  const isService = entry.url !== undefined;
  if (isProgram && isService) throw new Refusal("commandAndUrl", name);
  if (!isProgram && !isService) throw new Refusal("noServer", name);
  const used = isProgram ? PROGRAM_FIELDS : SERVICE_FIELDS;
  const isKnownFolder =
    isProgram && (entry.cwd === "." || entry.cwd === FOLDER);
  const unused = Object.keys(entry).filter(
    (field) => !used.has(field) && !(field === "cwd" && isKnownFolder),
  );
  return { name, ...(isProgram ? programOf(entry) : serviceOf(entry)), unused };
}

function serversOf(block: unknown): {
  servers: BlockServer[];
  unused: string[];
} {
  if (!isFields(block)) throw new Refusal("noServer");
  if (Object.keys(block).length === 0) throw new Refusal("empty");
  if (block.command !== undefined || block.url !== undefined) {
    return { servers: [serverOf("", block)], unused: [] };
  }
  const list = LISTS.find((name) => block[name] !== undefined);
  if (list === undefined) throw new Refusal("noServer");
  const entries = Object.entries(fieldsOf(block[list], list));
  if (entries.length === 0) throw new Refusal("empty");
  return {
    servers: entries.map(([name, entry]) => serverOf(name, entry)),
    unused: Object.keys(block).filter((name) => name !== list),
  };
}

export function readBlock(text: string): Block {
  try {
    if (new TextEncoder().encode(text).length > MAX_BLOCK_BYTES) {
      throw new Refusal("tooLarge");
    }
    if (text.trim() === "") throw new Refusal("empty");
    const block = parsed(text);
    refuseNameTwice(text);
    return { ok: true, ...serversOf(block) };
  } catch (e) {
    if (e instanceof Refusal) return { ok: false, fault: e.fault };
    throw e;
  }
}

export function faultText({ problem, field }: BlockFault): string {
  const named = field ? `“${field}”` : "The block";
  switch (problem) {
    case "tooLarge":
      return "This block is over 1 MB.";
    case "notJson":
      return "This isn’t valid JSON. Comments and a comma after the last item aren’t allowed.";
    case "empty":
      return "There is no server in this block.";
    case "noServer":
      return `${named} has neither a “command” nor a “url”.`;
    case "commandAndUrl":
      return `${named} has both a “command” and a “url”. A server is one or the other.`;
    case "wrongType":
      return `${named} has the wrong form.`;
    case "nameTwice":
      return `${named} stands there twice.`;
  }
}
