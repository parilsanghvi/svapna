// Model text as markdown: GFM tables and autolinks, raw HTML dropped, no remote images, links only through open_url (P1.6 S4, N1, A5).
import { memo } from "react";
import Markdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";

const plugins = [remarkGfm];

// UI-1 LY4: two levels lower, so the model's words never outrank svapna's.
const HEADINGS: Components = {
  h1: "h3",
  h2: "h4",
  h3: "h5",
  h4: "h6",
  h5: "h6",
  h6: "h6",
};

export const MarkdownText = memo(function MarkdownText({
  text,
  onLink,
}: {
  text: string;
  onLink: (url: string) => void;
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
    img: ({ alt }) => <span className="md-img">{alt ?? ""}</span>,
    table: ({ children }) => (
      <div className="md-table">
        <table>{children}</table>
      </div>
    ),
  };
  return (
    <div className="md">
      <Markdown remarkPlugins={plugins} skipHtml components={components}>
        {text}
      </Markdown>
    </div>
  );
});
