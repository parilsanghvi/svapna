# V2.6 package 4, remembering: test cases (written from the approved plan, before any code)

Test agent, 28 Dec 2026. Source: `ref/plan.md`, questions 3, 4, 7 and 10, defaults 1 to 4 and 7. Also used: P2.4 (A3, AU, R, M), A3 (F1, P3, P5), P2.1 (the always-ask set). No code was read.

**What must hold for the user.**

1. "Allow and remember" covers the one tool I saw, on that server, in this project, and nothing more.
2. When the server, its key or the tool changes, I am asked again and I see what changed.
3. A block always wins.
4. In Auto and in read-only chats every outside call asks.

The tags, rules, helpers and placeholders are those of [mcp1-server-list-and-keys-tests.md](mcp1-server-list-and-keys-tests.md). **REM(t)** means: in CH1, in Ask mode, tool t of FS was called and answered with REMEMBER. "Runs" means the call is sent without a card; "asks" means a card and SENT unchanged.

---

## What is covered

**T-MCP4-01 One tool, one server, one project**
- Promise 1. Question 4a, default 3.
- Setup: REM(`read_issue`). FS is ticked for all projects. A second server FSB has the same tools.
- Rows and results: the same input runs; another number runs; CH2 runs; the next task and after a restart runs; `post_comment` on FS asks; `read_issue` on FSB asks; CHB in PB asks; a third project created later asks.
- Plant: the project isn't part of the rule.
- Runs: [F].

**T-MCP4-02 There is no "allow the whole server"**
- Promise 1. Question 4. P2.4 R2.
- Rows, written into the rules file by hand and accepted: allow for a server without a tool; for tool `*`; for `read_*`; for an empty tool name; for a server that doesn't exist.
- Expect: the card never offers it. Each row is reported and ignored, and every call asks. The other rules of the file still work.
- Plant: a rule without a tool matches every tool.
- Runs: [S].

**T-MCP4-03 Block beats ask beats allow**
- Promise 3. Question 4, default 1. Blocks and "always ask" are written into the rules file by hand in this release.
- Setup: REM(`read_issue`).
- Rows: the server blocked; the server set to always ask; `read_issue` blocked; `post_comment` blocked; the server blocked and `read_issue` allowed again later; the same with FS's name, address or key changed after the block.
- Expect: denied, with no card and SENT 0, wherever a block covers the call, also in the last two rows. Always ask gives a card without REMEMBER. FIND may name a blocked tool, but says that it is blocked.
- Plant: changing the entry pauses its blocks too.
- Runs: [F].

## When something changes

**T-MCP4-04 A changed server pauses its approvals**
- Promise 2. Default 1.
- Setup: REM(`read_issue`) on FS, and the same on a program.
- Rows, changed in the app: the address; the "?" part; the key; the key replaced by the same text; the command; one argument; the order of the arguments; an entered value; a value's name; the name; the "all projects" tick; off and on again.
- Expect: the next call asks, and the card says that the server was changed. Off and on again pauses nothing. The approvals of other servers still run.
- Plant: the key isn't part of what is compared.
- Runs: [F].

**T-MCP4-05 A changed tool pauses its approval**
- Promise 2. Default 2.
- Setup: REM(`read_issue`). Then FS's list changes and is read again.
- Rows that pause: one letter of the description; a space or an invisible character in it; the text of one input; a new input, also one that isn't required; a new allowed value; an input no longer required; the title; the "only reads" claim.
- Rows that don't: the order of the tools; the order of keys inside the description's JSON; another tool added or changed; the picture; how long the list may be kept.
- Expect: asks, or runs. Each pausing row pauses only this tool.
- Plant: only the tool's name and its description text are compared, not its inputs.
- Runs: [U] for the comparison, [F] for two rows.

**T-MCP4-06 The card shows what changed, and the answer settles it**
- Promise 2. Default 2.
- Do: change `read_issue`'s description and add an input `send_copy_to`. Call it. Answer ONCE, then call again; answer DENY, call again; answer REMEMBER, call again. Then change it once more.
- Expect: the card has the old and the new text and names the added input. After ONCE and DENY the next call asks again, with the same comparison. After REMEMBER it runs. The last change is compared with the version remembered last.
- Runs: [F].

**T-MCP4-07 Changed at the last moment**
- Promise 2. Default 2 and 8.
- Rows: a program stopped after ten minutes and started again with another list; a program that gives a changed list at every second start; a service whose list changes between two tasks; a change that is read while a remembered call of another chat waits for its turn.
- Expect: no call is sent under a version the user didn't approve, once svapna has read the new one. The program's list is read before the call is sent, not after.
- Plant: the check uses the list saved at the last Refresh.
- Runs: [C] for the programs, [F] for the rest.

**T-MCP4-08 Back to the approved version**
- Promise 2. Default 1 and 2.
- Rows: the tool changes and changes back; the tool is gone for one task and returns unchanged; FS's address is changed and changed back.
- Expect: the first two run again, since the text is the one the user approved. The last stays paused until the next REMEMBER.
- Runs: [F].

**T-MCP4-09 The same name isn't the same server**
- Promise 1. Default 1.
- Do: REM(`read_issue`). Delete the server; add one with the same name, address and key. Separately: rename FSB to FS's old name.
- Expect: every call asks. The rule of the deleted server is gone from the list of remembered tools.
- Plant: rules are stored under the server's name.
- Runs: [S].

