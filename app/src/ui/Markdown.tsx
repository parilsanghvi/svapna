// Model text as markdown: GFM tables and autolinks, raw HTML dropped, no remote images, links only through open_url (P1.6 S4, N1, A5); finished code is coloured (B1 HL).
import { memo } from "react";
import Markdown, { type Components, type Options } from "react-markdown";
import remarkGfm from "remark-gfm";
import { type AnswerFiles, markFiles } from "../model/fileNames";
import { colourCode } from "../model/highlight";
import { Button } from "./parts/Button";
import { CopyButton } from "./Workspace";

type PluggableList = NonNullable<Options["rehypePlugins"]>;

const plugins = [remarkGfm];
const FINISHED: PluggableList = [[colourCode, { done: true }]];
const WRITING: PluggableList = [[colourCode, { done: false }]];

// UI-1 LY4: two levels lower, so the model's words never outrank svapna's.
const HEADINGS: Components = {
  h1: "h3",
  h2: "h4",
  h3: "h5",
  h4: "h6",
  h5: "h6",
  h6: "h6",
};

interface Hast {
  type: string;
  value?: string;
  children?: Hast[];
}

function textOf(node: Hast): string {
  return node.value ?? (node.children ?? []).map(textOf).join("");
}

export const MarkdownText = memo(function MarkdownText({
  text,
  done,
  onLink,
  files = null,
  onFile,
}: {
  text: string;
  done: boolean;
  onLink: (url: string) => void;
  files?: AnswerFiles | null;
  onFile?: (files: AnswerFiles, path: string, key: string) => void;
}) {
  const components: Components = {
    ...HEADINGS,
    a: ({ href, children }) => (
      <a
        className="md-link"
        role="link"
        tabIndex={0}
        title={href}
        onClick={(e) => {
          e.preventDefault();
          if (href !== undefined) {
            onLink(href);
          }
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter" && href !== undefined) {
            onLink(href);
          }
        }}
      >
        {children}
      </a>
    ),
    pre: ({ node, children }) => (
      <div className="md-code">
        <pre>{children}</pre>
        <CopyButton
          text={node === undefined ? "" : textOf(node).replace(/\n$/, "")}
        />
      </div>
    ),
    code: ({ node, children, ...rest }) => {
      const path = node?.properties.dataFile;
      if (files === null || typeof path !== "string") {
        return <code {...rest}>{children}</code>;
      }
      const nth = Number(node?.properties.dataNth);
      const key = `change:in:${files.taskId}:${path}${nth > 1 ? `#${String(nth)}` : ""}`;
      return (
        <Button
          kind="ghost"
          className="file-name"
          data-from={key}
          onClick={() => {
            onFile?.(files, path, key);
          }}
        >
          <code>{children}</code>
        </Button>
      );
    },
    img: ({ alt }) => <span className="md-img">{alt ?? ""}</span>,
    table: ({ children }) => (
      <div className="md-table">
        <table>{children}</table>
      </div>
    ),
  };
  const plugged = [
    ...(files === null ? [] : [[markFiles, files] as const]),
    ...(done ? FINISHED : WRITING),
  ] as PluggableList;
  return (
    <div className="md">
      <Markdown
        remarkPlugins={plugins}
        rehypePlugins={plugged}
        skipHtml
        components={components}
      >
        {text}
      </Markdown>
    </div>
  );
});
