// What changed in a tool since the user allowed it, as pairs of texts (V2.6 MCP5 D2a); the server's own words on both sides.
import type { OutsideAsk } from "../generated/OutsideAsk";
import { SERVER_COPY, type ServerKey } from "./serverCopy";

type Call = Extract<OutsideAsk, { kind: "call" }>;
type Fields = Readonly<Record<string, unknown>>;

export interface Difference {
  what: ServerKey;
  // The input it is about.
  name: string | null;
  // `null`: it wasn't there, or isn't there any more.
  before: string | null;
  now: string | null;
}

export interface ToolDifferences {
  shown: readonly Difference[];
  // Something else differs that no pair shows.
  isPartHidden: boolean;
}

const TYPE: Readonly<Record<string, string>> = {
  string: "text",
  integer: "whole number",
  number: "number",
  boolean: "true or false",
  array: "list",
  object: "group of values",
  null: "nothing",
};

const isFields = (value: unknown): value is Fields =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const propertiesOf = (schema: Fields): Fields =>
  isFields(schema.properties) ? schema.properties : {};

const requiredOf = (schema: Fields): readonly unknown[] =>
  Array.isArray(schema.required) ? (schema.required as unknown[]) : [];

function typeOf(input: Fields): string {
  const types = (Array.isArray(input.type) ? input.type : [input.type]).filter(
    (type): type is string => typeof type === "string",
  );
  return types.length === 0
    ? "any value"
    : types.map((type) => TYPE[type] ?? type).join(" or ");
}

// One input in a sentence: its type, whether it has to be there, its choices and what the server says of it.
function inputText(schema: Fields, name: string): string {
  const input = propertiesOf(schema)[name];
  if (!isFields(input)) {
    return JSON.stringify(input);
  }
  const says =
    typeof input.description === "string" ? ` ${input.description}` : "";
  const needed = requiredOf(schema).includes(name) ? " Needed." : "";
  const choices = Array.isArray(input.enum)
    ? ` One of ${input.enum.map((one) => JSON.stringify(one)).join(", ")}.`
    : "";
  return `${typeOf(input)}:${needed}${choices}${says}`;
}

// JSON with sorted names, so that only another content counts as another.
function sorted(value: unknown): unknown {
  if (Array.isArray(value)) {
    return value.map(sorted);
  }
  return isFields(value)
    ? Object.fromEntries(
        Object.keys(value)
          .sort()
          .map((key) => [key, sorted(value[key])]),
      )
    : value;
}

const isSame = (a: unknown, b: unknown): boolean =>
  JSON.stringify(sorted(a)) === JSON.stringify(sorted(b));

// A schema without what the pairs show of it.
function restOf(schema: Fields): unknown {
  const rest: Record<string, unknown> = { ...schema };
  delete rest.required;
  rest.properties = Object.fromEntries(
    Object.entries(propertiesOf(schema)).map(([name, input]) => {
      if (!isFields(input)) {
        return [name, null];
      }
      const other: Record<string, unknown> = { ...input };
      delete other.type;
      delete other.description;
      delete other.enum;
      return [name, other];
    }),
  );
  return rest;
}

// What an input's sentence is made from; two that read the same can still differ in it.
function partsOf(schema: Fields, name: string): unknown {
  const input = propertiesOf(schema)[name];
  return isFields(input)
    ? [input.type, input.description, input.enum]
    : (input ?? null);
}

// Inputs that have to be there without being described.
const bareNeeds = (schema: Fields): unknown[] =>
  requiredOf(schema)
    .filter((name) => !(String(name) in propertiesOf(schema)))
    .map(String)
    .sort();

const readsText = (reads: boolean | null | undefined): string =>
  SERVER_COPY[reads == null ? "card.notSaid" : reads ? "card.yes" : "card.no"];

export function toolDifferences(call: Call): ToolDifferences | null {
  const { changed } = call;
  const before = changed?.before;
  if (changed?.tool !== true || before == null) {
    return null;
  }
  const now = changed.now ?? {};
  const shown: Difference[] = [];
  const add = (
    what: ServerKey,
    was: string | null,
    is: string | null,
    name: string | null = null,
  ) => {
    if (was !== is) {
      shown.push({ what, name, before: was, now: is });
    }
  };
  add("chg.titleOf", before.title ?? null, call.title ?? null);
  add("chg.description", before.description ?? null, call.description ?? null);
  const [old, own] = [propertiesOf(before.input), propertiesOf(now)];
  for (const name of new Set([...Object.keys(own), ...Object.keys(old)])) {
    const was = name in old ? inputText(before.input, name) : null;
    const is = name in own ? inputText(now, name) : null;
    add(
      was === null
        ? "chg.newInput"
        : is === null
          ? "chg.goneInput"
          : "chg.changedInput",
      was,
      is,
      name,
    );
  }
  add("chg.reads", readsText(before.onlyReads), readsText(call.onlyReads));
  const readAlike = [...Object.keys(own)].some(
    (name) =>
      name in old &&
      inputText(before.input, name) === inputText(now, name) &&
      !isSame(partsOf(before.input, name), partsOf(now, name)),
  );
  const both = (schema: Fields) => {
    const rest = restOf(schema) as { properties: Fields };
    // An input that is new or gone has a pair of its own.
    const common = Object.entries(rest.properties).filter(
      ([name]) => name in old && name in own,
    );
    return {
      ...rest,
      properties: Object.fromEntries(common),
      needs: bareNeeds(schema),
    };
  };
  return {
    shown,
    isPartHidden:
      shown.length === 0 || readAlike || !isSame(both(before.input), both(now)),
  };
}
