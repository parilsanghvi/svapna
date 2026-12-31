// What stands in the open form of an MCP server (V2.6 MCP5 B1): it is made here, lives only in the form, and is never in the store.
import type { NewToolServer } from "../generated/NewToolServer";
import type { NewToolServerArg } from "../generated/NewToolServerArg";
import type { ToolServerArg } from "../generated/ToolServerArg";
import type { ToolServerKept } from "../generated/ToolServerKept";
import type { ToolServerProblem } from "../generated/ToolServerProblem";
import type { ToolServerView } from "../generated/ToolServerView";
import { type Filling, type ServerKey } from "./serverCopy";
import { escapeCode, escapePieces } from "./escape";
import type { BlockServer } from "./toolServerBlock";

export const DEFAULT_HEADER = "Authorization";

// The daemon's limits (MCP1 C1 to C4); it checks them again.
const MAX_NAME = 64;
const MAX_ADDRESS = 2_048;
const MAX_COMMAND = 2_048;
const MAX_NAME_OF_VALUE = 256;
const MAX_VALUE = 16_384;
export const MAX_VALUES = 100;

// One argument, variable or header. `kept` is the saved value it has, while it is ticked; `isLost` says that svapna can't use that value any more.
export interface ValueRow {
  id: number;
  name: string;
  value: string;
  isSecret: boolean;
  kept: string | null;
  // The name it was saved under; svapna keeps a value only for its own name.
  savedName: string;
  isLost: boolean;
}

export type KeptKey =
  | { kind: "none" }
  | { kind: "kept"; id: string }
  // Saved, but no longer usable.
  | { kind: "lost" }
  // Given up for another one.
  | { kind: "new" };

export interface ServerForm {
  kind: "program" | "service";
  name: string;
  isNameConfirmed: boolean;
  allProjects: boolean;
  command: string;
  args: readonly ValueRow[];
  env: readonly ValueRow[];
  address: string;
  hidesPath: boolean;
  // The saved part of the address, while it stays.
  rest: string | null;
  key: string;
  keptKey: KeptKey;
  header: string;
  headers: readonly ValueRow[];
}

export type RowList = "args" | "env" | "headers";

// A line at a field: its words, and for a name of mixed letters the way to use it anyway.
export interface Fault {
  key: ServerKey;
  filling?: Filling;
  canConfirm?: boolean;
}

export type Faults = ReadonlyMap<string, Fault>;

let lastId = 0;

export function newRow(patch: Partial<ValueRow> = {}): ValueRow {
  lastId += 1;
  return {
    id: lastId,
    name: "",
    value: "",
    isSecret: false,
    kept: null,
    savedName: "",
    isLost: false,
    ...patch,
  };
}

export function emptyForm(): ServerForm {
  return {
    kind: "program",
    name: "",
    isNameConfirmed: false,
    allProjects: false,
    command: "",
    args: [],
    env: [],
    address: "",
    hidesPath: false,
    rest: null,
    key: "",
    keptKey: { kind: "none" },
    header: DEFAULT_HEADER,
    headers: [],
  };
}

const rowsOf = (
  values: readonly { name: string; value: string }[],
): ValueRow[] =>
  values.map(({ name, value }) => newRow({ name, value, isSecret: true }));

// A pasted server; a variable and a further header count as secrets until the user says otherwise.
export function formOfBlock({ name, setup }: BlockServer): ServerForm {
  const form = { ...emptyForm(), name, kind: setup.kind };
  return setup.kind === "program"
    ? {
        ...form,
        command: setup.command,
        args: setup.args.map((value) => newRow({ value })),
        env: rowsOf(setup.env),
      }
    : {
        ...form,
        address: setup.address,
        header: setup.header,
        key: setup.key,
        headers: rowsOf(setup.headers),
      };
}

const isUsable = (kept: ToolServerKept) => kept.state !== "enterAgain";

function rowOf(name: string, value: ToolServerArg): ValueRow {
  if ("text" in value) {
    return newRow({ name, value: value.text });
  }
  return newRow({
    name,
    isSecret: true,
    kept: value.kept.valueId,
    savedName: name,
    isLost: !isUsable(value.kept),
  });
}

