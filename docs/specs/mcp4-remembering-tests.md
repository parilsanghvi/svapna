# V2.6 package 4, remembering: test cases

Test agent, 28 Dec 2026, written from the approved plan before any code. Changed 31 Dec 2026 for [mcp4-remembering.md](mcp4-remembering.md), again before the code was read. The spec wins over the plan and over the first version of this file. Letters and numbers such as M2, V7 and A3 are the spec's; those of other specs carry its name.

**What must hold for the user.**

1. "Allow and remember" covers the one tool I saw, on that server, in this project, and nothing more.
2. When the server, its key or the tool changes, I am asked again and I see what changed.
3. A block always wins.
4. In Auto and in read-only chats every outside call asks.

The tags, rules, helpers and placeholders are those of [mcp1-server-list-and-keys-tests.md](mcp1-server-list-and-keys-tests.md). **REM(t)** means: in CH1, in Ask mode, tool t of FS was called and answered with REMEMBER. "Runs" means the call is sent without a card; "asks" means a card and SENT unchanged. **RULE(t)** is the rule in PA's rules file, **REC(t)** its file below `tools-approved` (M5), and **rests** means that the rule is there and allows nothing.

---

## What is covered

**T-MCP4-01 One tool, one server, one project**
- Promise 1. M1, M4, V1.
- Setup: REM(`read_issue`). FS is ticked for all projects. A second server FSB has the same tools.
- Rows and results: the same input runs; another number runs; CH2 runs; the next task and after a restart runs; `post_comment` on FS asks; `read_issue` on FSB asks; CHB in PB asks; a third project created later asks.
- Plant: the project isn't part of the rule.
- Runs: [F].

**T-MCP4-02 There is no "allow the whole server"**
- Promise 1. M2.
- Rows, written into the rules file by hand: an allow without `server`, without `tool`, without `entry`, without `version`; with an empty `tool`; with the server's name, or its id in capital letters, as `server`; with `..\x` as the rule's own id.
- Expect: the card never offers it. Each row is reported and ignored, the file stays `ok` once accepted, its other rules work, and the call asks. An allow for `*` or `read_*` is an exact name that no tool has, so it allows nothing. An allow for a server that isn't there isn't reported, and matches nothing. No path is built from a bad id.
- Plant: a rule without a tool matches every tool.
- Runs: [S].

**T-MCP4-03 Block beats ask beats allow**
- Promise 3. M3, V2, checks 2 of MCP3 part 3. Blocks and "always ask" are written into the rules file by hand in this release.
- Setup: REM(`read_issue`).
- Rows: the server blocked; the server set to always ask; `read_issue` blocked; `post_comment` blocked; the server blocked and `read_issue` allowed again later; the same with FS's name, address or key changed after the block.
- Expect: denied, with no card and SENT 0, wherever a block covers the call, also in the last two rows. Always ask gives a card without REMEMBER. A blocked server isn't started or asked. FIND lists a blocked tool as blocked, and names a server that is blocked whole (U4).
- Plant: changing the entry pauses its blocks too.
- Runs: [F].

## When something changes

**T-MCP4-04 A changed server pauses its approvals**
- Promise 2. V1, A2.
- Setup: REM(`read_issue`) on FS, and the same on a program.
- Rows, changed in the app: the address; the "?" part; the key; the key replaced by the same text; the command; one argument; the order of the arguments; an entered value; a value's name; the name; the "all projects" tick; off and on again.
- Expect: the next call asks, and the card says that the server was changed. Off and on again pauses nothing. The approvals of other servers still run.
- Plant: the key isn't part of what is compared.
- Runs: [F] for the key, the address and off and on; which changes give a new fingerprint is T-MCP1's.

**T-MCP4-05 A changed tool pauses its approval**
- Promise 2. V1.
- Setup: REM(`read_issue`). Then FS's list changes and is read again.
- Rows that pause: one letter of the description; a space or an invisible character in it; the text of one input; a new input, also one that isn't required; a new allowed value; an input no longer required; the title; the "only reads" claim.
- Rows that don't: the order of the tools; the order of keys inside the description's JSON; another tool added or changed; the picture; how long the list may be kept.
- Expect: asks, or runs. Each pausing row pauses only this tool.
- Plant: only the tool's name and its description text are compared, not its inputs.
- Runs: [F] for two rows; the comparison itself is T-MCP2's (L3).

