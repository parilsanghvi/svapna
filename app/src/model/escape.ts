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

const LATIN = /\p{Script=Latin}/u;
const LOOKALIKE =
  /[\p{Script=Cyrillic}\p{Script=Greek}\p{Script=Armenian}\p{Script=Cherokee}\uff21-\uff3a\uff41-\uff5a\u{1d400}-\u{1d7ff}]/u;

// A name svapna shows as its owner's: a letter that passes for a Latin one in a Latin word is a code too (V2.6 MCP5 B2).
export function namePieces(name: string, lines = false): Piece[] {
  const pieces: Piece[] = [];
  for (const word of name.split(/([\p{L}\p{M}]+)/u)) {
    if (!LATIN.test(word) || !LOOKALIKE.test(word)) {
      pieces.push(...escapePieces(word, !lines));
      continue;
    }
    for (const ch of word) {
      pieces.push(
        ...(LOOKALIKE.test(ch)
          ? [{ escape: escapeCode(ch.codePointAt(0) ?? 0) }]
          : escapePieces(ch, true)),
      );
    }
  }
  return pieces;
}

// The first `n` characters and the rest. A letter that passes for another is told by its whole word, so a text is cut after that, never before.
export function splitPieces(
  pieces: readonly Piece[],
  n: number,
): [Piece[], Piece[]] {
  const [head, tail]: [Piece[], Piece[]] = [[], []];
  let room = n;
  for (const piece of pieces) {
    if (room <= 0) {
      tail.push(piece);
      continue;
    }
    if ("escape" in piece) {
      head.push(piece);
      room -= 1;
      continue;
    }
    const chars = Array.from(piece.text);
    if (chars.length <= room) {
      head.push(piece);
    } else {
      head.push({ text: chars.slice(0, room).join("") });
      tail.push({ text: chars.slice(room).join("") });
    }
    room -= chars.length;
  }
  return [head, tail];
}

// A name for a label, which takes a string only.
export const nameText = (name: string, lines = false): string =>
  namePieces(name, lines)
    .map((p) => ("text" in p ? p.text : p.escape))
    .join("");

// For a title or a label, which takes a string only.
export function escapedText(text: string, oneLine = false): string {
  return escapePieces(text, oneLine)
    .map((p) => ("text" in p ? p.text : p.escape))
    .join("");
}
