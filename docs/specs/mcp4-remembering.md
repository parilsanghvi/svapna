# V2.6 MCP4: "Allow and remember" for an outside tool

31 Dec 2026. Built from the plan approved on 26 Dec (questions 3, 4, 7 and 10, defaults 1 to 4 and 7) and the answers of 28 and 29 Dec. Cases: T-MCP4-01 to 19. It builds on P2.4 (rules, answers, Undo), MCP1 (an entry's fingerprint) and MCP3 (checks, card, call). A line marked **(new)** is an engineering default that no earlier list held; it is open to Paril's veto.

The build switch of MCP3 stays until the screens of package 5 are in, since the cards can't be shown before.

## 1. The rule

- **M1** An outside rule stands in the project's rules file beside the others, `class = "outside"`:

  | Field | What it holds |
  |---|---|
  | `server` | the server's id from the list, never its name |
  | `tool` | the tool's name, compared exactly, character by character. Only a rule that blocks or always asks may leave it out; it is then for the whole server |
  | `entry` | only for allow: the entry's fingerprint (MCP1 R5) when the user answered |
  | `version` | only for allow: the hash of the tool as the card showed it (MCP2 L3) |

- **M2** An allow rule without one of the four is invalid: reported and ignored, as other invalid allow rules are. So is one whose id isn't a UUID in small letters; no path is ever built from such an id. A rule that blocks or always asks is invalid, and so makes the file unreadable (P2.4 R5: everything asks), when its `server` is missing or isn't a UUID in small letters, such as a server's name, or when it has an empty `tool` or a `*` in `tool`. A block that can't work must not look as if it did. `entry` and `version` are ignored on it, so turning a saved "allow" into "deny" blocks. There is no way to allow a whole server.
- **M3** Block beats always ask, and both beat allow. Blocks and "always ask" hold for the server's id whatever changes in its entry. In this release they are written by hand.
- **M4** Rules count for the project of the file, also for a server ticked for all projects.
- **M5** **(new)** Beside the rules file, svapna keeps the tool as it was approved, in the form the card showed it, so with keys blanked out and long texts cut: `tools-approved\<project>\<rule>.json`, with the rule's `server`, `tool`, `entry` and `version`. It serves to show what changed, and an allow rule counts only with its file (V1). So a rule typed or edited by hand doesn't allow an outside tool. Whoever copies the rule and its file as well is the same user, a risk P2.4 R6 has already.
- **M6** **(new)** An allow rule whose server is gone matches nothing, since ids are never used again. svapna takes it out, with its file of M5, the next time "Allow and remember" writes that rules file, and only while the rules are `ok` and the server list can be read and holds no change that waits for the user. A rule that blocks or always asks stays, whatever happens to its server. If its server isn't in the list, the rules list shows it with a note that it is for a server that isn't there.

## 2. When a call runs without a card

In the order of MCP3 part 3. Step 2 gets its third refusal: a server or a tool that a rule blocks is refused before anything starts. After step 6 a call runs without a card when all of these hold; else the card shows.

- **V1** An allow rule names this server and this tool, its `entry` is the entry's fingerprint now, its `version` is the hash of the tool in the list as step 4 has it now, not in a list saved earlier, and its file of M5 is there and says the same four things.
- **V2** No "always ask" rule covers the call.
- **V3** The project's rules are `ok`. While they are changed outside or unreadable, every outside call asks, as other allow rules rest then (P2.4 R5, R6).
- **V4** The chat is in Ask or Accept edits. In Auto every outside call asks, also while Auto is on hold and acts like Ask. The judge isn't asked. The mode is read when this step comes.
- **V5** The chat isn't read-only.
- **V6** The input names no path into svapna's folder and mentions neither it nor a secret file (MCP3 part 3, step 3).
- **V7** No call of this tool on this server in this task ended with "it may have run", by its result or by a mark without a result (MCP3 R1), since the user last allowed one on a card. Else it asks, whatever the input, also after a restart; the card says that an earlier call may have run.

A remembered call goes on as MCP3 C3 says: `prepare` compares the entry and the tool with the rule's. If something changed in that moment, nothing is sent, the agent is told, and its next call asks.

## 3. The card and the answer

- **A1** The card offers "Allow and remember" between "Allow once" and "Deny" when V2 to V6 hold and no rule covers the call already (V1). So it isn't offered while the rules file is unreadable or was changed outside: a rule written then wouldn't count yet, and nothing of M5 and M6 is touched before the user has seen the change. The card says why the button is missing (package 5). Any other answer that a client sends is "not offered".
- **A2** If there is an allow rule for this server and tool that V1 stops, the card says why: the server was changed, or the tool, with the title, the description, the inputs and "only reads" as approved beside those of now (M5). If the file of M5 is missing or says something else, it says that this approval wasn't made on a card or that its record is gone; if both look the same, that the tool changed in a part that isn't shown, such as the end of a very long text. "Allow once" and "Deny" leave the rule as it is, so the next call asks with the same comparison. If the tool or its text goes back to what was approved, the rule counts again. A server that was changed and changed back stays paused, since its revision is new (MCP1 R5).
- **A3** "Allow and remember" goes by P2.4 A3: V2, V3, V5 and V6 are checked once more and the rule is written; if one of them fails now, the call runs once, the answer says `ruleSaved: false`, and nothing is written. Then the answer is stored with the rule's id, and the call goes on as after "Allow once": the checks of MCP3 C3, `prepare`, the mark and `send`. What is written is what the card showed: its fingerprint and its hash. Every allow rule for the same server and tool is replaced in the same write. If the write fails, the call runs once, the answer says `ruleSaved: false`, and nothing of M5 stays behind.
- **A4** Under the lock that P2.4 R4 has for each project's rules file: first the new file of M5, then the rules file, then the old files of M5 go. A stop in between leaves at most a file that no rule names; it goes the next time svapna saves or removes a rule there, under the same lock, only in that project's folder, and only when M6's conditions hold.
- **A5** A card raised in Ask keeps its answers when the chat goes to Auto: "Allow and remember" still saves the rule and runs this call (P2.4 M4). A card raised in Auto keeps its two.

## 4. Undo, the rules list, the log

- **U1** Undo on the chat's line and removing on the rules list work as for other rules (P2.4 AU3, O9 RW3). A call that runs goes on.
- **U2** `rules.list` and the change list of a file that was changed outside show the server's name now, the tool's name, and whether the rule rests, because the server was changed or because its file of M5 is missing or says something else. **(new)** Whether the tool changed shows only on the card, since the list may be old.
- **U3** Characters in a tool's name that can't be seen, or are of another script, are shown as codes, on the card and in the list, so that two names that look the same don't.
- **U4** `find_tool` lists a tool that a rule blocks as blocked. A server that is blocked whole is named as blocked, and isn't started or asked.
- **U5** The log's record of a call says what decided it: the rule's id, or the answer. A remembered call has no card in the chat; its line has the same words as after a card.

## 5. The protocol

`PermissionAsked.outside` for a call gains `changed?: { server: bool, tool: bool, record: bool, before?: { title?, description?, onlyReads?, input } }` and `mayHaveRun: bool`. `alwaysAllow` holds the tool and the server as text. `RuleClass` gains `outside`, `RuleView` gains `outside?: { serverId, server?, tool?, rests: bool }`, without `server` when it isn't in the list. The protocol's version stays until the screens use this (package 5). An older svapna reads an outside allow rule as an unknown class and ignores it; a block of that class makes the file unreadable there, so everything asks.

## 6. Not in this package

The card's look, the comparison's look, the rules list's look, the lines in the chat and the texts for read-only chats (package 5, pictures first). A block or "always ask" from the app. The judge for outside calls in Auto (decision of 10 December, its own step).

## 7. Cases that differ from this spec

T-MCP4-17: a longer text that mentions svapna's folder asks too (MCP3 part 3, step 3). T-MCP4-02: an allow rule for a server that doesn't exist isn't reported (M6), and `*` in a block makes the file unreadable (M2). T-MCP4-15: accepting a file with an added allow rule doesn't allow that tool (M5), unless its file was copied too. T-MCP4-18: a call with another input asks too (V7).
