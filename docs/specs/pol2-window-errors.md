# Two small faults in the window (polish package 2)

28 Dec 2026. Paril approved it with the [V2 polish plan](https://claude.ai/artifact/C1UbzVjnSLMuHxktEKZkrC), call 1 (b). Issues 292 and 302 (point 3). Window only: no daemon or protocol change. It amends UI-1 SB5 and SB-3 (the button in the status line), P2.6 P7 (the marks) and M5 KB5 (the alert's text).

## Errors belong to their chat (issue 292)

Today `composerError` is one value for the window, so a send that fails after you switched shows under the chat you are in.

- **WE0 Open.** A chat is open while its message box is on screen. While a page such as Settings, Memory or the dreams covers it, it isn't.
- **WE1 One error per chat.** The line above the message box shows the open chat's own last error and never another chat's. It covers a message that couldn't be sent or queued, a resume, a change of mode, and any other error of that chat that uses this line today.
- **WE2 How long it stays.** It stays through switching chats. It goes, with its mark, when the next request of the same kind in that chat succeeds (sending and queueing are one kind), when the chat starts to run, when its message box is emptied, or when the chat is gone. A new failure replaces the line, but not the mark of a message that is still unsent. "You stopped it" is no error, as today, and a command such as `/remember` never touches the chat's error.
- **WE3 Nothing else moves.** The unsent text stays in that chat's message box, as today. A closed and reopened window starts without errors, as today.
- **WE4 The mark.** When a message fails to send in a chat that isn't open, its sidebar row shows the words "not sent" where "waiting on you" and the state stand, in the style of "waiting on you". It goes when you open the chat; the error line is there. A failed resume or change of mode sets no mark, and neither does leaving a chat after its failure was on screen.
- **WE5 One mark at a time.** "waiting on you" comes before "not sent", and "not sent" before a state such as "stopped". The dot for a finished chat is separate and stays as it is.
- **WE6 Out of sight.** A closed group shows no mark, as for a waiting chat today. With the sidebar hidden, the button in the status line that counts waiting chats counts chats with an unsent message too, and pressing it goes to them after the waiting ones, the longest unsent first. Ctrl+J stays with the waiting chats. While it counts any of them it reads "1 chat needs you" or "3 chats need you"; otherwise its words stay.
- **WE7 Screen readers.** A failure in the open chat is said once, at once, as today. In another chat it is said once with the chat's title first: `<title>: not sent. <error>`, or `<title>: <error>` for a resume or a change of mode. Every failure is said, also when its words are the same as the last one's. Coming back to the chat doesn't say it again.

## The hidden alert text (issue 302, point 3)

The window has one hidden region for urgent messages (`Live.tsx`). It keeps its last text after the problem is solved, and someone reading through the window finds it on every page.

- **LR1 It empties.** When the problem whose text the region holds is gone, the region is emptied. If another problem was said later, the region holds that one and stays.
- **LR2 A stop.** The text of a stopped answer goes when the chat runs again or another chat or page is opened.
- **LR3 One-time messages** of the Memory and dream pages go when that page is left or its next message comes. What `/remember` says when it can't goes with its line.
- **LR4 Silent.** Emptying says nothing, and a message that is still true is never said twice because of it.
- **LR5** The region for calm messages ("Working…", "Copied") is unchanged.

## Before the code

Paril got a picture of the mark, the status-line button and the new words on 28 Dec and asked for no change.

## Worst cases

A 200-character title without a space, 300 chats, 720x480 with double-size text, dark: the title still wraps or is cut as today, and "not sent" is never cut.

## Acceptance

1. Two chats whose sends fail at the same time each show their own error and only it. Opening one clears only its mark.
2. A send that fails after switching: the mark on the right row, nothing under the open chat.
3. A chat deleted while its error shows, or while its send is under way: no error and no mark are left, and no later answer brings one back.
4. A failed change of mode in a chat you left: its line there, no mark.
5. LR1 to LR4 for an error of the Memory page, a settings form, the message box and a stop, two of them open at once included.
6. The daily browser checks pass with a new preview state that shows both marks.