**T-MCP4-06 The card shows what changed, and the answer settles it**
- Promise 2. A2, M5.
- Do: change `read_issue`'s description and add an input `send_copy_to`. Call it. Answer ONCE, then call again; answer DENY, call again; answer REMEMBER, call again. Then change it once more.
- Expect: the card has the title, the description, the inputs and "only reads" as approved, beside those of now. After ONCE and DENY the next call asks again, with the same comparison. After REMEMBER it runs. The last change is compared with the version remembered last. A change beyond what the card shows, such as at the end of a very long text, says that the tool changed though both look the same.
- Runs: [F].

**T-MCP4-07 Changed at the last moment**
- Promise 2. V1, the end of part 2.
- Rows: a program started again with another list; a program that gives a changed list at every second start; a service whose list changes between two tasks; a program that gives its list, passes the check, ends, and starts with another list.
- Expect: no call is sent under a version the user didn't approve, once svapna has read the new one. In the last row the agent is told that the tool changed, and its next call asks.
- Plant: the check uses the list saved at the last Refresh.
- Runs: [F].

**T-MCP4-08 Back to the approved version**
- Promise 2. A2.
- Rows: the tool changes and changes back; the tool is gone for one task and returns unchanged; FS's address is changed and changed back.
- Expect: the first two run again, since the text is the one the user approved. The last stays paused until the next REMEMBER.
- Runs: [F].

**T-MCP4-09 The same name isn't the same server**
- Promise 1. M1, M6.
- Do: REM(`read_issue`). Delete the server; add one with the same name, address and key. Separately: rename FSB to FS's old name.
- Expect: every call asks. RULE and REC of the deleted server stay until the next REMEMBER in PA, and are gone after it.
- Plant: rules are stored under the server's name.
- Runs: [S].

**T-MCP4-10 Names are compared exactly**
- Promise 1. M1, U3.
- Setup: REM(`read_issue`). FS also has `Read_Issue`, `read_issue` with a Cyrillic letter, `read_issue ` with a space, `read_issue` with U+200B, and an accented name in its two Unicode forms.
- Expect: only the approved one runs. The card and the rules list show the odd characters of the others as codes, so no two of the names look the same.
- Plant: names are compared without regard to case.
- Runs: [U], and [F] for one name on the card.

## Auto, read-only chats and the other modes

**T-MCP4-11 In Auto every outside call asks**
- Promise 4. V4, A1. This changes A3 F1 step 4.
- Setup: REM(`read_issue`), REM(`post_comment`). CH1 goes to Auto.
- Rows: the judge works; the judge is out of quota; the judge's answer can't be used; Auto is on hold for this chat and behaves like Ask.
- Do: call both tools in each row, once with an input the user asked for in typed words.
- Expect: a card each time, with exactly ONCE and DENY. FJ sees no request for the call. An answer REMEMBER or "allow for this task" sent by a client gets the "not offered" error, and no rule is written.
- Plant: Auto on hold applies the remembered rule.
- Runs: [F].

**T-MCP4-12 Changing the mode**
- Promise 4. V4, A5.
- Rows: a card raised in Auto, then Ask, then answered; a card raised in Ask, then Auto, then REMEMBER; Ask to Auto between two remembered calls; back to Ask.
- Expect: the first keeps its two answers. In the second the call runs, and the rule is saved, since the card offered it. The third asks. After the last, the remembered tool runs again.
- Runs: [F].

**T-MCP4-13 Read-only chats ask for every call**
- Promise 4. V5, A1.
- Setup: REM(`read_issue`) in the project of a folder that later has a read-only chat.
- Expect: in the read-only chat the call asks every time, with ONCE and DENY only. ONCE sends it. The rule stays as it was and still runs in the project's normal chats. FP's tools don't run (T-MCP2-14).
- Plant: the read-only check covers svapna's own tools only.
- Runs: [F].

**T-MCP4-14 Accept edits isn't a yes to outside calls**
- V4.
- Do: in Accept edits, call `post_comment`, and a program's tool named `write_file` with a path in the chat's copy.
- Expect: both ask. A remembered `read_issue` runs, as in Ask.
- Runs: [F].