export function formOfServer(server: ToolServerView): ServerForm {
  const { setup } = server;
  const form = {
    ...emptyForm(),
    kind: setup.kind,
    name: server.name,
    isNameConfirmed: true,
    allProjects: server.allProjects,
  };
  if (setup.kind === "program") {
    return {
      ...form,
      command: setup.command,
      args: setup.args.map((value) => rowOf("", value)),
      env: setup.env.map(({ name, value }) => rowOf(name, value)),
    };
  }
  const { key, addressRest } = setup;
  return {
    ...form,
    address: setup.address,
    hidesPath: setup.addressSecret,
    rest: addressRest?.valueId ?? null,
    header: setup.header,
    keptKey: !key
      ? { kind: "none" }
      : isUsable(key)
        ? { kind: "kept", id: key.valueId }
        : { kind: "lost" },
    headers: setup.headers.map(({ name, value }) => rowOf(name, value)),
  };
}

function urlOf(address: string): URL | null {
  try {
    return new URL(address.trim());
  } catch {
    return null;
  }
}

// The host a row of the list shows, as the browser reads it.
export function hostOf(address: string): string {
  return urlOf(address)?.host ?? address;
}

export function isOnThisPc(address: string): boolean {
  const host = urlOf(address)?.hostname ?? "";
  return (
    host === "localhost" || host === "[::1]" || /^127(\.\d+){3}$/.test(host)
  );
}

const savedAddress = (saved: ToolServerView | null): string | null =>
  saved?.setup.kind === "service" ? saved.setup.address : null;

// svapna never sends a saved secret to another place, so a new origin gives up all of them (MCP1 K6).
export function isMoved(
  form: ServerForm,
  saved: ToolServerView | null,
): boolean {
  const was = savedAddress(saved);
  const now = urlOf(form.address);
  return was !== null && now !== null && urlOf(was)?.origin !== now.origin;
}

// What becomes of the saved part of the address (MCP5 pictures, "Editing a server").
export type RestFate = "none" | "kept" | "replaced" | "gone" | "again";

export function restFate(
  form: ServerForm,
  saved: ToolServerView | null,
): RestFate {
  if (form.rest === null || saved?.setup.kind !== "service") {
    return "none";
  }
  if (isMoved(form, saved)) {
    return "gone";
  }
  const url = urlOf(form.address);
  const hasOwn =
    url !== null &&
    (url.search !== "" || (form.hidesPath && url.pathname !== "/"));
  if (hasOwn) {
    return "replaced";
  }
  const { addressSecret, addressRest } = saved.setup;
  const isWhole =
    form.hidesPath === addressSecret && addressRest?.state !== "enterAgain";
  return isWhole ? "kept" : "again";
}

// Whether the saved key is still the one that is sent.
export const keepsKey = (
  form: ServerForm,
  saved: ToolServerView | null,
): boolean => form.keptKey.kind === "kept" && !isMoved(form, saved);

const sameName = (a: string, b: string): boolean =>
  a.trim().toLowerCase() === b.trim().toLowerCase();

// Whether a header's saved value can stay; a variable or an argument stays wherever the program is.
export const keepsValue = (
  row: ValueRow,
  list: RowList,
  isMovedNow: boolean,
): boolean =>
  row.kept !== null &&
  row.isSecret &&
  !row.isLost &&
  row.value === "" &&
  sameName(row.name, row.savedName) &&
  !(list === "headers" && isMovedNow);

const chars = (text: string): number => Array.from(text).length;

