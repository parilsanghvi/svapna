// UI-3 NL1: narrow once the chat beside the sidebar would be under 40 times the text size.
export const SIDEBAR_REM = 260 / 14;

const CHAT_REM = 40;

export function isNarrow(width: number, textSize: number): boolean {
  return width + 0.01 < (SIDEBAR_REM + CHAT_REM) * textSize;
}