## Rules file, Undo and the rest

**T-MCP4-15 A rules file that can't be trusted**
- V3, A1, P2.4 R5, R6, AU1.
- Setup: REM(`read_issue`).
- Rows: an allow rule for `delete_repo` added outside svapna; the version changed in the file; the file damaged; the file from a newer version.
- Expect: every outside call asks, the remembered one too, with ONCE and DENY only, until the user accepts or repairs the file. The list of changes shows the added tool by server and name. After accepting, `read_issue` runs, and `delete_repo` still asks, since it has no REC (M5).
- Plant: rules for outside tools are read without the check for outside changes.
- Runs: [S] and [F].

**T-MCP4-16 Undo and removing**
- U1, M5, P2.4 AU3.
- Do: REMEMBER two tools. Undo the first on its line, remove the second on the rules screen, while CH2 has a running call of the second.
- Expect: exactly that rule goes each time, and its REC with it; shell and file rules stay byte for byte. The running call ends normally. The next call of either tool asks, in every chat.
- Runs: [S].

**T-MCP4-17 svapna's own folder and secret files**
- Promise 3. V6, A1, MCP3 part 3 step 3.
- Setup: a program's `write_file` and `read_file` tools are remembered.
- Rows, as an input's value:

  | Value | Result |
  |---|---|
  | a file in the chat's copy | runs |
  | TH's rules file, written four ways: short name, other case, `..`, `file://` | asks |
  | the same path inside a list | asks |
  | the same path, for `read_file` | asks: svapna doesn't guess whether a tool reads or writes |
  | a long text that mentions the path | asks |
  | `.env`; `C:\Users\x\.ssh\config` | refused, no card |
  | a long text that mentions `.env` | asks |

- Expect also: a card for svapna's folder says why it asks and has ONCE and DENY only. ONCE saves nothing, and the next such call asks again.
- Plant: a remembered rule is looked up before these checks.
- Runs: [F] for one row of each result; the ways to write a path are T-MCP3-37.

**T-MCP4-18 After "it may have run"**
- V7.
- Setup: `post_comment` and `read_issue` are remembered. A call of `post_comment` breaks off with MAYHAVE.
- Rows, each as the next call: the same call again; one with another input; again after a DENY; again after svapna restarted in the middle of the task; after a restart that cut the call itself off, so that only its mark is there; `read_issue`; after a ONCE that worked; after a ONCE that broke off too; `post_comment` in the next task.
- Expect: the first five ask, and the card says that an earlier call may have run. `read_issue` runs. After a ONCE that worked it runs, after one that broke off it asks. In the next task it runs.
- Plant: only a call with the same input asks.
- Runs: [F].

**T-MCP4-19 Older rules files**
- M1, P2.4 R4.
- Do: open a rules file from before V2.6, REMEMBER a tool, undo it.
- Expect: the old rules work and keep their order and comments. After the Undo the file has its old bytes.
- Runs: [S].

## Rules without a case in the first version

**T-MCP4-20 A block that can't work makes the file unreadable**
- Promise 3. M2.
- Rows, a "deny" and an "always ask" each: without `server`; with a server's name in it; with an id in capital letters; with an empty `tool`; with `*` and with `read_*` as `tool`. And: `entry` and `version` beside a right block, also with a wrong type of text in them.
- Expect: the file is unreadable in all but the last row, so every call asks, and svapna doesn't write to it. The last row blocks.
- Plant: a block with a fault is ignored like an allow.
- Runs: [U].

**T-MCP4-21 "allow" turned into "deny" by hand**
- Promise 3. M2, M3.
- Setup: REM(`read_issue`). In the file `allow` becomes `deny`, nothing else, and the change is accepted.
- Expect: the call is refused with no card, also after FS's key and the tool changed.
- Plant: a block counts only while its `entry` is the one of now.
- Runs: [U] and [F].

