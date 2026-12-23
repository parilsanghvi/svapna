// A memory's text: formatted with nothing to press or fetch, or as written when formatting would hide something (M5 ES5, ES6).
import { type ReactNode, useId, useMemo, useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { NODE_COPY } from "../../model/memoryCopy";
import { Escaped } from "../AskCard";
import { Button } from "../parts/Button";

interface Mdast {
  type: string;
  value?: string;
  url?: string;
  title?: string | null;
  alt?: string | null;
  label?: string | null;
  lang?: string | null;
  meta?: string | null;
  depth?: number;
  ordered?: boolean | null;
  start?: number | null;
  checked?: boolean | null;
  children?: Mdast[];
  position?: {
    start: { offset?: number | undefined };
    end: { offset?: number | undefined };
  };
}

// react-markdown is only the parser here: it draws no element, and the tree is drawn below.
function parse(text: string): Mdast {
  const kept: { tree: Mdast } = { tree: { type: "root" } };
  const keep = () => (tree: Mdast) => {
    kept.tree = tree;
  };
  Markdown({
    children: text,
    remarkPlugins: [remarkGfm, keep],
    allowedElements: [],
  });
  return kept.tree;
}

const SHOWN = new Set([
  "root",
  "paragraph",
  "text",
  "emphasis",
  "strong",
  "inlineCode",
  "code",
  "heading",
  "list",
  "listItem",
  "blockquote",
  "break",
  "thematicBreak",
  "table",
  "tableRow",
  "tableCell",
]);

const REFERENCE = /&(?:#\d+|#x[\da-f]+|[a-z][\da-z]*);/i;
const ESCAPE = /\\[!-/:-@[-`{-~]/;

function nothingHidden(node: Mdast, text: string, inTable = false): boolean {
  if (
    !SHOWN.has(node.type) ||
    (node.lang ?? node.meta ?? null) !== null ||
    typeof node.checked === "boolean"
  ) {
    return false;
  }
  const source = text.slice(
    node.position?.start.offset ?? 0,
    node.position?.end.offset ?? text.length,
  );
  if (node.type === "text" && (REFERENCE.test(source) || ESCAPE.test(source))) {
    return false;
  }
  if (node.type === "inlineCode" && inTable && source.includes("\\|")) {
    return false;
  }
  const children = node.children ?? [];
  if (
    node.type === "table" &&
    children.some((r) => r.children?.length !== children[0]?.children?.length)
  ) {
    return false;
  }
  return children.every((c) =>
    nothingHidden(c, text, inTable || node.type === "table"),
  );
}

// ES5: whether Formatted shows every part of the text.
export function canFormat(text: string): boolean {
  return (
    !text.includes("\0") &&
    !text.includes("\r") &&
    !text.startsWith("\ufeff") &&
    nothingHidden(parse(text), text)
  );
}

function drawAll(nodes: readonly Mdast[] | undefined): ReactNode {
  return (nodes ?? []).map((node, i) => <Drawn key={i} node={node} />);
}

function plain(...parts: (string | null | undefined)[]): ReactNode {
  return (
    <Escaped
      text={parts.filter((p) => p !== null && p !== undefined).join(" ")}
    />
  );
}

function Table({ rows }: { rows: readonly Mdast[] }) {
  const [head, ...rest] = rows;
  return (
    <div className="md-table">
      <table>
        <thead>
          <tr>
            {(head?.children ?? []).map((c, i) => (
              <th key={i}>{drawAll(c.children)}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rest.map((row, r) => (
            <tr key={r}>
              {(row.children ?? []).map((c, i) => (
                <td key={i}>{drawAll(c.children)}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

// Every leaf goes through Escaped after parsing, and a node with no drawing of its own shows its words and its address.
function Drawn({ node }: { node: Mdast }): ReactNode {
  const inside = drawAll(node.children);
  switch (node.type) {
    case "paragraph":
      return <p>{inside}</p>;
    case "heading":
      return <p className="body-heading">{inside}</p>;
    case "emphasis":
      return <em>{inside}</em>;
    case "strong":
      return <strong>{inside}</strong>;
    case "inlineCode":
      return <code>{plain(node.value)}</code>;
    case "code":
      return (
        <>
          {(node.lang ?? null) !== null && <p>{plain(node.lang, node.meta)}</p>}
          <pre>{plain(node.value)}</pre>
        </>
      );
    case "blockquote":
      return <blockquote>{inside}</blockquote>;
    case "list":
      return node.ordered === true ? (
        <ol start={node.start ?? 1}>{inside}</ol>
      ) : (
        <ul>{inside}</ul>
      );
    case "listItem":
      return (
        <li>
          {typeof node.checked === "boolean" &&
            (node.checked ? "[x] " : "[ ] ")}
          {inside}
        </li>
      );
    case "break":
      return <br />;
    case "thematicBreak":
      return <hr />;
    case "table":
      return <Table rows={node.children ?? []} />;
    default:
      return (
        <>
          {plain(node.value, node.alt)}
          {inside}
          {(node.label ?? node.url ?? node.title ?? null) !== null && (
            <>
              {" "}
              {plain(
                typeof node.label === "string" ? `[${node.label}]` : null,
                node.url,
                node.title,
              )}
            </>
          )}
        </>
      );
  }
}

export function FormattedBody({ text }: { text: string }) {
  const tree = useMemo(() => parse(text), [text]);
  return <div className="memory-body md">{drawAll(tree.children)}</div>;
}

export function BodyAsWritten({ text }: { text: string }) {
  return (
    <pre className="ask-block memory-written">
      <Escaped text={text} />
    </pre>
  );
}

// ND2, ND7: the switch says why the text isn't formatted.
export function BodySection({
  text,
  outside,
}: {
  text: string;
  outside: boolean;
}) {
  const can = useMemo(() => canFormat(text), [text]);
  const [picked, setPicked] = useState<boolean | null>(null);
  const label = useId();
  const why = useId();
  const formatted = can && (picked ?? !outside);
  const empty = /^[ \n\t]*$/.test(text);
  return (
    <section>
      <div className="memory-section-head">
        <h2 id={label}>{NODE_COPY.text}</h2>
        {!empty && (
          <div
            className="memory-switch"
            role="group"
            aria-labelledby={label}
            aria-describedby={outside || !can ? why : undefined}
          >
            <Button
              kind="ghost"
              aria-pressed={formatted}
              aria-describedby={can ? undefined : why}
              disabled={!can}
              onClick={() => {
                setPicked(true);
              }}
            >
              {NODE_COPY.formatted}
            </Button>
            <Button
              kind="ghost"
              aria-pressed={!formatted}
              onClick={() => {
                setPicked(false);
              }}
            >
              {NODE_COPY.asWritten}
            </Button>
          </div>
        )}
      </div>
      {(outside || (!empty && !can)) && (
        <div id={why} className="memory-note">
          {outside && (
            <div>
              {empty || can ? NODE_COPY.outside : NODE_COPY.outsideShort}
            </div>
          )}
          {!empty && !can && <div>{NODE_COPY.hides}</div>}
        </div>
      )}
      {empty ? (
        <p className="memory-note">{NODE_COPY.noText}</p>
      ) : formatted ? (
        <FormattedBody text={text} />
      ) : (
        <BodyAsWritten text={text} />
      )}
    </section>
  );
}
