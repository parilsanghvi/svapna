# Spec PC: pictures in chats (issue 269)

Read by: Neon 2 Jan 2027 v3, v6 and v7 (v7 approved), Fable 2 Jan 2027 v4 (approved with changes). This is v7, 2 Jan 2027. Both reviews are worked in, and so are 13 small gaps that the test author found in v5 (Neon read those, Fable didn't).

**Status:** draft. Paril hasn't read it yet. He is away on 2 Jan 2027 and left decisions to the coordinator, which had it built on the recommended answers as a working basis: they aren't Paril's calls, and nothing merges before he has seen this. Batch 8 of v3. Base: prelive dd842bf. Test cases: [b8-pictures-tests.md](b8-pictures-tests.md).

**Decided (Paril):** everything that works with Gemini works with Claude (29 Dec 2026); records are append-only files in the chat's folder (28-29 Nov). **Amends:** P1.2 (chat folder, user message record), P1.4 H and T, P1.6 S6, Q7 and Q9, C1 N11, C3 D4, task-boundary CB5 and CB6, D4 (reading chats), B1 DR2 and DR3, the window's content policy. **Meets:** batch 5 (summaries of long chats) and models on the user's PC (issue 50, not built yet).

Items marked **[Q2]** to **[Q4]** depend on an open question to Paril and are written for the recommended answer:

- **[Q2] How pictures are kept.** Recommended: each picture is its own file in a `pictures` folder inside the chat's folder, and the message only names it. Else: the picture inside the message's line.
- **[Q3] Passwords in a screenshot.** Recommended: one line under the box while a picture is in it, and "Delete picture" on each sent one. Else: only the line, or also a question before every send.
- **[Q4] How long the model keeps seeing a picture.** Recommended: through the task it came in and the next one. Else: until the chat is summarised.

## What this package delivers

- The user pastes or drops a picture into the message box, and the agent sees it, on Gemini and on Claude. Models on the user's PC get no pictures yet (MG8).
- Pictures stay on this PC in the chat's folder, without hidden data, and go when the chat goes.
- Nothing is added to the screen until a picture is there.

## Taking a picture in (IN)

- **IN1 Ways in:** paste into the message box; drop one or more picture files on the window; "Add a picture" in the command palette, which opens the file dialog. When the clipboard holds plain text that isn't only white space, that text is pasted, as today. Otherwise its picture is taken, also when HTML comes with it (a browser's "Copy image").
- **IN2 What is taken:** PNG and JPEG, known by their content, not by their name. Up to 5 in one message. Up to 10 MB each, 8,192 pixels a side and 34 million pixels in one picture, half as many at 16 bits a colour or in a progressive JPEG, which needs more memory to unpack. The chosen library is measured first, and the two numbers are set so that PC-A3's 250 MB hold. 1 MB is 1,048,576 bytes. Anything else is refused with one line that names the reason. When several are dropped and one is refused, the others are taken.
- **IN3** A drop that holds a folder keeps B1's rules. A mix of a folder and pictures starts nothing. The window's Rust side checks the dropped paths under DR5's rules, within 3 seconds, and hands the window a token for them, no path and no bytes. The window answers with the token and the open chat, and the Rust side then reads each file and passes it to the daemon itself (WA1). The layer then says "Drop a folder to start a chat, or pictures to add them". Where there is no message box, or while a dialog is open, pictures aren't taken and the layer keeps B1's text.
- **IN4** Before anything is unpacked, svapna walks through the file's parts without unpacking them: the size in pixels is checked, the turn flag of a JPEG is read, only the parts that make the picture go on to the library (for PNG: `IHDR`, `PLTE`, `tRNS`, `IDAT`, `IEND`), and a JPEG with more than 100 scans is refused. So is one whose scans times pixels are over 400 million, and one over 11 million pixels that stores its colours one after the other without being progressive: the library would need too much time or memory for them.
- **IN5 Cleaning.** svapna unpacks each picture and writes it anew. What isn't picture goes: place, time, camera, comments, small previews, colour profiles, text parts, and anything behind the picture's end. A JPEG that says it is turned is turned, after it was made smaller (IN6), which needs far less memory. The still picture of a moving PNG is taken, and a PNG is never turned. The colour under a part that one can fully see through is set to zero before the picture is made smaller.
- **IN6 Making it smaller.** A picture that is over one of two limits is scaled down to the largest size that fits both: 2,576 pixels on the longer side, and 4,784 squares of 28x28 pixels (so a square picture ends at about 1,930x1,930). It is the rule by which Claude's newer models scale pictures themselves, as published. Gemini's docs name a fixed number of tokens for a picture (Gemini 3 and 4; Helium is checked live). A cleaned picture is at most 2 MB: a PNG over that becomes a JPEG at quality 90, then 80, then 70. A JPEG is written anew at the same steps. One that is still over is refused. Parts that one can see through become white in a JPEG.
- **IN7** One picture is worked on at a time, away from the daemon's other work. The memory for it is given back after it. One that takes over 10 seconds is refused, and the next one starts only when the library has really stopped; IN4's limits are there to make sure that it does. If it never stops, pictures stay off until svapna starts anew, and a line says so. A fault inside the library frees the turn and refuses that picture.
- **IN8** The file's name isn't stored or sent. In the chat a picture is "Picture 1", counted through the chat. It gets its number when it is added; numbers can have gaps, and no two sent or queued pictures share one. The number in the box can change when the daemon starts anew.