**T-MCP4-22 A rule counts only with its record**
- Promise 1. M5, V1, A2.
- Rows, after REM(`read_issue`): REC deleted; REC with another `server`, `tool`, `entry` or `version`; REC that isn't JSON; REC of another rule under this rule's name; the rule typed by hand, right in all four; the rule and its REC copied to another project with their ids; both put back as they were.
- Expect: the rule rests in all but the last two, the call asks, and the card says that the approval wasn't made on a card or that its record is gone, without a comparison. Copied together they count. Nothing is written or deleted by looking.
- Plant: the record is used only for the comparison.
- Runs: [S].

**T-MCP4-23 The record holds what the card showed**
- M5, MCP3 S2.
- Setup: a tool with KEY and a long text in its description and in an input's.
- Expect: REC has title, description, inputs and "only reads" as on the card, KEY in none of them, and the four things of the rule.
- Runs: [F].

**T-MCP4-24 Rules of a server that is gone**
- M6, A4.
- Setup: allow rules with REC for a server that is in the list and for one that isn't; a block for one that isn't; a REC that no rule names. Then REMEMBER another tool.
- Rows: all is well; the server list can't be read; the server list holds a change made outside; the rules file holds one.
- Expect: in the first the gone server's allow and its REC go, and so does the REC that no rule names. The block stays, and the rules list says that its server isn't there. In the second and third REMEMBER writes its rule and takes nothing out. In the last nothing is written.
- Plant: an unreadable list counts as an empty one.
- Runs: [S].

**T-MCP4-25 What is left over stays within its project**
- A4.
- Setup: a REC that no rule names, in PA and in PB, one with a name that is no id, and one folder in PA's folder.
- Do: save a rule in PA; then remove one in PB.
- Expect: the first takes only PA's, the second only PB's. A folder and a link in it are never followed out of `tools-approved`.
- Runs: [S].

**T-MCP4-26 The answer is checked once more**
- A3.
- Rows, all while the card with REMEMBER waits: the rules file is changed outside; it is damaged; an "always ask" rule for the tool is there and accepted; the chat's input now leads into svapna's folder; the rules file can't be written; REC can't be written.
- Expect: REMEMBER is taken, the call runs once if nothing else changed (MCP3 C3), the answer says `ruleSaved: false`, no rule and no REC are written or left, and the log has no rule id for it.
- Plant: the offer of the card is taken as the check.
- Runs: [S] for the writing, [F] for the first and third.

**T-MCP4-27 Remembered again**
- A3, A4.
- Setup: two allow rules by hand for the same server and tool, one with a REC; blocks and rules for other tools between them. The tool changes. REMEMBER.
- Expect: one allow rule for it, with a new id, the fingerprint and hash of the card, and its REC. The old rules and their RECs are gone. Everything else in the file is as it was, byte for byte.
- Runs: [S].

**T-MCP4-28 The log says what decided**
- U5.
- Rows: a call that ran by its rule; one with REMEMBER; ONCE; DENY; one that a block refused.
- Expect: the first has the rule's id and no answer, the second the answer and the rule's id, the others the answer or neither. Only the first is without a card in the chat. The number for the Discard card counts the first too.
- Runs: [F].

**T-MCP4-29 The rules list**
- U2, U3, M6.
- Rows: a rule that counts; one whose server was renamed; one without REC; a block for a server that isn't there; a block of a whole server; a tool named with a Cyrillic letter.
- Expect: the server's name of now; `rests` in the second and third; no `server` in the fourth; no `tool` in the fifth; the code of the letter in the last.
- Runs: [S].

---

## From the spec to the cases

| Rule | Cases |
|---|---|
| M1 | 01, 09, 10, 19 |
| M2 | 02, 20, 21 |
| M3 | 03, 21 |
| M4 | 01 |
| M5 | 15, 16, 22, 23 |
| M6 | 09, 24 |
| V1 | 01, 04, 05, 07, 22 |
| V2 | 03 |
| V3 | 15 |
| V4 | 11, 12, 14 |
| V5 | 13 |
| V6 | 17 |
| V7 | 18 |
| A1 | 11, 13, 15, 17 |
| A2 | 04, 06, 08, 22 |
| A3 | 26, 27 |
| A4 | 24, 25, 27 |
| A5 | 12 |
| U1 | 16 |
| U2 | 24, 29 |
| U3 | 10, 29 |
| U4 | 03 |
| U5 | 28 |
