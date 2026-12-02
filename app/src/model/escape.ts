// Text a card shows, split so every invisible or misleading code point becomes a visible `<U+XXXX>` escape (P2.6 P2, N5).
export type Piece = { text: string } | { escape: string };

const ESCAPED =
  /^(?:[\p{Cc}\p{Cf}\u2028\u2029\p{Default_Ignorable_Code_Point}]|(?! )\p{Zs})$/u;

function needsEscape(ch: string, code: number): boolean {
  if (ch === "\n" || ch === "\t") {
    return false;
  }
  if (code >= 0xd800 && code <= 0xdfff) {
    return true;
  }
  return ESCAPED.test(ch);
}

export function escapeCode(code: number): string {
  return `<U+${code.toString(16).toUpperCase().padStart(4, "0")}>`;
}

export function escapePieces(text: string): Piece[] {
  const pieces: Piece[] = [];
  let plain = "";
  for (const ch of text) {
    const code = ch.codePointAt(0) ?? 0;
    if (needsEscape(ch, code)) {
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
