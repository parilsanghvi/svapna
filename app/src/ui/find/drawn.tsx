// The text of a chat's rows as they are drawn, for find: rows off the screen are drawn to a string with every detail open (B2 FC2, Q4).
import type { ReactElement } from "react";
import { placesOf } from "../../model/finds";
import { AllOpen } from "../parts/Fold";

// What is drawn but no part of the chat's words, and tool results, which are counted on their own, with svapna's words between the parts of one.
const LEFT_OUT =
  '.sr-only, [aria-hidden="true"], .row-time, .date-line, button:not(.fold), input, textarea, select, [data-tool-result], [data-tool-detail]';

const BLOCKS = new Set(
  "ADDRESS ARTICLE ASIDE BLOCKQUOTE BR DD DETAILS DIV DL DT FIELDSET FIGURE FOOTER FORM H1 H2 H3 H4 H5 H6 HEADER HR LI MAIN NAV OL P PRE SECTION SUMMARY TABLE TBODY TD TFOOT TH THEAD TR UL".split(
    " ",
  ),
);

// A run of text with no block in between, and where each of its text nodes starts.
export interface Piece {
  text: string;
  nodes: { node: Text; at: number }[];
}

export function piecesOf(root: ParentNode): Piece[] {
  const pieces: Piece[] = [];
  let now: Piece = { text: "", nodes: [] };
  const end = () => {
    if (now.text !== "") {
      pieces.push(now);
      now = { text: "", nodes: [] };
    }
  };
  const visit = (parent: ParentNode) => {
    for (const node of parent.childNodes) {
      if (node instanceof Text) {
        now.nodes.push({ node, at: now.text.length });
        now.text += node.data;
      } else if (node instanceof Element && !node.matches(LEFT_OUT)) {
        const isBlock = BLOCKS.has(node.tagName);
        if (isBlock) {
          end();
        }
        visit(node);
        if (isBlock) {
          end();
        }
      }
    }
  };
  visit(root);
  end();
  return pieces;
}

function rangeOf(piece: Piece, from: number, to: number): Range {
  const range = document.createRange();
  const spot = (at: number, isEnd: boolean): [Text, number] => {
    const i = piece.nodes.findLastIndex((n) =>
      isEnd ? n.at < at : n.at <= at,
    );
    const found = piece.nodes[Math.max(i, 0)];
    return [found?.node ?? new Text(), at - (found?.at ?? 0)];
  };
  range.setStart(...spot(from, false));
  range.setEnd(...spot(to, true));
  return range;
}

export interface Drawn {
  count: number;
  range: (at: number) => Range | null;
}

// The finds in what is on the page now.
export function drawnFinds(roots: readonly ParentNode[], query: string): Drawn {
  const spots = roots
    .flatMap(piecesOf)
    .flatMap((piece) =>
      placesOf(piece.text, query).map((at) => ({ piece, at })),
    );
  return {
    count: spots.length,
    range: (i) => {
      const spot = spots[i];
      return spot === undefined
        ? null
        : rangeOf(spot.piece, spot.at, spot.at + query.length);
    },
  };
}

type ToHtml = (element: ReactElement) => string;

let toHtml: ToHtml | null = null;

export async function loadDrawing(): Promise<void> {
  toHtml ??= (await import("react-dom/server")).renderToStaticMarkup;
}

const MARKUP =
  /<(\/?)([a-zA-Z][\w-]*)((?: [\w:.-]+(?:="[^"]*")?)*)(\/?)>|[^<]+/g;
const ATTRIBUTE = / ([\w:.-]+)(?:="([^"]*)")?/g;
const ESCAPED = /&(?:amp|lt|gt|quot|#x27);/g;
const PLAIN = new Map([
  ["&amp;", "&"],
  ["&lt;", "<"],
  ["&gt;", ">"],
  ["&quot;", '"'],
  ["&#x27;", "'"],
]);
// What LEFT_OUT looks at; nothing else is taken over, so no address and no handler is.
const KEPT = new Set([
  "class",
  "aria-hidden",
  "data-tool-result",
  "data-tool-detail",
]);

const plain = (text: string) =>
  text.replace(ESCAPED, (code) => PLAIN.get(code) ?? code);

// React's own markup as elements off the page; no HTML parser runs (P1.6 N1).
function treeOf(markup: string): DocumentFragment {
  const top = document.createDocumentFragment();
  let at: ParentNode & Node = top;
  for (const [all, close, tag, attributes, isVoid] of markup.matchAll(MARKUP)) {
    if (tag === undefined) {
      at.appendChild(new Text(plain(all)));
    } else if (close === "/") {
      at = at.parentElement ?? top;
    } else {
      const el = document.createElement(tag);
      for (const [, name = "", value = ""] of (attributes ?? "").matchAll(
        ATTRIBUTE,
      )) {
        if (KEPT.has(name)) {
          el.setAttribute(name, plain(value));
        }
      }
      at.appendChild(el);
      if (isVoid !== "/") {
        at = el;
      }
    }
  }
  return top;
}

// The words of a row with all its details open.
export function textsOf(row: ReactElement): string[] {
  if (toHtml === null) {
    return [];
  }
  const markup = toHtml(<AllOpen value={true}>{row}</AllOpen>);
  return piecesOf(treeOf(markup)).map((p) => p.text);
}
