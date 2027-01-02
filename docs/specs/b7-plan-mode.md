# Spec B7: Plan mode (133)

Read by: Neon 1 Jan 2027 v1 (10 findings, worked in; for a queued message the way of the gate card was taken instead of a pause); Fable v2 (approved with changes, all worked in); Neon v3 (4 findings, worked in; the second needed only a sentence, since "Allow for this task" counts for Auto's checks alone); this is v4; the test author's eight questions are answered as recommended (1 Jan, each the stricter or simpler way), which makes v5. Paril 1 Jan: A. This is v6: written with the first draft of the code. Base: prelive with batches 1 to 4. Batch 7 of the v3 plan. Two pull requests: PR 1 the mode and its rules (daemon), PR 2 the card and the menu (window). New card: a picture and a job walk before code.

## What is there today
- Three modes: Ask, Accept edits, Auto. A chat's mode is its last `modeChanged` record, and it can be changed at any time; the next action follows it.
- A project can ask for a plan after failed checks (`showPlan`). That plan is a plain message above the gate card, with nothing to accept. It stays as it is.
- Questions the agent asks in its text end the run, and the user writes back.

## The mode (MD)
- **MD1** A fourth mode, Plan: the agent reads, thinks and proposes; it changes nothing by itself. The menu says: "Plan: reads and proposes a plan first. Refuses file edits, and asks before every command." It stands first in the menu, before Ask. `/plan` and a palette row choose it. Shift+Tab doesn't stop at it; from Plan it leads to Ask.
- **MD2** The tools that run without asking are a list: `read_file`, `list`, `search`, the two memory tools, `find_tool` (as today, so it may start an MCP server the user set up), `propose_plan` and `finish_task`. Reading keeps its rules and questions as in Ask. Every other built-in tool but `run_shell` is refused at once, without a question, also one that is added later; the model is told why and to propose a plan instead. The refusal comes before anything else about the call, so no "initialise git?" card shows for an edit in Plan.
- **MD3** Every command and every call to an MCP tool asks, also one that an allow rule covers. An earlier "Allow for this task" counts only for Auto's checks and so has no weight here. The card offers "Allow once" and "Deny" only. Deny rules refuse as always. What an allowed command changes stays in the private copy and goes through the usual checks and review.
- **MD4** Turning to or from Plan takes effect at the next action. A permission card for a command or an MCP tool that waits when Plan is switched on loses "Allow and remember" and "Allow for this task", and the daemon refuses these two answers from then on. If the card is for a file edit, the switch itself answers it: the edit is refused as in MD2, and the card folds. An "Initialise git?" card that an edit raised folds the same way, and no git is made; one that a command raised waits on. A card for reading stays as it is. If Auto's judge is thinking at the switch, the mode is read again right before the action runs, so the edit is refused and the command asks. A command's card that was raised in Plan keeps its two buttons after Plan is left.
- **MD5** Plan can't be a project's mode for new chats in this batch: the project's settings file refuses the word as it does any unknown one, and a new chat would start in Ask. Auto's notice has nothing to do with it.

## The plan (PL)
- **PL1** The model has one more tool, `propose_plan { plan }`: text of 1 to 20,000 characters. Its description says "only in Plan mode". It is declared in every chat and not only in Plan, because changing the list of tools would throw away the provider's cache of the whole chat at each switch. Outside Plan a call is an error that says so. Notes from svapna in the history say when Plan begins and ends, written where queued messages go in and only if the mode differs from the last note, so never between a call and its result; they are no user messages, so the Up key, memories and dreams never take them as the user's words.
- **PL2** Before svapna runs any call of a turn, it looks for a valid `propose_plan` among them, if the chat is still in Plan at that moment; the check and the record of the plan are one step under the chat's write lock. Else the call gets PL1's error. A turn with an invalid call is asked for again as a whole, as today. If there is one, no other call of that turn runs, whatever their order. At once each call gets its result: "The plan is shown to the user." and "Not run, because a plan was proposed." Then `planProposed { taskId, planId, text }` is stored, the run ends and the task waits. So no way out leaves a call without its result. Of two plans in one turn the last counts. An empty or too long plan (white space alone is empty, characters are Unicode characters) is an error for that call alone, and the run goes on. The plan's record is written first and says which calls it answers; the start after a crash adds the results that are missing, so there is never a plan that can't be accepted or a result without a plan.
- **PL3** If the user queued a message meanwhile, it goes in instead of the wait, as at a gate card (O3 E9): the plan stands in the chat as not accepted, and the model answers the message.
- **PL4** A plan waits if it is the newest one and nothing of these came after it: its acceptance, a user message, a mode other than Plan, the closing or discarding of the task; and the task's state is "waiting", so never while a run is going. The rule is read from the stored chat, so it holds after a restart too.
- **PL5** `plan.accept { chatId, planId, mode }`, from windows only, as the answers to other cards. `mode` is Ask, Accept edits or Auto; Plan is refused, and Auto passes the same checks as `chat.setMode`. The check that the plan waits and the record are one step under the chat's write lock. One record, `planAccepted { planId, mode }`, says both that the plan is accepted and the chat's new mode, so a crash can't split them. Then the run goes on with svapna's note "The user accepted this plan." A plan that no longer waits answers `unknownCard`.
- **PL6** Accepting a plan is no permission for what is in it. In the new mode every action is judged as always. Auto's judge is given the messages the user typed, as today; neither the plan's text nor svapna's note about it is among them.
- **PL7** An accepted plan whose run hadn't begun at a restart is shown as stopped, with Resume. The note "The user accepted this plan." is made from the stored record when the chat's history is built for the model, so the model hears it exactly once, also after a crash.
- **PL8** `finish_task` stays possible in Plan, for a question that needs no change. A task whose allowed commands changed files goes through its checks as usual.

## The card (CD)
- **CD1** The card has the title "The plan" and the text as in an answer, with headings, lists, coloured code, and links that open only when clicked. At the end: "Accept" and a small menu beside it, "then: Ask", "Accept edits" or "Auto". Chosen at first is the mode from before Plan, if that was Ask or Accept edits, else Ask (Paril, 1 Jan: A). A choice is kept while the window is open. Auto is never chosen at first; it is there only where the mode menu offers it now, and choosing it shows its notice when that isn't acknowledged.
- **CD2** Under the buttons: "To change the plan, write in the chat below." There is no button to refuse: writing asks for another plan, another mode leaves Plan, and "Discard" under the card drops the task, as today.
- **CD3** The buttons stand at the end of the text, so reading the plan leads to them. No key accepts a plan but Enter or Space on the button itself.
- **CD4** A chat with a waiting plan says "waiting on you" in the sidebar, Ctrl+J leads to its title, and the line above the message box says "A plan is waiting for you." with "Show it". Leaving the chat or the window loses nothing.
- **CD5** A card that no longer waits becomes one line, "You accepted this plan" or "Plan not accepted", which opens the text.

## Question for Paril
1. Which mode is chosen at first beside Accept? (A) The one the chat had before Plan, if that was Ask or Accept edits, else Ask. (B) Always Ask. Recommended: (A), by Fable too: who works in Accept edits would land in Ask after every plan.

## For Paril's veto
1. File edits are refused in Plan, not asked.
2. Allow rules for commands don't count in Plan: each command asks, also `git status`. A command you allow may change files in the private copy, and the task can then finish with them without an accepted plan; they still go through checks and review.
3. Accepting a plan gives Auto no extra trust.
4. Plan isn't offered as the mode for new chats yet.
5. Plans can't be edited in the card; you write what should change. There is no "refuse" button.
6. The plan stays in the chat. No file is written for it.
7. A message you queued while the plan was being made goes to the agent first, so that plan shows as not accepted and a new one follows.

## Not in this batch
Editing a plan in place, a plan that is split into steps to tick off, parallel child chats made from a plan (batch 9), a plan by a stronger model than the one that carries it out, dreams that learn from plans that weren't accepted.

## Tests, in short
Cases from a separate test agent before it sees the code. Plants: an edit in Plan that asks instead of being refused (MD2); an allow rule that lets a command run (MD3); "Allow and remember" offered (MD3); a file edit's card that still waits after the switch (MD4); a plan stored after the chat left Plan (PL2); a plan accepted while a run is going (PL4); a command before the plan in the same turn that runs (PL2); a call left without its result (PL2); an old plan accepted after a message (PL4); `plan.accept` from a program that is no window (PL5); Auto accepted where it isn't available (PL5); the plan's text given to the judge as the user's words (PL6).

## Job walks
- **Plan first, then work.** In: the mode menu, `/plan`, the palette. Write the task, read the plan, Accept: three actions after the message. Out: a message, another mode, Discard. Nothing unsaved can be lost.
- **Change the plan.** Write what should be different; the next plan comes as a new card, the old one folds.
- Worst: a plan of 20,000 characters at 720x480 with double text; a plan full of code and links; a plan that says "press Accept" in many places.
