// Colours for the finished code blocks of an answer (B1 HL): a rehype step, so it makes elements and never an HTML string.
import dockerfile from "highlight.js/lib/languages/dockerfile";
import powershell from "highlight.js/lib/languages/powershell";
import { common, createLowlight } from "lowlight";

export const HIGHLIGHT_MAX_CHARS = 50_000;
const LINE_MAX_CHARS = 2_000;
const ANSWER_MAX_CHARS = 200_000;
const KEPT_BLOCKS = 200;

const lowlight = createLowlight({ ...common, dockerfile, powershell });

interface Hast {
  type: string;
  tagName?: string;
  value?: string;
  properties?: { className?: unknown };
  children?: Hast[];
  position?:
    | {
        start: { offset?: number | undefined };
        end: { offset?: number | undefined };
      }
    | undefined;
}

const kept = new Map<string, Hast[]>();

function coloured(language: string, code: string): Hast[] {
  const key = `${language}\n${code}`;
  const found = kept.get(key);
  if (found !== undefined) {
    return found;
  }
  const made = lowlight.highlight(language, code).children as Hast[];
  const [oldest] = kept.keys();
  if (kept.size >= KEPT_BLOCKS && oldest !== undefined) {
    kept.delete(oldest);
  }
  kept.set(key, made);
  return made;
}

function languageOf(code: Hast): string | null {
  const names = code.properties?.className;
  const name = Array.isArray(names)
    ? names.find((n): n is string => String(n).startsWith("language-"))
    : undefined;
  const language = name?.slice("language-".length).split(",")[0]?.toLowerCase();
  return language !== undefined && lowlight.registered(language)
    ? language
    : null;
}

function isClosed(pre: Hast, source: string): boolean {
  const lines = source
    .slice(pre.position?.start.offset, pre.position?.end.offset)
    .split(/\r\n|\r|\n/);
  const fence = /^(`{3,}|~{3,})/.exec(lines[0] ?? "")?.[1];
  const last = (lines.at(-1) ?? "").replace(/^[\s>]*/, "").trimEnd();
  return (
    fence !== undefined &&
    lines.length > 1 &&
    last.length >= fence.length &&
    last === (fence[0] ?? "").repeat(last.length)
  );
}

function fits(code: string): boolean {
  return (
    code.replace(/\n$/, "").length <= HIGHLIGHT_MAX_CHARS &&
    code.split("\n").every((line) => line.length <= LINE_MAX_CHARS)
  );
}

function walk(
  node: Hast,
  source: string,
  done: boolean,
  left: { chars: number },
): void {
  for (const child of node.children ?? []) {
    const [code] = child.children ?? [];
    if (child.tagName !== "pre" || code?.tagName !== "code") {
      walk(child, source, done, left);
      continue;
    }
    const language = languageOf(code);
    const text = (code.children ?? []).map((c) => c.value ?? "").join("");
    if (
      language !== null &&
      text.length <= left.chars &&
      fits(text) &&
      (done || isClosed(child, source))
    ) {
      left.chars -= text.length;
      code.children = coloured(language, text);
    }
  }
}

export function colourCode({ done }: { done: boolean }) {
  return (tree: Hast, file: { value: unknown }): void => {
    walk(tree, String(file.value), done, { chars: ANSWER_MAX_CHARS });
  };
}
