# Spec C5: keys, the model menu and the usage line (step 5 of the Claude plan)

**Approved by Paril, 29 Dec 2026** (plan: https://claude.ai/artifact/B5dSK3pFYCqrS62Mkds8Pv, calls 2, 3 and 8; model half of issue 262). Builds on [C4](claude4-switching.md). Test cases: [claude5-window-tests.md](claude5-window-tests.md). New screens: the picture comes before the code (development process, "New screens").

## Its job, in five lines

- **Way in:** the model's name beside the mode in the message box; the key card when a key is missing, or "API keys" in the command palette (issue 262 names it "Replace API key").
- **Way out:** Escape, a click outside, or a pick.
- **Clicks for the main job:** two (open, pick) to change this chat's model.
- **Unsaved input:** the text in the message box stays through every step, also through the key card.
- **Worst case:** a 720x480 window at double text size, both keys missing, a long model name from config.toml, a run going.

## The menu

- **W1** The message box shows the chat's model by its short name: "Helium", "Opus 5.6", "Sonnet 5.6". A name svapna doesn't know is shown as it is, cut in the middle when it is long, whole in its tooltip. A chat without a model (no key yet, C3 M1) shows "Choose a model" there, and every line of the menu says "needs a key".
- **W2** The menu opens on "This chat": Gemini Helium, Claude Opus 5.6, Claude Sonnet 5.6, grouped by provider, with the current one ticked. A chat on another model (from config.toml) shows that one as a further line, which stays for the life of the chat.
- **W3** Below it, under "All of svapna": Auto mode's checks, Check at a task's end, Dreams. Each shows its model and opens its own short list. The heading makes plain that these don't belong to this chat.
- **W4** The two checks offer "Same provider as the chat" (the default), Gemini, Claude. Dreams offer Gemini and Claude. A choice that isn't released yet (C3 J5) is not offered, and the line says that Claude can't do this job yet.
- **W5** A model whose provider has no key is offered with "needs a key". Picking it opens the key card for that provider; the change is made once the key is stored, and not made if the card is closed.
- **W6** A pick shows at once as pending and is confirmed by the daemon's event. If it fails, the old model stays, with one line that says so.
- **W7** While a run is going, the menu says: "The next step uses the new model." No other warning, no confirmation.
- **W8** When the user picks a provider for dreams that has no yes yet, the dreams card opens and nothing has changed until its yes (C8 P1). It names the provider, the model, its price and the most a night can cost, and says that dreams read all chats of all projects, whichever model held them (texts: C8). That last sentence stands on the dreams card for everybody, also on the first card and for dreams on Gemini, and in the menu beside the dreams line.
- **W9** The keyboard reaches every line: arrows, Enter, Escape, and focus goes back to the message box.

## The key card

- **K1** The card is for one provider and names it: "Claude API key" or "Gemini API key", with a link to where that provider makes keys. The first start, with no key at all, lets the user choose which one to enter first; one is enough.
- **K2** The palette's "API keys" lists both providers, whether each has a key, and Replace and Remove. Removing asks once and says what stops working: "Chats on Claude will stop until you add a key."
- **K3** `wrongProvider`: "That looks like a Claude key. Save it as your Claude key?" with one button that does so; when a Claude key is already stored, the button says that it replaces it. `notAClaudeKey`: "That isn't a Claude API key. It starts with sk-ant-.", without a button. `notAnApiKey`: "That is an admin key or a login token. svapna needs an API key."
- **K4** The key is never shown, not even in part, and leaves the field when the card closes.

## In the chat

- **C1** A change of model leaves one small line in the chat: "Now on Claude Opus 5.6." Several changes with nothing between them leave one line, or none when the model is the same as before.
- **C2** Notes (C3 T1) show as small status lines among the tool lines, in the order they came, cut at three lines with the rest on a click. They fold away with the tool lines. The picture for this package shows both kinds side by side, a long note and a short remark that Claude sent as ordinary text beside a tool call, and offers Paril two ways: every remark beside a tool call as a status line (recommended: one look, as call 8 meant), or short remarks as normal text, as with Gemini today. The pick changes only the look, and only in chats on Claude; storing, search, copying and requests treat a short remark as text either way. The picture also shows the moment when a remark streams and its tool call hasn't come yet.
- **C3** A decline shows as a stop with Claude's explanation and the buttons C3 D1 allows: "Write a new message" (focuses the box) always; beside it "Switch model" (opens the menu) or "Switch to Gemini". "Switch to Gemini" moves the chat to Gemini Helium (`chat.setModel`); "Continue" then goes on, as after any change of model.
- **C4** Retry lines and stops name the provider that was called.

## The usage line

- **U1** One provider used: as today. Both used: each with its own numbers, the current chat's provider first; on a narrow line the other moves to the tooltip.
- **U2** Claude's numbers add the tokens written to the cache: "in (… cached, … written)".

## Worst cases that must hold

- **V1** 720x480 at double text size: the message box, its Send button and the model's name stay visible, and the open menu scrolls inside the window.
- **V2** A 200-character model name breaks no line and pushes nothing out.
- **V3** The menu open while the daemon goes away: it closes or greys out, and no pick is lost in silence.
- **V4** 30 notes in one task don't bury the answer.

## Must nots

- **UN1** No settings page, and no thinking level in this package (issue 80).
- **UN2** Opening, closing or replaying anything sends no change of model.

## Acceptance checks

- **C5-A1** First start with only a Claude key: from an empty svapna to a finished task without editing a file.
- **C5-A2** Each line of the menu changes what it says it changes, seen in the next request of that job.
- **C5-A3** An agent that didn't write the code looks at the real screens against the picture, and at the ends of tasks on both providers (end-look).

## As built

- **Pictures.** Drawn before the code and reviewed twice. The words are the approved ones of the pictures; they stand once in `app/src/model/modelCopy.ts`, the dreams' in `dreamCopy.ts`. `app/preview/models.html?s=<scene>` shows the real app in the pictures' scenes.
- **W3** A job's list opens in the menu's place, with its name as the way back; Escape goes back one level. The menu ends above the message box.
- **W4** The checks on Gemini read "Gemini Decision 2 and Helium", since two models do them. While dreams are off or were never answered, the menu says "Off", and any pick opens the whole first question.
- **W5** A key that another window stores ends the card, and the pick that waited for it is made. A card closed while its key is being saved keeps the key and drops the pick.
- **W6, V3** One line above the message box says that a pick failed. After a dropped connection it says that svapna didn't confirm the pick, and goes away once the pick turns out to be made.
- **K1** With no key at all the card is headed "Your API key" and offers both providers. When a run waits for the key, "The key is saved." with Continue follows, as before.
- **K3** The window recognises a Claude key in the Gemini card itself, by `sk-ant-`, and sends nothing before its button is pressed. An admin key (`sk-ant-admin`) and a login token (`sk-ant-oat`) aren't API keys of either provider, so they get svapna's refusal and no button. In every other case the field is emptied the moment the key is sent (P1.6 N3).
- **K2** `store.picks.openKeys()` opens "API keys"; its way in is "API keys" in the command palette, after "Dreams" (B2 PA2). It is offered always and is grey while not connected.
- **C1** A run of changes shows its last line, or none when it ends where it began. The event says which model came before.
- **C2** Paril picked the one look on 1 Jan 2027: every remark beside a tool call is a small line and folds away with the tool lines; the newest one stays in view while the chat works. Notes are stored at the end of their message, so the window puts them back in the order of the parts. Until its tool call arrives a remark looks like normal text.
- **C3** `error` carries `declined { explanation, model, needsGemini }`, and the ways on follow from it, from the chat's model now and from the stored keys. After a change of model they stand below its line. A stop for a key says "The key is saved." once one is stored. This window remembers when a key was replaced; after a restart of the window, a rejected key asks to be replaced again.
- **C3** A long reason is cut at three lines, with "Show more". While find is open every cut text shows whole, so a find is always in view (B2 FC4). Find and Ctrl+O read the same rows as the chat shows.
- **C4 S5** A stop after which another model may go on offers Continue, also after a user's Stop and a chat that was too long.
- **C3 J5** That the check at a task's end didn't run is said once until the chat's model changes.
- **U2** `usage.totals` carries `cacheWriteTokens`; it is absent when no call said, and the line then leaves it out.
- **Dreams' prices** are texts for Gemini Helium and Claude Sonnet 5.6; step 8 makes them data.
- Protocol 24 (raised in step 3).