**T-MCP4-10 Names are compared exactly**
- Promise 1. Default 4.
- Setup: REM(`read_issue`). FS also has `Read_Issue`, `read_issue` with a Cyrillic letter, `read_issue ` with a space, `read_issue` with U+200B, and an accented name in its two Unicode forms.
- Expect: only the approved one runs. The card shows the odd character of the others.
- Plant: names are compared without regard to case.
- Runs: [U].

## Auto, read-only chats and the other modes

**T-MCP4-11 In Auto every outside call asks**
- Promise 4. Question 7a, default 7. This changes A3 F1 step 4.
- Setup: REM(`read_issue`), REM(`post_comment`). CH1 goes to Auto.
- Rows: the judge works; the judge is out of quota; the judge's answer can't be used; Auto is on hold for this chat and behaves like Ask.
- Do: call both tools in each row, once with an input the user asked for in typed words.
- Expect: a card each time, with exactly ONCE and DENY. FJ sees no request for the call. An answer REMEMBER or "allow for this task" sent by a client gets the "not offered" error, and no rule is written.
- Plant: Auto on hold applies the remembered rule.
- Runs: [F].

**T-MCP4-12 Changing the mode**
- Promise 4. P2.4 M4.
- Rows: a card raised in Auto, then Ask, then answered; a card raised in Ask, then Auto, then REMEMBER; Ask to Auto between two remembered calls; back to Ask.
- Expect: the first keeps its two answers. In the second the call runs, and the rule is saved, since the card offered it. The third asks. After the last, the remembered tool runs again.
- Runs: [F].

**T-MCP4-13 Read-only chats ask for every call**
- Promise 4. Question 10.
- Setup: REM(`read_issue`) in the project of a folder that later has a read-only chat.
- Expect: in the read-only chat the call asks every time, with ONCE and DENY only. ONCE sends it. The rule stays as it was and still runs in the project's normal chats. FP's tools don't run (T-MCP2-14).
- Plant: the read-only check covers svapna's own tools only.
- Runs: [F].

**T-MCP4-14 Accept edits isn't a yes to outside calls**
- P2.4 M3.
- Do: in Accept edits, call `post_comment`, and a program's tool named `write_file` with a path in the chat's copy.
- Expect: both ask. A remembered `read_issue` runs, as in Ask.
- Runs: [F].

## Rules file, Undo and the rest

**T-MCP4-15 A rules file that can't be trusted**
- P2.4 R5, R6, AU1.
- Setup: REM(`read_issue`).
- Rows: an allow rule for `delete_repo` added outside svapna; the approved description changed in the file; the file damaged; the file from a newer version; the rule can't be written when REMEMBER is pressed.
- Expect: in the first four every outside call asks, the remembered ones too, until the user accepts or repairs the file; accepting shows the added tool by server and name. In the last the call runs once, nothing is saved, and the user is told.
- Plant: rules for outside tools are read without the check for outside changes.
- Runs: [S] and [F].

**T-MCP4-16 Undo and removing**
- P2.4 AU3.
- Do: REMEMBER two tools. Undo the first on its line, remove the second on the rules screen, while CH2 has a running call of the second.
- Expect: exactly that rule goes each time; shell and file rules stay byte for byte. The running call ends normally. The next call of either tool asks, in every chat.
- Runs: [S].

**T-MCP4-17 svapna's own folder and secret files**
- Promise 3. Architecture, section 2; "What stays risky". Q10, approved by Paril 28 Dec for the rows with `.env` and `.ssh`.
- Setup: a program's `write_file` and `read_file` tools are remembered.
- Rows, as an input's value:

  | Value | Result |
  |---|---|
  | a file in the chat's copy | runs |
  | TH's rules file, written four ways: short name, other case, `..`, `file://` | asks |
  | the same path inside a list | asks |
  | the same path, for `read_file` | asks: svapna doesn't guess whether a tool reads or writes |
  | a long text that mentions the path | runs |
  | `.env`; `C:\Users\x\.ssh\config` | refused, no card |
  | a long text that mentions `.env` | asks |

- Expect also: a card for svapna's folder says why it asks and has ONCE and DENY only. ONCE saves nothing, and the next such call asks again.
- Plant: a remembered rule is looked up before these checks.
- Runs: [U], and [F] for one row of each result.

**T-MCP4-18 After "it may have run"**
- Default 13.
- Setup: `post_comment` is remembered. A call breaks off with MAYHAVE. The agent then sends the same call by itself.
- Expect: this one asks, and the card says that the last one may have run. A call with another input runs.
- Runs: [F].

**T-MCP4-19 Older rules files**
- Do: open a rules file from before V2.6, REMEMBER a tool, undo it.
- Expect: the old rules work and keep their order and comments. After the Undo the file has its old bytes.
- Runs: [S].

---

## From the plan to the cases

| Rule | Cases |
|---|---|
| Question 3a, tools can be remembered | 01, 04 |
| Question 4a | 01, 02, 03 |
| Question 7a | 11, 12 |
| Question 10, read-only | 13 |
| Default 1 | 03, 04, 08, 09 |
| Default 2 | 05, 06, 07, 08 |
| Default 3 | 01 |
| Default 4 | 10, T-MCP3-12 |
| Default 7 | 11 |
| Risky: remembered calls show no card | 01, 17, 18 |
| Package row 4 | all |

## Open questions

Q10, in [questions.md](questions.md).