## On disk (ST)

- **ST1 [Q2]** Each picture is a file of its own, `pictures\<id>.png` or `.jpg`, in the chat's folder. The id is random. The file is written under another name, flushed and renamed, and never changed after that. `pictures` and each file in it must be a real folder and a real file: svapna opens them without following a link or junction, and one that is a link counts as unreadable (ST9).
- **ST2** The user message's record gets a field of its own, `pictures`: a list of `{ id, number, type, width, height, bytes, sha256 }`. `spans` doesn't change. An older svapna and dreams skip the field and read the text. A message without pictures is stored exactly as today.
- **ST3** The file is on disk before the record that names it. A record never names a picture that was never there.
- **ST4** A message needs text. With pictures alone, Send stays off and says: "Add a few words about the picture." (An older svapna can't read a message without text.)
- **ST5 Queued messages** hold the same list in `queue.json`. Messages come back into the box with their pictures, in one of two ways. *The user pulls one back:* the window fetches the pictures' bytes first, then takes the message out of the queue. *svapna gives them back* (a Stop, MG8): they stay in `queue.json` as returned entries until a window takes them (P1.6 Q7), so the files are safe. That window too fetches the bytes first, and Send waits for it. In both cases the pictures belong to the window that took them (ST6). After a dropped connection the window looks into the queue first: a message that still waits there is taken from there, so the box never holds it twice. After a Stop more than five can come back; then Send is off until five or fewer are left. An older svapna drops the pictures of a queued message, which is accepted and stands in the release notes.
- **ST6 Left over.** A picture that is added but not sent belongs to the window that added it. It is deleted when the user takes it out of the box, when that window's connection ends, and, if a record or the queue doesn't name it, when the daemon starts. A chat whose queue file was damaged and set aside keeps its pictures, since that file may name them. The window keeps the cleaned bytes of every picture in a draft, also of those pulled back or used again. After a new connection it adds them again, and Send waits for that; this is never refused for the count of MG6, which is made again at Send.
- **ST7 Deleting the chat** deletes the folder with its pictures. The check whether everything can be removed looks into it before the first file goes. A delete that was cut off is finished as today. At its start svapna also removes a `pictures` folder that an older svapna left behind in a deleted chat.
- **ST8 Deleting one picture [Q3].** "Delete picture" on a picture in the chat asks once, stores the event `pictureDeleted { id, number }` with its own `seq`, then deletes the file. The event is replayed like `modelChanged` and never enters a request by itself; an older svapna skips it, and the file is gone there too. Each start of the daemon finishes what was cut off. A file that another program holds open is tried again after 1, 5 and 30 seconds, then every 5 minutes and at each start. The window says so until the event `pictureFileGone { id }`, which goes to windows and isn't stored; `chat.get` names the pictures whose file is still there. The message stays and shows "Picture 2, deleted". From the next request on the model gets `[picture 2, left out: deleted by the user]`, and no older picture comes back in its place. The question says that what was already sent can't be called back.
- **ST9 Missing or damaged.** A file that is gone, or whose `sha256` doesn't fit, shows "Picture 2 can't be read" and goes to no model, which gets `[picture 2, left out: it can't be read]`. The chat works on.

## The way to the daemon (WA)

- **WA1** One picture goes in one call, `chat.addPicture`, which answers with its entry. A window that adds a draft's picture again after a new connection says so; then the count of MG6 isn't made. Bytes whose `sha256` this daemon remembers from its own cleaning are taken as they are, so a copy made by "Use again" loses nothing. All others, also after a new start of the daemon, are cleaned like new ones. `chat.send` and `chat.queue` carry only ids. An id that is unknown, of another chat or already sent is refused, and nothing of that message is stored. `chat.dropPicture` takes out one that nothing names yet; `chat.deletePicture` is ST8 and works only on a sent one.
- **WA2** `chat.picture` gives a window one picture. No event, list or log carries a picture's bytes. So five pictures never have to fit through the pipe at once.
- **WA3** A process svapna started can call none of these (P2.4 C1). The agent's file tools reach `pictures\` no more than the rest of svapna's folder.
- **WA4** The protocol gets the next free number.

## What the model gets (MG)

- **MG1** In a request a user message is: its pictures in order, then its text, for every provider. With Claude, tool results come before both, as Claude asks. Before the pictures stands one line of svapna's: `[picture 3, added by the user]`, `[pictures 3 and 4, added by the user]` or `[pictures 3, 4 and 5, added by the user]`. It names only those that are sent; each other one has a line of its own.
- **MG2** Pictures are sent in the request itself. svapna stores nothing at a provider, so Google's and Anthropic's file stores aren't used.
- **MG3** Pictures are read from disk when a request is built and aren't kept in memory between requests.
- **MG4 Which ones [Q4].** A picture stays through the task it came in and the one after it. From the second task after it on, it becomes the line `[picture 2, 1920x1080, left out: from an earlier message]`. When the next task opens with pictures of its own, the older ones become lines at once. Within a task nothing more is taken out, so the beginning of a request stays the same and stays cached. This follows from the records alone. When several lines fit one picture, the first of these is used: deleted, from an earlier message, can't be read, this model can't read pictures.
- **MG5 "Use again"** on a picture in the chat puts a copy of it into the message box.
- **MG6 The most in one task** is 20 pictures and 11 MB, those that stay by MG4 included. Gemini takes at most 20 MB in one request, text and encoding included; Claude is stricter with pictures from the 21st on. A picture that doesn't fit is refused when it is added: "This task holds as many pictures as it can. Finish it, or start a new chat." The count is that of the open task, or of the new message when none is open. Messages that wait in the queue count too. It is made when a picture is added and again when the message is sent or queued. Before a request to Gemini goes out, its whole length is checked against the 20 MB, taken as 20,000,000 bytes; over it, the run stops as too long.
- **MG7 Summaries (batch 5).** A picture in a summarised message becomes the line of MG4 in every request after the summary is stored. The request that asks for the summary keeps the pictures, so that it still fits the provider's cache. Its file stays, so the user still sees it.
- **MG8 A model that can't read pictures.** svapna knows this before sending, from its own table, and a local model counts as one that can't, in this package. With a picture in the box, Send is off and one line says: "<model> can't read pictures. Switch the model or take the picture out." Pictures already in the chat become `[picture 2, left out: this model can't read pictures]` for that model only. Switching back brings them back. A message with a picture that waits in the queue when the user switches to such a model comes back into the box (as after a Stop, P1.6 Q7) with the line above, and so does every message queued behind it, in order, so the model never guesses at what it can't see.
- **MG9** A message that Claude declined (C3 D4) keeps its pictures back together with its text.
- **MG10** Which models can read pictures is set in the table only after the live check has shown it.

## Counting (CO)

- **CO1** A picture counts as a fixed number of tokens, from its size in pixels: width and height each divided by 28 and rounded up, multiplied, at least 1,120 and at most 4,784. That is Claude's rule, with Gemini's fixed number as the least. It is one number for all providers, so a switch changes nothing. A full-screen picture of 1920x1080 counts as 2,691.
- **CO2** This number stands, for each picture that is sent in the request, in every sum that decides something: the history's budget, whether a request fits, batch 5's point for a summary. A picture that a line stands for (MG4, MG7, MG8, ST8, ST9) counts only as the length of that line. The length of the encoded picture never counts as text.
- **CO3** When svapna asks a provider for an exact count, it sends the text alone and adds the fixed number.
- **CO4** What the provider reports after a call is what the usage line and limits use, as today.

## The other readers (OR)

- **OR1 Auto's check** never gets a picture. It sees `[picture left out]` in the message, once for each picture. Words inside a picture are never the user's words: they count like pasted text and allow nothing.
- **OR2 The check at a task's end** sees `[the user added 2 pictures, left out here]`, so it doesn't take the request for incomplete. It can't judge whether the work looks like the picture.
- **OR3 Dreams** don't read pictures and learn nothing from them.
- **OR4** The chat's title, search and Copy use the text alone.

## Passwords and keys in a picture (SE)

- **SE1 [Q3]** While a picture is in the message box, one line under it says: "svapna can't check a picture for passwords or keys before it is sent." No question, no extra click.

## In the window (WI)

**Its job, in five lines**
- **Way in:** paste, drop, or "Add a picture" in the command palette.
- **Way out:** the x on a picture, or Backspace with the picture in focus.
- **Clicks for the main job:** none (Ctrl+V, words, Enter).
- **Unsaved input:** pictures belong to the draft: kept per chat while the app runs, lost when it closes, like the text.
- **Worst case:** 5 pictures and 20 lines of text in a 720x480 window at double text size, with a queue above the box and a run going.

- **WI1** Pictures stand in one row above the text in the box, 48 pixels high, each with its number and an x. Until the daemon has taken it in, a picture shows that it is being read, the line under the box says "Reading a picture." after a second, and Send is off; nothing is sent later by itself. In a chat that is low for its text size they stand beside the text, so that the chat keeps its room.
- **WI2** In the chat they stand above the message's text, at most 160 pixels high, never wider than the message. A click opens one large; Escape closes it, also while it asks about deleting, and focus goes back.
- **WI3** Each has the spoken name "Picture 2, 1920 by 1080". The keyboard reaches each picture and its actions: open, use again, delete.
- **WI4** A picture out of view is loaded when it comes near. A chat with 200 pictures opens as fast as one without (best of three within 10%).
- **WI5** The content policy allows pictures from `blob:` only, which the window makes from the daemon's bytes. No picture is ever loaded from an address, and an answer's markdown makes no picture at all, as today (its text stands there instead). The window gives each `blob:` address back once its picture is out of use.
- **WI6** Drawn before the code. Box, Send, Stop and the model's name stay visible in the worst case. Where the chat is low, the warning about passwords gives way while another line says why Send is off.
- **WI7** If a send fails, text and pictures stay in the box. If the connection goes before the answer comes, Send waits until the chat and its queue are known again; a message that got through leaves the box, so it is never sent twice.
- **WI8** With a picture in the box, one of svapna's own commands doesn't run and a line says that it takes no pictures (text that only starts with `/`, such as a path, is sent as always), Up in an empty text does nothing, and an empty Enter resumes nothing. The Up key brings back a message's text without its pictures; "Use again" is for those.

## Must nots

- **PN1** No picture leaves this PC except in a request of its own chat to that chat's model.
- **PN2** No hidden data of the original is in the stored file or in a request.
- **PN3** No picture, and no part of one, is in a log, an event, the meter or dream state.
- **PN4** A chat without pictures sends, stores and costs exactly what it does today.

## Acceptance checks

- **PC-A1** On each provider's stand-in: paste, ask, a tool call, a second message with a picture, a stop, a restart, a switch to the other provider. Every request follows the rules of its provider, and the picture's bytes are the stored ones.
- **PC-A2** A photo with place, time, preview and a turned flag, and a PNG with text parts and data behind its end: nothing of it is in the file or the request, and the photo stands upright.
- **PC-A3** Broken and cut files, other kinds named `.png`, and "small file, huge picture" files: refused (a JPEG named `.png` is taken), memory stays under 250 MB, the daemon lives.
- **PC-A4** A cut at each step between adding and sending: no record without its file, and nothing left over after the next start.
- **PC-A5** Delete a chat with pictures, with one file held open by another program, and after a cut.
- **PC-A6** An older svapna opens the chat: the text of every sent message is there, and the newer one shows the pictures again.
- **PC-A7** 1,000 random sequences of messages, pictures, task ends, switches and deletes: within a task each request begins with the one before it (except after ST8, ST9, a decline, a summary of batch 5 and a switch of model), at most 20 pictures and 11 MB of them.
- **PC-A8 Live, announced first, under $1:** about 6 calls each on Helium, Opus 5.6 and Sonnet 5.6: one picture, five pictures, a picture beside a tool result, a second request that reads the picture from the cache, and the tokens reported against CO1. It also settles whether Gemini's 20 MB still hold.

## New parts

- A picture library for the daemon, in Rust, for PNG and JPEG only (the `image` crate with just these two, or `png` and a JPEG crate). It reads untrusted files, so the package gets the security review. Version by the versions rule.

## Settled by Claude, for Paril's veto

- A message needs text (ST4).
- No name of the file is kept (IN8).
- The three ways in, and no new button (IN1).
- The limits of a task (MG6) and the numbers of CO1.
- PNG and JPEG only. GIF, WebP, PDF: not now.
- The end check doesn't get pictures (OR2).
- Large pictures are shrunk instead of refused, and only the shrunk copy is kept (IN2, IN6). 2 MB for each stored picture, 10 seconds to read one (IN7).
- Pictures are unpacked inside the daemon, in no separate process that could be killed (IN7). Accepted risk: a hostile file that gets past IN4 and hangs the library turns pictures off until the next start.
- Pictures on models on the user's PC: not in this package.
- Pictures in a queued message are lost when an older svapna is started in between (ST5).

## Not in this package

Pictures the agent finds itself (files in the project, web pages, screenshots, results of outside tools); pictures a model makes; drawing on a picture; reading text out of it.

## Sources (read 1 Jan 2027)

- Claude: https://platform.claude.com/docs/en/build-with-claude/vision
- Gemini: https://ai.google.dev/gemini-api/docs/image-understanding (20 MB a request, 3,600 pictures) and https://aistudio.google.com/docs/media-resolution (1,120 tokens a picture for Gemini 3 and 4; Helium isn't named, so PC-A8 checks it)
