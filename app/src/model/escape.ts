// Text a card shows, split so every invisible or misleading code point becomes a visible `<U+XXXX>` escape (P2.6 P2, N5).
export type Piece = { text: string } | { escape: string };

const ESCAPED =
  /^(?:[\p{Cc}\p{Cf}\u2028\u2029\p{Default_Ignorable_Code_Point}]|(?! )\p{Zs})$/u;

function needsEscape(ch: string, code: number, oneLine: boolean): boolean {
  if (ch === "\n" || ch === "\t") {
    return oneLine;
  }
  if (code >= 0xd800 && code <= 0xdfff) {
    return true;
  }
  return ESCAPED.test(ch);
}

export function escapeCode(code: number): string {
  return `<U+${code.toString(16).toUpperCase().padStart(4, "0")}>`;
}

export function escapePieces(text: string, oneLine = false): Piece[] {
  const pieces: Piece[] = [];
  let plain = "";
  for (const ch of text) {
    const code = ch.codePointAt(0) ?? 0;
    if (needsEscape(ch, code, oneLine)) {
      if (plain !== "") {
        pieces.push({ text: plain });
        plain = "";
      }
      pieces.push({ escape: escapeCode(code) });
    } else {
      plain += ch;
    }
  }
  if (plain !== "") {
    pieces.push({ text: plain });
  }
  return pieces;
}

// For a title or a label, which takes a string only.
export function escapedText(text: string, oneLine = false): string {
  return escapePieces(text, oneLine)
    .map((p) => ("text" in p ? p.text : p.escape))
    .join("");
}