// What a field may not hold (MCP1 C1 to C4).
const BAD = {
  header: /[^A-Za-z0-9!#$%&'*+\-.^_`|~]/u,
  headerValue: /[^ -~]/u,

  argument: /[\0\r\n]/u,
  variable: /[=\p{Cc}]/u,

  value: /\0/u,
  command: /[\p{Cc}"<>|?*]/u,
} as const;

function shownChar(char: string): string {
  const isOdd = escapePieces(char, true).some((piece) => "escape" in piece);
  return isOdd || /[^!-~]/u.test(char)
    ? escapeCode(char.codePointAt(0) ?? 0)
    : char;
}

function firstOdd(text: string): string | null {
  const odd = escapePieces(text, true).find((piece) => "escape" in piece);
  return odd !== undefined && "escape" in odd ? odd.escape : null;
}

const badChar = (char: string): Fault => ({
  key: "err.badCharacter",
  filling: { char },
});

const tooLong = (max: number): Fault => ({
  key: "err.tooLong",
  filling: { n: max.toLocaleString() },
});

function textFault(
  text: string,
  { empty, max, bad }: { empty?: ServerKey; max: number; bad: RegExp },
): Fault | null {
  if (empty !== undefined && text === "") {
    return { key: empty };
  }
  if (chars(text) > max) {
    return tooLong(max);
  }
  const char = bad.exec(text)?.[0];
  return char === undefined ? null : badChar(shownChar(char));
}

function nameFault(raw: string): Fault | null {
  const name = raw.trim();
  if (name === "") {
    return { key: "err.name" };
  }
  if (chars(name) > MAX_NAME) {
    return tooLong(MAX_NAME);
  }
  const odd = firstOdd(name);
  return odd === null ? null : badChar(odd);
}

function addressFault(raw: string): Fault | null {
  const address = raw.trim();
  if (address === "") {
    return { key: "err.address" };
  }
  if (chars(address) > MAX_ADDRESS) {
    return tooLong(MAX_ADDRESS);
  }
  const url = urlOf(address);
  if (url === null) {
    return { key: "err.notAnAddress" };
  }
  if (url.protocol !== "https:" && url.protocol !== "http:") {
    return { key: "err.badScheme" };
  }
  if (url.username !== "" || url.password !== "") {
    return { key: "err.login" };
  }
  if (url.protocol === "http:" && !isOnThisPc(address)) {
    return { key: "err.needsHttps" };
  }
  return address.includes("#") ? { key: "err.fragment" } : null;
}

function valueFault(
  row: ValueRow,
  list: RowList,
  moved: boolean,
): Fault | null {
  if (keepsValue(row, list, moved)) {
    return null;
  }
  if (row.value === "") {
    if (row.isSecret) {
      return { key: row.kept === null ? "err.secret" : "err.again" };
    }
    if (row.kept !== null) {
      return { key: "edit.untick" };
    }
    return list === "headers" ? { key: "err.secret" } : null;
  }
  const bad = {
    args: BAD.argument,
    env: BAD.value,
    headers: BAD.headerValue,
  }[list];
  const text = list === "headers" ? row.value.trim() : row.value;
  return textFault(text, { max: MAX_VALUE, bad });
}

export const valueField = (list: RowList, id: number): string =>
  `${list}.${String(id)}.value`;
export const nameField = (list: RowList, id: number): string =>
  `${list}.${String(id)}.name`;

function namesFaults(
  form: ServerForm,
  list: "env" | "headers",
): Map<string, Fault> {
  const faults = new Map<string, Fault>();
  const isHeader = list === "headers";
  const seen = new Set(isHeader ? [form.header.trim().toLowerCase()] : []);
  for (const row of form[list]) {
    const name = isHeader ? row.name.trim() : row.name;
    const same = name.toLowerCase();
    const fault =
      textFault(name, {
        empty: isHeader ? "err.headerName" : "err.envName",
        max: MAX_NAME_OF_VALUE,
        bad: isHeader ? BAD.header : BAD.variable,
      }) ??
      (seen.has(same)
        ? { key: isHeader ? "err.headerTwice" : "err.twice" }
        : null);
    seen.add(same);
    if (fault !== null) {
      faults.set(nameField(list, row.id), fault);
    }
  }
  return faults;
}

function keyFault(kept: KeptKey, moved: boolean): ServerKey {
  if (kept.kind === "new") {
    return "err.secret";
  }
  return moved ? "edit.host" : "err.again";
}

// Everything the form can see for itself, so that one Save marks every field; the daemon checks the same again.
export function formFaults(
  form: ServerForm,
  saved: ToolServerView | null,
): Faults {
  const faults = new Map<string, Fault>();
  const put = (field: string, fault: Fault | null) => {
    if (fault !== null) {
      faults.set(field, fault);
    }
  };
  const moved = isMoved(form, saved);
  put("name", nameFault(form.name));
  const lists: RowList[] =
    form.kind === "program" ? ["args", "env"] : ["headers"];
  if (form.kind === "program") {
    put(
      "command",
      textFault(form.command.trim(), {
        empty: "err.command",
        max: MAX_COMMAND,
        bad: BAD.command,
      }),
    );
  } else {
    put("address", addressFault(form.address));
    put(
      "header",
      textFault(form.header.trim(), {
        empty: "err.headerName",
        max: MAX_NAME_OF_VALUE,
        bad: BAD.header,
      }),
    );
    if (!keepsKey(form, saved)) {
      put(
        "key",
        form.key.trim() === "" && form.keptKey.kind !== "none"
          ? { key: keyFault(form.keptKey, moved) }
          : textFault(form.key.trim(), {
              max: MAX_VALUE,
              bad: BAD.headerValue,
            }),
      );
    }
  }
  for (const list of lists) {
    if (form[list].length > MAX_VALUES) {
      put(list, { key: "err.tooMany" });
    }
    for (const row of form[list]) {
      put(valueField(list, row.id), valueFault(row, list, moved));
    }
    if (list !== "args") {
      for (const [field, fault] of namesFaults(form, list)) {
        put(field, fault);
      }
    }
  }
  return faults;
}

const PROBLEM: Partial<Record<ToolServerProblem, ServerKey>> = {
  tooMany: "err.tooMany",
  nameTaken: "err.nameTaken",
  notAnAddress: "err.notAnAddress",
  badScheme: "err.badScheme",
  needsHttps: "err.needsHttps",
  loginInAddress: "err.login",
  fragmentInAddress: "err.fragment",
  reservedHeader: "err.header",
  notABareNameOrFullPath: "err.path",
};

const EMPTY: Partial<Record<string, ServerKey>> = {
  name: "err.name",
  address: "err.address",
  command: "err.command",
  header: "err.headerName",
};

const LIMIT: Partial<Record<string, number>> = {
  name: MAX_NAME,
  address: MAX_ADDRESS,
  command: MAX_COMMAND,
  header: MAX_NAME_OF_VALUE,
};

const lettersText = (letters: string): string =>
  Array.from(letters)
    .map(
      (char) =>
        `${char} (${escapeCode(char.codePointAt(0) ?? 0).slice(1, -1)})`,
    )
    .join(", ");

// Where in the form a field the daemon names is; a name of an entry can't be told apart from its value there.
function placeOf(
  field: string,
  problem: ToolServerProblem | null,
  form: ServerForm,
): string {
  const [list, rest] = [
    field.split(".", 1)[0] ?? "",
    field.replace(/^[^.]*\.?/, ""),
  ];
  if (list === "args" && rest !== "") {
    const row = form.args[Number(rest)];
    return row === undefined ? "args" : valueField("args", row.id);
  }
  if (list !== "env" && list !== "headers") {
    return field;
  }
  const same = (row: ValueRow) =>
    row.name.trim().toLowerCase() === rest.trim().toLowerCase();
  if (rest === "") {
    const row =
      problem === "tooMany"
        ? undefined
        : form[list].find((one) => isRefusedName(one.name, problem));
    return row === undefined ? list : nameField(list, row.id);
  }
  const row =
    problem === "twice" ? form[list].findLast(same) : form[list].find(same);
  if (row === undefined) {
    return list;
  }
  return problem === "twice"
    ? nameField(list, row.id)
    : valueField(list, row.id);
}

// The daemon doesn't say which header has a name it uses itself, so the likeliest is marked.
const isRefusedName = (name: string, problem: ToolServerProblem | null) =>
  problem !== "reservedHeader" ||
  /^(host|content-.*|accept.*|connection|cookie|mcp-.*|transfer-encoding|te|upgrade|proxy-.*|origin|last-event-id|keep-alive|trailer|expect|sec-.*)$/i.test(
    name.trim(),
  );

export interface ServerRefusal {
  field: string;
  problem: ToolServerProblem | null;
  letters: string | null;
}

// A saved value the daemon can't use any more has to be entered again, so its box opens.
export function withLost(
  { field, problem }: ServerRefusal,
  form: ServerForm,
): ServerForm {
  if (problem !== null) {
    return form;
  }
  if (field === "key") {
    return form.keptKey.kind === "kept"
      ? { ...form, keptKey: { kind: "lost" } }
      : form;
  }
  const place = placeOf(field, problem, form);
  const lost = (list: RowList) =>
    form[list].map((row) =>
      valueField(list, row.id) === place ? { ...row, isLost: true } : row,
    );
  return {
    ...form,
    args: lost("args"),
    env: lost("env"),
    headers: lost("headers"),
  };
}

// A refusal of the daemon as a line at its field.
export function refusedFault(
  { field, problem, letters }: ServerRefusal,
  form: ServerForm,
): [string, Fault] {
  const place = placeOf(field, problem, form);
  const at = (key: ServerKey, filling?: Filling): [string, Fault] => [
    place,
    filling === undefined ? { key } : { key, filling },
  ];
  switch (problem) {
    case null:
      return at("err.again");
    case "mixedLetters":
      return [
        place,
        {
          key: "err.mixed",
          filling: { chars: lettersText(letters ?? "") },
          canConfirm: true,
        },
      ];
    case "empty":
      return at(EMPTY[field] ?? "err.secret");
    case "tooLong":
      return [place, tooLong(LIMIT[field] ?? MAX_VALUE)];
    case "twice":
      return at(field.startsWith("headers") ? "err.headerTwice" : "err.twice");
    case "badCharacter":
      return at("err.badCharacterAny");
    default:
      return at(PROBLEM[problem] ?? "err.other");
  }
}

function sentValue(
  row: ValueRow,
  list: RowList,
  moved: boolean,
): NewToolServerArg {
  if (keepsValue(row, list, moved)) {
    return { secret: { keep: row.kept ?? "" } };
  }
  return row.isSecret ? { secret: { value: row.value } } : { text: row.value };
}

const sentNamed = (form: ServerForm, list: "env" | "headers", moved: boolean) =>
  form[list].map((row) => ({
    name: row.name,
    value: sentValue(row, list, moved),
  }));

// The form as it is sent (MCP1 Methods).
export function serverOfForm(
  form: ServerForm,
  saved: ToolServerView | null,
): NewToolServer {
  const moved = isMoved(form, saved);
  const base = {
    name: form.name,
    confirmName: form.isNameConfirmed,
    allProjects: form.allProjects,
  };
  if (form.kind === "program") {
    return {
      ...base,
      setup: {
        kind: "program",
        command: form.command,
        args: form.args.map((row) => sentValue(row, "args", moved)),
        env: sentNamed(form, "env", moved),
      },
    };
  }
  const key = keepsKey(form, saved)
    ? { keep: form.keptKey.kind === "kept" ? form.keptKey.id : "" }
    : form.key.trim() === ""
      ? null
      : { value: form.key };
  return {
    ...base,
    setup: {
      kind: "service",
      address: form.address,
      addressSecret: form.hidesPath,
      keepAddressRest: restFate(form, saved) === "kept" ? form.rest : null,
      header: form.header,
      key,
      headers: sentNamed(form, "headers", moved),
    },
  };
}

const plain = (form: ServerForm) => {
  const rows = (list: readonly ValueRow[]) =>
    list.map(({ name, value, isSecret, kept }) => [
      name,
      value,
      isSecret,
      kept,
    ]);
  return JSON.stringify([
    form.kind,
    form.name,
    form.allProjects,
    form.command,
    rows(form.args),
    rows(form.env),
    form.address,
    form.hidesPath,
    form.rest,
    form.key,
    form.keptKey.kind,
    form.header,
    rows(form.headers),
  ]);
};

// Whether anything differs from what the form opened with (B8); a choice of the kind alone is no input.
export function isTouched(form: ServerForm, start: ServerForm): boolean {
  return plain({ ...form, kind: start.kind }) !== plain(start);
}

// Whether a save changes more than the name or where the server shows, so that svapna asks again (MCP4 A2).
export function changesSetup(form: ServerForm, start: ServerForm): boolean {
  const { name, allProjects } = start;
  return isTouched({ ...form, name, allProjects }, start);
}

// How the key goes out: `Authorization` gets "Bearer" unless the key has a scheme of its own (MCP1 C3).
export function isSentAsBearer(header: string, key: string): boolean {
  return (
    header.trim().toLowerCase() === DEFAULT_HEADER.toLowerCase() &&
    !/\S\s+\S/.test(
      key.trim().replace(/^(authorization:\s*)?(bearer\s+)?/i, ""),
    )
  );
}
