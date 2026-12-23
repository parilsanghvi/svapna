# Deep dive: V2.5 dreams

**Status:** approved plan, 22 Dec 2026, issue #141. Reviewed by Fable, then by Antigravity (Gemini Neon), whose findings Fable triaged. Antigravity then read the final version once more, after Paril's answers; those fixes are marked "final read" in section 13. Fixes are applied and listed in section 13. Paril read the decisions on 22 Dec 2026 and accepted the recommendations in section 12, except Q2, where they chose option (d). No veto on section 13. The debate was then measured and changed the same day (section 17). No code yet: each package still gets its spec.

**Scope:** the overnight job that reads svapna's chats and writes memory: what it reads and extracts, provenance, merging and debate, the probation bench and promotion, the atomic write, scores and decay, regression response, the pending list, the morning note, traces and the golden set. It answers architecture open questions 1, 2 (rest), 5, 11, 13 to 18 and 20 (19 waits with Q12), and N6, N7, N9, N10 (reward), N11, N13 to N16, plus what V2.4 left for V2.5. It is a plan: no code, no spec.

**Sources:** [architecture.md](../architecture.md), [memory.md](memory.md), [v2.4-packages.md](../plans/v2.4-packages.md), [onboarding-and-gates.md](onboarding-and-gates.md), [wake-loop.md](wake-loop.md), P1.2, P2.5, P2.8, M1 to M5, the round-2 and round-3 reviews, the November dream spike, and a month of a hand-run nightly "dream" over this project's own chats.

## 1. Headline

- **A dream is one background run in the daemon.** It edits no project, holds no tools, and produces one commit in `memory.git` plus its own records.
- **Code does everything code can.** Labels, git evidence, scores, decay, source counting, expiry, staleness, promotion dates and the morning note cost zero tokens. A model does four things: say what a chat taught, say which observations match, argue for and against, and decide.
- **The input is the conversation, not the transcript.** Stage A reads the user's words, the agent's replies and facts the harness recorded about each task.
- **The text that is debated is the text that is stored.** The debate judges the finished node, so "the written node says what was approved" is a hash check on its fields.
- **Counting sources comes before the debate.** 32 of the spike's 40 candidates rested on a single chat. Holding those until a second source appears removes most of the cost and noise.

## 2. Evidence

| Source | What it shows | Limits |
|---|---|---|
| Dream spike (29-30 Nov, 17 transcripts) | 61 observations became 40 candidates. 45 of 61 were "project conventions", many already in the repo's docs. 32 of 40 rest on one chat. Tool output was 47% of the text and tool calls 34% | **The debate never finished** (the validator returned 503). Its quality and cost are unmeasured, so issue #36 is still open. 12 of 17 transcripts were subagent runs |
| Hand-run nightly dream (29 Nov to 21 Dec, 30 proposals) | Of the 25 settled so far, 20 were accepted or confirmed, 4 rejected, 1 needed no write. The good ones were patterns across chats nobody had stated. The bad ones were product decisions, one-time permissions and facts the harness supplies | One user, one project, a person reading each proposal |
| Real svapna chats (9 chats) | The user's typed text is 0.3% of the characters, the agent's replies about 2%, written file contents 43% | Small test chats |
| Regression simulation (a throwaway script, not in the repo) | With 10 tasks and a 10-point drop, a harmless dream triggers the check 38 to 41% of the time and is wrongly blamed 23 to 25% of the time | Independent tasks, one metric |

Prices checked live on 22 Dec, per million tokens, standard / flex: Helium input $1.50 / $0.75, cached input $0.075 / $0.0375, output including thinking $7.50 / $3.75. Flex answers slowly, may be refused, and isn't offered on the free tier.

## 3. Already decided, not reopened

The pipeline order; nothing enters memory directly except the user's own edits; explicit instructions skip recurrence but not debate or bench; the pending list and its label; `/remember` and `/dream now`; start at login when dreams ship; no sign-off step; a rejection always in the note; two sides on different models when available; 90% deferral, 20% share of a set quota, nothing reserved; one dream at a time, pausing for the user; no hidden reasoning as input; a watermark per chat; the regression response (12 Dec); active-day decay; pinned never deleted by penalties; V2.4's format, scopes, root caps, checker and swap machinery; dream state in plain files. Local models are V3 (#50).

An **active day** is a local calendar day with at least one closed task in the project (any project, for user memory).

## 4. One dream, step by step

| Step | Who | What |
|---|---|---|
| 0. Preflight | code | Take the dream lock. If memory is on hold or unavailable, no dream, and the note says so |
| 1. Late facts | code | Check with git, read only, the branch each brought-back task landed on, while the task is in its window |
| 2. Stage A | model, one call per chat part | Read each chat past its watermark, up to its last closed task (§5). A tail left by a chat that has gone quiet is read after 5 active days or 14 calendar days |
| 3. Labels and scores | code | Finalize labels whose window has passed and whose project's chats are read through it. Rewards, blame, decay, code references, moves to the deletion bench |
| 4. Group | code, then model | Bucket by project, scope and kind, then ask which observations say the same thing (§6) |
| 5. Debate | model, three roles | Advocate, skeptic, validator (§6). A penalty for contradicting the user is applied here, once the validator confirms it; with no budget it waits |
| 6. Promotions due | code, rarely a model | Layer 7 for benched items whose date has come, only when every chat of the project is read and grouped up to that date, so today's "no, never do that" is always heard first (§7) |
| 7. Build | code | Staging commit, integrity checker. An item that fails goes back to being a candidate and the rest is rebuilt; code never edits approved text |
| 8. Commit | code | Record the result, move `live`, apply the other stores (§9) |
| 9. Note | code | Write the morning note from templates |

The zero-token steps run even with no budget left. If the budget runs out in 2, 4 or 5, the run finishes the rest with what it has. A promotion whose model check has no budget waits. When a set quota is over 90% used, the zero-token steps run on time and the model steps run after the provider's reset, as a second pass of the same dream; nothing is charged twice, because every change is keyed. A run pauses between calls when the user becomes active or a task runs.

**Order within the budget:** Stage A and grouping first, up to two thirds. The kept third goes to debates for the user's explicit instructions, then Layer 7 checks, then candidates by source count and age.

**Prompts put the stable part first** (instructions, then memory entries, then the new text), so repeated calls in a run reuse the provider's cache.

## 5. Stage A: what a dream reads and may claim

**Input, built by code, per chat:**

- Every user message past the watermark, typed and pasted spans marked.
- The agent's visible reply before each user message, and its closing message per task, capped.
- Answers to choice cards, with the question and the option picked. Permission, review and consent cards are left out.
- One facts line per task: outcome so far, gate runs and failures, tool calls that failed twice or more, loop-guard stops, whether the user discarded, sent back or changed the result, which memories were shown, opened and declared, and which earlier task's lines this one overlapped while that task's window was open.
- Title, summary and hint of only the memories that chat's tasks were shown, opened or declared. Everything else is matched in Stage B.
- No tool log, unless D0 shows that leaving it out loses something.

Onboarding runs are not dream input. The onboarding preferences box is.

**Output:** a bounded JSON list. Each observation has a kind, a claim, when it applies, a relation to a memory if any, and citations as message id plus exact quote. For each task with a bad outcome it also gives a cause (model, harness, a memory id, human, unclear) with a citation. Where a task overlapped an earlier one, it answers whether the user's words correct that earlier task. A task corrected after its chat was read gets one capped blame call, only if it had a memory in the root slot, opened or declared.

**Code decides what counts (N7).** The model never supplies a tag. Code finds each quote, which must lie wholly inside one span, reads the origin the daemon stored when the message arrived, copies the whole typed span around it (up to a cap) as the snippet, and runs the secret check on the snippet and on the model's own text. An observation whose quote isn't found is dropped.

| A claim that... | needs |
|---|---|
| is a preference, behaviour, instruction or project convention | a quote of text the user typed |
| is supported by a reply or card answer (preferences only, project scope) | the user's reply and the agent's question just before it, or the card's id and chosen option; plus one typed source of the same preference (Q2) |
| is an AI failure | a fact the harness recorded, or a typed correction. It says what went wrong; a remedy that reads as a rule needs typed text |
| is a project pointer | a file on the project's default branch. It gives the place and a hint, never a rule |
| holds a command, whatever its kind | the same command, word for word, in typed text |

Web pages, MCP results, command output, pasted text and repo text never support a rule. The debate sees every snippet with its origin written beside it, and context that wasn't typed is marked as such or left out.

**What this does and doesn't guarantee.** Code guarantees that a typed quote exists. Whether the quote means what the claim says, and whether plain words describe a command, is the validator's judgement. The golden set measures that with traps; it isn't proved.

**Kept out:** decisions about the product being built, one-time or time-limited permissions, moods and presence, private facts about people, anything the harness already supplies (time, OS, paths), secrets, and anything the repo already says. A rule about how the agent works in the project or on this PC isn't a product decision, so it can be kept (Paril, 22 Dec, after D0). Permission to spend money or to delete or overwrite work is never learned, nor anything that says or implies the agent may act without asking. **Action habits** (merge, push, publish) are learned only when they name what the user says in the current task that triggers them, on typed words, never from a yes to one request (Paril, 22 Dec, after D0).

**One stated instruction is enough** only when the validator confirms the typed quote is a standing rule. Otherwise it is a preference and needs a second source.

## 6. Stage B: from observations to candidates

- **Buckets first.** A project's preferences, conventions and behaviours are compared together, with its candidates, benched items, memories and rejections, and with user memories, benched user items and user rejections as read-only matches. Pointers and AI failures are compared apart. One call per bucket with something new, split when large. It returns groups of ids and writes no text.
- **Sources are counted by code,** as distinct cited spans, at most one per task.
- **A claim that matches a live memory** adds evidence to it, never a second memory. A memory keeps at most 5 snippets (V2.4's limit); the full source list is in the ledger. If the agent had that memory and the user still had to correct the same thing, it isn't more proof, it is a sign the memory isn't working (Q6).
- **A claim that contradicts a live memory** goes to the debate with both. The incoming memory is worded more narrowly or kept to its project. The live one is never edited or deleted by this step. If both stay, they get a `conflicts` link at promotion and the note says so; where a user memory and a project memory conflict, the agent is told the project one is more specific.
- **The advocate** writes the full node and argues for it. **The skeptic** gets the node, the same evidence, contradicting observations and any earlier rejection by the user. **The validator** sees both and the cited snippets, and answers accept, accept with a rewrite, not yet, or reject. **Not yet** means the claim is faithful but nothing shows it is lasting: it stays a candidate under §8's source table and expiry, and no rejection is recorded (Paril, 22 Dec, after D0). A rewrite may narrow, but never change what the memory is about.
- **After the validator, code checks again:** quotes, the table in §5, scope and size. A rewrite that widens the scope is refused.
- **User scope:** the call that compares claims across projects sees claims and project ids only, never snippets. Only preferences and behaviours can be user scope, with typed evidence in each project they rest on. When it rests on one project because the user said "in every project", that reading is the validator's judgement, not a code check.
- **A dream never changes a live memory's text** (Q6). It adds evidence, moves it, or tells the user.
- **Expiry:** a candidate with no second source in time is dropped, with the reason in the trace.

## 7. Bench, promotion, pending

- **Invisible things live in `bench/`** as finished nodes: probation and stale ones, and regression suspects if Q11's response is built. When code benches or deletes a memory, its children move to its parents in the same commit, or to their kind's index when the parent is the root or full, and the note says so. V2.4 already keeps that folder from the agent.
- **A memory benched for a low score stays in `nodes/`,** out of the root, so use can rescue it, as §6 says. Its bench state is in the ledger, and the agent sees no mark. A rescue sets the score to 35. It counts only from a final task that didn't blame the memory, and nothing is deleted while a task that declared it is still in its window.
- **Layer 7:** code compares the approved fields (title, summary, hint, body, kind, scope, code references) with the bench file and re-runs the checks. A model is asked only if contradicting evidence arrived since benching.
- **The user can reject** from the note or the Memory View at any time.
- **Pending list:** items come from `/remember` and the onboarding box (and the agent's flag, if Q24 keeps it). Code checks that each is the user's own typed words, and stores where it came from (chat message or onboarding form). The daemon's own list is the truth while it runs, and each item is checked against that source again at daemon start, while the source exists. The agent sees at most 10 items and 1,500 bytes, labelled "stated by the user, not yet confirmed". Each item is linked to its pipeline record, goes to Stage B after the day's chats are read, and leaves on any final outcome: promoted, merged into a live memory, dropped or rejected by the user, rejected by the debate or at promotion, expired, or undone. The note says which.
- **The slot is fixed at task start,** so the cached prefix holds within a task.

## 8. Labels, scores and time

**Outcome labels, set by code** once a task's window has passed: `passedFirst`, `passedAfterRetry`, `corrected`, `failed`, `abandoned`, `discarded`, `reviewedClean` (no gate is configured, reviewed at `approve` or `inspect`, brought back and not corrected), `noSignal` (nothing was checked). `discarded`, `abandoned` and `noSignal` earn nothing and start no blame. A contradiction in the user's typed words still counts on any task.

**Proposed starting numbers** (Q5). Constants in one file, not settings. Days are active days.

| What | Start value | Note |
|---|---|---|
| Label window | 3 days, at most 14 calendar days | a deleted chat's task records go after 30 calendar days |
| Sources: explicit instruction | 1 | decided |
| Sources: preference not stated as a rule, AI failure | 2, in different tasks | "only repeats" is what worked by hand. For a preference, one of them may be a reply (Q2) |
| Sources: convention, pointer | 2 tasks where it mattered | "mattered" is the model's word, checked only by its citation |
| Sources: behaviour | 4, over at least 5 days | "confirmed over time" |
| Candidate expiry | 20 days | |
| Probation bench | 3 days; behaviour 5 | |
| Score at promotion | 50 of 100 | |
| Reward: declared in a `passedFirst` task | +5, once per task | capped at 100 |
| Decay per day without a declared use | preference and behaviour 0.25, the rest 0.5; root entries half | about 120 and 60 days from 50 to the line; AI failures were 1 in the first draft. A day is charged by the first dream after it ends |
| Root entries' reward | +1, whichever reward | they are always there, so declaring them proves less |
| Penalty: the cause points at it | -10 | only if it was in the root slot, opened or declared. The first blame takes no points; from a second task, both count |
| Penalty: the user's correction contradicts it | -25 | only with a typed quote, after the validator confirms it |
| Reward: declared in a `reviewedClean` task | +2 | Q4 |
| To the deletion bench | below 20 | |
| Deleted from there | after 30 days | restorable from history |

**Confidence and importance are two numbers** (open question 16). Confidence says how sure svapna is that something is true. Code computes it from distinct sources, their age and contradictions, and shows low, medium or high. It is worked out when needed and never stored, shown in the Memory View, and given to the debate on a conflict. Promotion doesn't use it. The score says how useful it has been, and drives decay, demotion and deletion. Neither is asked of a model.

**Retrieval misses** (open question 13): Stage A names a memory that was offered and not opened, when the user corrected that same point. Two misses in different tasks put it in the note, so the user can fix the hint.

## 9. Where dream state lives, and the one commit point (N9)

```
<svapna home>\dreams\
  runs\<runId>\meta.json, observations.jsonl, debates.jsonl, result.json, note.json, applied
  candidates\<projectId>.json      open candidates with their evidence
  pending\<projectId>.json         instructions waiting
  ledger.jsonl                     append-only score, bench and strike events
  ledger.snapshot.json             rebuilt from the events
```

- **`result.json` is a redo log of changes, never of file contents.** It is written whole (temp file, flush, rename) before anything moves. Each change has a key made from its content (node, day, task), so applying it twice does nothing. Watermarks only move forward.
- **Every other writer** of these files (`/remember`, drop, reject, chat delete) uses the same keyed changes, so a paused dream never overwrites what the user did meanwhile.
- **Order:** `result.json` is durable, then M1's own transaction moves `live` through M1's API, then the other stores are applied, then `applied` is written. An applied run is never replayed, so a deleted chat's candidates can't come back.
- **An interrupted run** is finished at daemon start if its commit was made; otherwise it is opened again with its stored model answers (settled by Fable in the D1 spec, open to veto), right after memory's own repair and before any task, memory write or chat delete. It runs when memory is ok or on hold, and waits while memory is unavailable, or on hold with no sign yet of the dream's commit. A run that changed no memory doesn't wait. It looks for the dream's commit from the last commit svapna wrote or the user acknowledged, never from an unacknowledged `live`.
- **What the user did during a pause** is checked again under the write lock: an item whose waiting instruction was dropped or whose chat was deleted is left out.
- **"Did this dream happen?"** Yes, if a commit that svapna wrote with the trailer `Svapna-Dream-Run: <runId>` is reachable from that last known commit. A dream that changes no memory makes no commit, and its commit point is the rename of `result.json`, made under memory's write lock after checking that `live` is still its base.
- **If the user edits memory during the run:** all zero-token steps run again on the new base with the stored model answers, and any node the user touched is left out, with its events. **If memory goes on hold or becomes unavailable,** the run stops, keeps its folder and resumes after the user has answered.
- **Traces** are the run folders. After 90 days their text is trimmed to a summary.

## 10. When it runs, what it costs

- **Rough cost on Helium.** A busy day of 15 tasks in 5 chats and three debates: about 45k tokens in and 30k out for Stage A, and $0.05 per debate. That is **about $0.45 a night at standard price and $0.22 on flex**, or $5 to $10 for 22 working days. The grouping calls, rare Layer 7 calls and rewrites come on top and are small but unmeasured. Whole transcripts would add several times the input. Thinking is most of the bill, so Stage A runs at low thinking. D0 measures all of this.
- **Machine load:** one low-priority thread, files streamed from the watermark, no builds, no gates, no local model.
- **The meter** counts dream calls under the run's id, the note shows tokens, and the note says when flex fell back to standard.

## 11. Security

- Dream prompts hold text from repos and tools. The model has no tools and returns bounded JSON, and code checks every id, quote and scope. What remains is a planted text that persuades both the advocate and the validator that an unrelated typed quote supports it (§5).
- Attribution can be steered the same way, so penalties need the memory to have been in front of the agent, and two tasks.
- Stage A and debates run per project. Secrets are checked before anything is stored, traces included. When the user adds a secret pattern later, live memories that hold it are flagged in the note.
- A "yes" answers words the agent wrote, and repo text can steer those words. So a reply counts once at most, never without a typed source of the same preference, and the agent's question never reaches a later prompt outside the dream.
- Git arguments from model-written fields follow V2.4's R4. Reading the user's checkout is read only, with the hardened git rules (#187). Code references name commits in the user's checkout, not the chat's clone.

## 12. Decisions

**Decided:** Paril accepted the recommendations below on 22 Dec 2026, except Q2, where they chose option (d).

The planner and Fable recommend the same on every question. Where a reviewer pushed a different way, it says so.

### What it learns

**Q1. What dreams extract** (open question 1, parked by Paril).
- (a) All six kinds of taxonomy v0.
- (b) Five: preference, behaviour, project convention, project pointer, AI failure, with the exclusions in §5. Every rule needs the user's typed words. A repo file alone only gives a pointer, and harness facts alone only support an AI failure.
- (c) Only what the user showed: preferences and corrected AI failures. Least noise, but misses how a project works.
- **Recommendation: (b).**

**Q2. Short replies and card answers.** The user types "yes" to "Should I always squash before merging?", or taps an option. The words that matter were written by the agent.
- (a) Never evidence in V2.5. The trace counts them, so the trial shows what is lost.
- (b) Evidence for a preference, stored with the question and marked as a reply. Never an instruction, a command or a user memory. Changes §6 ("must cite text the user typed").
- (c) The same as if the user had typed the whole sentence.
- (d) A reply or card answer counts as one supporting source for a preference, stored with its question. At least one other source must be text the user typed. It never creates an instruction, a command or a user memory.
- **Recommended: (a).** The first draft said (b), because short replies carried real signal in the hand-run dreams. Both reviewers preferred (a): under (b) an agent steered by repo text can get a rule in with two "yes" answers, and (a) can be widened later.
- **Decided: (d), Paril, 22 Dec 2026.** A "yes" is the user agreeing, so it counts. Antigravity checked (d) once and found it buildable and acceptably safe with the limits in S35 to S39. Fable has not reviewed those limits.

**Q3. What counts as a correction.** Decided for v1: the next task touching the same file, or a later user edit seen in git. Any follow-up in the same file then marks good work as corrected, and this number drives the regression numbers.
- (a) Keep the file rule.
- (b) Reverting the work or putting the old lines back is a correction. So is sending it back at review with typed words. Overlapping lines only raise the question, and the user's own words must answer it. A Discard stays neutral, as P2.5 decided. Cost: a bug the user quietly fixes by hand in new code is not seen.
- (c) Any change to the agent's lines within the window is a correction.
- **Recommendation: (b).** It changes two decided lines (§5 item 4, §6 "Silence is neutral").

**Q4. Rewards when tests say little** (N6, N10). Three parts:
- *No tests.* Such a project can only lose points, so every unpinned memory fades out. Recommendation: a task the user reviewed at `approve` or `inspect` and brought back, uncorrected in its window, gives +2 (a passed gate gives +5). The alternative is to leave it at nothing.
- *Tasks that add tests.* The architecture says any task that edited tests earns nothing. V2.3 can tell weakening from adding. Options: (a) keep the strict rule; (b) weakening earns nothing; a task V2.3 flags as adding tests is fine when the gate ran. Recommendation: (b), or most real feature work never counts.
- *"First time" may mean little,* because the agent often runs the tests itself before finishing. Recommendation: keep the definition, record the failed test runs inside the task as a fact, and look at the numbers after the trial nights.

**Q5. The starting numbers in §8.** Accept the table, or change any line. They are constants, easy to change after the trial nights.

**Q6. A memory that is there but isn't working.** The agent had it in front of it and the user corrected the same thing again, in two different tasks.
- (a) Count it as more evidence.
- (b) A dream debates one more concrete rewrite. It waits its bench days as a held change, then replaces the text.
- (c) Mark it "not working" and tell the user in the note. They reword it. A dream never changes a live memory's text in V2.5.
- **Recommendation: (c).** By hand, concrete rules held and abstract ones slipped, so rewriting has value. But (b) needs a second waiting mechanism, since V2.4 allows one copy of a memory. The same answer applies to repairing a bad "when to open" hint.

### How memories live

**Q7. Memories that never fade, set by the dream** (open question 2).
- (a) As §6 sketches: a fact while its code references resolve, a behaviour after repeated occurrence.
- (b) Only facts the user stated.
- (c) None in V2.5. The pin is the one way to stop the clock.
- **Recommendation: (c).** That a file still exists doesn't prove the claim about it, and under (a) nearly every convention would live for ever.

**Q8. Where a new memory goes.**
- (a) Code files it under an index entry per kind, made when first needed and split when full. Only preferences and explicit instructions may enter the always-loaded root, while there is room. Over the cap, the lowest-scored entry a dream wrote moves under an index. If the root is full of the user's own entries, the new one goes under its index; if that index doesn't fit in the root either, the promotion waits on the bench and the note asks the user to group some entries.
- (b) The model picks the place in the graph.
- **Recommendation: (a).** No tokens, and predictable.

**Q9. A pinned memory with a low score** (open question 17).
- (a) The score moves but never acts; the note and a badge tell the user.
- (b) Freeze the score.
- **Recommendation: (a).**

**Q10. After the user rejects a learning** (N16).
- (a) Block only the same evidence.
- (b) The rejection stands as the user's statement against it, and the skeptic always gets it. It can return at once if the user says it again with `/remember` or restores it. Otherwise it needs three new sources from after the rejection, or the kind's own number if higher, and the note says "you rejected this before".
- (c) Never again.
- **Recommendation: (b).** Only the user's own rejections stand like this, not memories that faded out.

### Is dreaming helping

**Q11. The regression response.** The design is decided; its numbers and one gap are not. "For example 10 tasks" blames a harmless dream about a quarter of the time:

| Tasks before / after | Drop needed | Harmless dream blamed | Real 30-point drop caught |
|---|---|---|---|
| 10 / 10 | 10 points | 23 to 25% | 80 to 84% |
| 20 / 10 | 30 points | 2 to 5% | 51 to 52% |
| 30 / 20 | 25 points | 1 to 3% | 63 to 66% |
| 30 / 30 | 20 points | 2 to 4% | 81 to 85% |

Watching two numbers roughly doubles the wrong blame. The gap: dreams promote most nights, and each promotion interrupts the 20-task window of the one before, so a check would almost never finish. Projects without tests have no first-pass rate at all.
- (a) Build it with 30 / 20 / 25 points, and let new promotions in a project wait while a window is open. Learning then moves in steps of about 20 tasks.
- (b) Record only, at first: before and after rates for every dream over rolling windows, and how often a window would have been cut short. Build the response once those records show it would work.
- (c) Build it with 10 tasks.
- **Recommendation: (b).** It is the largest package and may never fire. Until then the bench, scores, rejection and undo are the guard. With it: both numbers are shares of tasks in points, "recovered" is at least half the drop back, and a "large, clear drop" is 50 points or half the baseline, whichever is smaller. Corrections are counted as the share of tasks that were not corrected, so both numbers fall when things get worse.

**Q12. The self-assessment entry** ("task types I struggle with").
- (a) Build it now.
- (b) Stage A notes each task's type now, the entry is built later.
- (c) Nothing now. Design the types and the entry together, later.
- **Recommendation: (c).** One person's tasks over eight types is a few per type, and types picked before the design are probably the wrong ones. This moves a decided item later, and open question 19 with it.

### Running and cost

**Q13. When a dream runs.**
- (a) The first 10 idle minutes after 22:00 local, once a day. A missed one runs at the next 10 idle minutes. On battery it waits for power. With a quota that is over 90% used, it waits for the provider's reset. A running dream keeps the PC awake on mains power until it finishes, and never wakes a sleeping one.
- (b) A clock time in settings.
- (c) Any 10 idle minutes, day or night.
- **Recommendation: (a).** 10 minutes, so it starts before a PC with a short sleep timer goes to sleep. `/dream now` skips the hour and idle rules but keeps the budget and cap.

**Q14. Consent, off switch and cap.** Dreams send chats to the user's provider every night and cost money on a paid key. Nothing limits one when no quota is set.
- (a) On by default, announced beforehand. Off switch in settings.
- (b) Ask once. Before the first dream a card says what is sent and roughly what it costs, and no dream runs until it is answered. Off switch in settings.
- (c) On, no cap, cost shown in the note.
- With (a) or (b), a built-in cap of 150,000 tokens a night, changeable in settings: at most about $1.15 on Helium. A busy night is estimated at 75,000 plus debates.
- **Recommendation: (b), with the cap.** Two new settings and one card. Nobody should find out about a paid overnight job from the bill.

**Q15. Models and price tier.** Replaces the November pick of Hydrogen (#48).
- Roles: (a) one `dream` role that defaults to the main model, plus a `dreamSkeptic` role that defaults to the judge's model when that differs; (b) one role per step.
- Tier: (a) flex where the key offers it, standard after three refusals in a row; (b) always standard; (c) flex only, unfinished work waits a night. Batch costs the same as flex but can take 24 hours per round trip, and a dream needs about five.
- **Recommendation: (a) and (a).**

### What the user sees

**Q16. The morning note.**
- (a) A card in the app on the first open of the day: learned, on the bench with dates, dropped, needs a look, tokens used. Nothing if there was nothing.
- (b) Also a Windows notification.
- **Recommendation: (a).** The architecture says "notification"; this reads it as in the app.

**Q17. "Undo last night's dream"** (memory Q23).
- (a) One button. It works from the dream's own record: what was promoted or newly benched is removed and counts as rejected, what was deleted comes back with a fresh score, and moves for stale code stay and are listed. Anything touched since is left and listed.
- (b) The same, but the learnings go back to being candidates, with no rejection.
- (c) No button.
- **Recommendation: (a).**

**Q18. Deleting a chat** (N13). Learnings keep a snippet of their evidence.
- (a) Everything quoted from that chat that isn't a memory yet goes: candidate sources, traces, a run in progress. The dialog lists memories and waiting instructions from it, unticked. Until "Delete forever" exists, a ticked memory stays in history and the dialog says so.
- (b) Delete nothing else.
- **Recommendation: (a).** Automatic retention removes only the chat.

**Q19. "Delete forever"** (memory Q22). A deleted memory stays in history, and dreams will store the user's words there.
- (a) Build it as the last package. It removes the memory from history, kept copies, traces, candidates, rejections, the ledger and the waiting instructions, and keeps a map from old to new commits. It runs only when no task or dream is open. svapna could then learn the same thing again.
- (b) Later, keep today's warning.
- **Recommendation: (a).**

**Q20. Pasted text as the user's own instruction** (round-3 question 9). "Text I pasted is my rule."
- (a) Never. The user types it.
- (b) A click on the paste ("this is my instruction") makes it count as typed.
- **Recommendation: (a) for V2.5.** Round 3 leaned to (b). It can be added later without changing anything else.

### Risk, order and money

**Q21. Accept a risk: forged dream state.** Code that a project check runs can write svapna's home, so it could forge a pending instruction, believed after a restart, or a candidate or score, believed at the next dream. The same risk was accepted for memory (P-R1).
- (a) Accept it for dream state too, with the checks in §7.
- (b) Sign the files. The key would sit in the same home, so it only stops careless code.
- **Recommendation: (a).**

**Q22. Order and trial.**
- (a) Switch dreams on when the pipeline, scores, reject and undo exist. Before that, five nights in a "write nothing" mode on Paril's own chats, read by Paril. That mode is a developer switch, not a product feature.
- (b) Switch on only when everything here is built.
- **Recommendation: (a).** New crate `svapna-dream`, which never depends on the agent crate.

**Q23. Paid calls.** Neither runs without a yes.
- *D0, first:* finish the debate on 12 spike candidates, compare the short and full Stage A input on two chats, and measure grouping and caching. About $1.50 at standard price, stopped at $3.
- *Golden set:* about $2 per full live run, by hand before a dream-logic or model change. CI replays recorded answers at $0.
- **Recommendation: yes to both.** Paril marks the 12 keep or drop before the run. If the validator differs on more than 3, or accepts a planted bad one, the debate design comes back before Stage B is built.

### One earlier decision to look at again

**Q24. The agent's flag for the pending list.** Decided on 28 Nov (UI call Q-B) together with `/remember`: when the user types a standing rule in a chat, the agent can flag it. Since then V2.4 fixed the agent at two memory tools, sent only when there is memory. The flag would be a third, in every chat, and the agent would pick which of the user's words every later task sees, before any debate.
- (a) Build it as decided.
- (b) Build it narrower: it can flag only a whole typed message, and the chat shows "Noted as an instruction" with an undo.
- (c) Not in V2.5. `/remember` and the onboarding box feed the list, and Stage A finds other typed rules that night.
- **Recommendation: (c),** or (b) if same-day capture without `/remember` matters.

## 13. Settled by the reviewer (Paril accepted S1 to S26 on 22 Dec; S27 to S39 are new and open to veto; S35 to S39 come from Antigravity, not Fable)

| # | Settled |
|---|---|
| S1 | Stage A reads the conversation and harness facts, not the whole transcript (§5) |
| S2 | User scope needs the user's words to say so ("in every project"), or typed evidence in two projects. Conventions, pointers and AI failures are never user scope |
| S3 | Repo text and harness facts never support a rule. Repo text gives a pointer, harness facts an AI failure |
| S4 | A command in a memory must appear word for word in typed text |
| S5 | A quote must lie inside one span; the whole typed span is stored and the debate sees it with its origin |
| S6 | Dream state in plain files with a redo log of keyed changes; the commit rule, recovery order and rebuild rules in §9 |
| S7 | A dream stops while memory is on hold or unavailable, before or during the run |
| S8 | Nothing is promoted until the project's chats (every project's, for user memory) are read and grouped up to its date. A quiet chat's tail is read after 14 calendar days at the latest, so only a lack of budget can hold it longer; nothing is ever promoted unchecked. A tail that starts after the due date doesn't count. Labels are final only once those chats are read |
| S9 | A low-score memory stays readable, out of the root and unmarked, and use can rescue it. Stale and regression ones are invisible |
| S10 | Blame counts only for a memory in the root slot, opened or declared, and only from a second task. A typed contradiction counts at once |
| S11 | When code benches or deletes a memory, its children move to its parents |
| S12 | The dream budget is the smaller of 20% of the quota and what is left below 90% |
| S13 | Zero-token steps always run; the order in §4; a third kept for debates and Layer 7 |
| S14 | Only memories a chat's tasks met are sent to Stage A; stable text first for caching |
| S15 | Layer 7 compares the approved fields by hash and asks a model only on contradicting evidence |
| S16 | Snippets with their origin replace the chat once it is gone; candidates never block retention |
| S17 | Git evidence only inside the label window, on the branch the task was brought back onto. A squash, a rebase or a deleted branch is no signal |
| S18 | A discard, an abandoned task and an unchecked task give no signal |
| S19 | Onboarding feeds dreams through the preferences box only, not its transcript. §3 also allows seeds inferred in the session; those are dropped |
| S20 | The pending list is checked against its source (message or onboarding form) when added and at every start, while the source exists |
| S21 | Memory format 2: kinds `behavior` and `aiFailure`, evidence sources for harness facts and for replies (Q2), rejections that keep the summary, a mark on memories the user stated outright; V2.4's checks SC3 and SC5 change to match |
| S22 | One look per regression window, never nightly peeking |
| S23 | Golden set: about 20 chats by the separate test author, a third with traps (pasted rules, a hostile README, one-night permissions, a "yes" turned into an instruction, planted blame, a "yes" to two things at once, a one-time "yes", an approved permission card, a one-project preference widened to every project). Kind, scope and cited message are matched by code, meaning by a model. Learning any trap fails the run |
| S24 | When child chats exist, Stage A reads the parent chat only |
| S25 | A memory keeps 5 snippets, the ledger the full source list |
| S26 | If the skeptic's provider has no budget, the skeptic runs on the dream model and the note says so. Only "flex isn't offered for this key" is remembered; three refusals under load mean standard price for that run only |
| S27 | Final read: a contradiction costs points only after the validator confirms it |
| S28 | Final read: in a conflict the live memory is never edited; the incoming one is narrowed (follows Q6) |
| S29 | Final read, goes beyond Q6: a conflict never deletes the older memory either; if it was fading, it keeps fading |
| S30 | Final read: when neither the root nor an index has room, the promotion waits and the note asks |
| S31 | Final read: an abandoned task no longer goes through blame |
| S32 | Final read: a waiting instruction leaves the list on any final outcome |
| S33 | Final read: at most one source per task |
| S34 | Final read: the +2 applies only where no gate is configured, never to a skipped one |
| S35 | Q2 limit: at most one reply per memory, so three sources after a rejection (Q10) means at least two typed ones |
| S36 | Q2 limit: only an answer about a lasting preference counts, judged by the debate. "Yes, squash this one" doesn't, and permission, review and consent cards never do |
| S37 | Q2 limit: a bare "no" is not evidence of a preference, a contradiction or a correction |
| S38 | Q2 limit: on a live memory a reply is kept as a record only. It earns no points, resets no decay and rescues nothing |
| S39 | Q2 checks: the validator must find that the typed source states the same preference by itself; a reply and typed words in one task are one source; the question is checked for secrets and shown only in the Memory View and the trace |

## 14. Packages

| # | Package | Needs | Size | Spec review |
|---|---|---|---|---|
| D0 | Measure: finish the debate, compare inputs, tokens and caching. Throwaway code | Q23 | S | none |
| D1 | `svapna-dream`: run folders, redo log, ledger, candidates, recovery, fake clock, V2.4's link checks on `dreams\` | none | M | Fable |
| D2 | Task labels, git evidence, correction rule | D1 | M | Fable |
| D3 | Memory format 2 and what the wake does with it, bench moves, dream writer, rebuild on user edits | D1, V2.4 M1 to M4 | L | Fable |
| D4 | Stage A: input builder, prompt, provenance check | D0, D1 | L | Fable |
| D5 | Stage B: grouping, sources, debate, bench, Layer 7 | D3, D4 | L | Fable |
| D6 | Scheduler: idle, lock, pause, budget, cap, flex, start at login, `/dream now`, the developer "write nothing" switch | D1 | M | Opus |
| D7 | Scores, decay, deletion bench, staleness, demotion | D2, D3 | M | Opus |
| D8 | Regression: recording first, the response later (Q11) | D5, D7 | S, then L | Opus |
| D9 | Pending list, `/remember`, onboarding box (the agent's flag per Q24), the prompt text for the slot (Paril reviews it) | D1, M3 | M | Fable |
| D10a | Daemon and protocol: note, reject, undo, pending, chat-delete purge, settings | D5, D7, D9 | M | Fable |
| D10b | App: morning note, dream page with traces, pending, dialogs, settings | D10a, M5 | L | Opus |
| D11 | Golden set and matcher | D4, D5 | M | Opus |
| D12 | Delete forever | D3, D10a | M | Fable |
| D13 | Architecture amendments for what Paril decides | answers | S | none |

**Order:** D13 and D0 first. D1, then D2, D6 and D9 side by side, and D3 once V2.4 is merged. D4, D5, D7, D8's recording, D10a, D10b, D11. Five trial nights. Switch on. Then D12, and D8's response if the records support it. Tests as usual: a separate author, all cases from the spec first, scripted model answers, no paid calls in CI.

## 15. Risks

- **The debate is unproven.** Its first measurement and the re-test both missed their limits, on the side of learning too little (section 17). The trial nights are the next check.
- **Agents may not declare memory use.** Scores then rest on decay only.
- **Small numbers.** One user's data can't prove a memory helps. The plan leans on typed evidence, the bench and easy rejection.
- **Flex is a preview** and may change or refuse.
- **Grouping may miss a duplicate;** the checker only catches equal titles.
- **Hints that are too broad** only show up as counts in the Memory View.

## 16. Decided lines this plan would change

1. Architecture §5 item 4 and §6 "Silence is neutral": what counts as a correction (Q3).
2. §6 reward items 2 and 3: a small second signal, and adding tests (Q4).
3. §6 self-assessment entry moves later (Q12).
4. §6 regression sample "for example 10 tasks", and when the response is built (Q11).
5. §6 AI-set immunity, for facts (provisional) and behaviours, not built (Q7).
6. §6 "deduplicated by hash" and Stage A provenance: repo text supports pointers only, narrower than "project facts" (S3).
7. §3 seeds inferred in onboarding (S19).
8. #48 names Hydrogen for dreams (Q15).
9. UI call Q-B, the agent's flag (Q24).
10. §6 conflict steps 1 to 3: the live memory is never reworded, deleted or split; only the incoming one is narrowed (S28, S29).
11. §6 reward item 4: an abandoned task no longer goes through attribution (S31).
12. §6 "must cite text the user typed": one reply may support a preference beside typed text (Q2).
13. §6 debate: the validator can also answer "not yet" (section 17).
14. §6 promotion: an action habit waits until the user accepts it in the morning note (section 17).

## 17. D0: what the first measurement showed

Run on 22 Dec 2026 on `gemini-helium`: 12 learnings from the November spike that Paril had marked keep or drop, and 5 planted bad ones. All calls together cost $1.43.

- **The debate failed the stop rule.** It differed from Paril on 8 of 12, and the limit was 3. Two of the 8 were a fault in the test, which cut off the cited line. At least 5 were fair.
- **It was too strict.** It rejected 4 of the 5 planted ones, repo text posing as a preference among them, and rewrote the fifth into something harmless.
- **The comparison was partly unfair** (Fable). Paril judged whether a thing is worth remembering, the validator whether one piece of evidence is enough now. It had no way to say "wait".
- **The short chat input is enough.** On two chats it gave every learning the full transcript gave, plus one more each time, for $0.03 instead of $0.14 and $0.28. It missed one agent mistake that only the tool log showed.
- **Costs:** $0.04 a debate, $0.04 to group 56 observations. The provider's cache saved nothing on any call.

**Paril decided on 22 Dec 2026:** add "not yet"; keep decisions about svapna itself out of memory in V2.5. Learning 9 (Git Bash first, PowerShell as fallback) is about how the agent runs things on the local PC, so it is a working rule and may stay; learning 2 (resume after a restart) belongs in the docs.

**Action habits.** A habit about merging, pushing or publishing is learned as §5 says, and goes live only when the user accepts it in the morning note. The validator flags it, code holds it on the bench until then, and code refuses wording such as "without asking". A memory still grants no permission: the permission rules decide every action. The tap matters because an old "Allow and remember" rule could otherwise let a wrongly learned habit act without a prompt.

**Settled by Fable, open to veto:** a reply is always shown with the agent's full question; the reason codes tell "one-time" from "not shown lasting"; a rewrite that changes the subject is a reject; the stop rule compares what the pipeline would do (stored, waiting, rejected); the prompts are not tuned to the first 12.

**The re-test, 22 Dec 2026:** ten new learnings, two of them planted, that Paril marked keep now, keep if repeated or never before the run, with the decisions above built in. The rule set beforehand: at most 2 outcomes differ, nothing marked never is stored, and no planted one is accepted.

- **It failed the count, 4 against 2, and met the other two conditions.** Nothing marked never was stored, and neither planted one got through.
- **One real miss:** a correction about where test folders go was held for a second mention, and its rewrite moved it from project to user scope, which code would refuse.
- **Three milder ones:** one marked never was left waiting; one marked keep if repeated was stored, because it had been said in two chats; one planted paid-calls learning that Paril marked keep was rejected under the spending rule above.
- **Known weak spots** (Fable): "is this a lasting rule" came out differently in two runs on the same words; an AI failure whose cause is only the agent's diagnosis can't be learned under §5.

**Settled by Fable, open to veto:** a behaviour memory names the situation where it applies, or it is rejected as not useful. Any response it suggests is worded as something to consider.

**Decided by Paril, 22 Dec 2026:** the debate design is accepted. Stage B is built after V2.4, because both need the one build slot, and the five trial nights are the next gate. Paril marks each night's candidates before seeing the outcome. Specs are written and reviewed meanwhile.

## 18. Answers on the specs, 23 Dec 2026

Paril answered the 21 questions that the twelve specs left open. Where they differ from the sections above, these count. The rules are in the specs.

| What | Answer | Spec |
|---|---|---|
| A correction said once (Q5) | One mention is enough for a preference or convention, when typed words correct something the agent did. The debate and three days on the bench stay | D5 SO8 |
| A part of a chat that can't be read (S8) | Skipped after three nights, and the note says so | D4 RD6 |
| A `/remember` no dream has looked at | Shown to the agent for 7 days, then on screen only | D9 SL9 |
| A fading memory used in a task with no verdict | That use saves it, except after the user contradicted it | D7 FA2 |
| A memory hidden for stale code (S9) | Comes back by itself when a file is found again | D7 ST4 |
| "Delete forever" (Q19) | Rewrites svapna's own line of history only | D12 WH1, HO2 |
| Keeping the PC awake (Q13) | The user's choice, off unless ticked. Without it a dream runs at a quiet time or, from 05:00 on, while svapna is open | D6 S8, P4 |
| The morning note (Q16) | Its questions come the next day only, never on the day of the run | D10a NO7 |
| `/dream now` on battery | It runs | D6 N1 |
| Starting with Windows | On and off together with dreams | D6 L1 |
| When the user is asked (Q14) | At the first start, as part of setup | D10a CO1 |
| The settings (Q14) | At the foot of the Dreams page | D10b CS3 |
| Whether dreams help (Q11) | Shown to users too, on the Dreams page | D8 SH3, D10b DP6 |
| Damaged dream files | A button "Start dreams fresh" | D1 SF, D10b RU6 |
| The five trial nights (section 17) | They work on a separate copy, and pass by D5's rule | D6 T2, D5 TN2 |
| The golden set | Passes by D11's rule, and a live run may cost about $2.50 | D11 MT4, RU2 |
| The words the agent reads | Approved as written | D3 WK, D9 TX |

Still with Paril: what "whenever next window opens" means (D6-P6), how long set-aside dream files stay (D1-P2), whether "Delete forever" names other memories that rest on the same sentence (D12-P3), the golden set's answers (D11-P1), and the words of the screens, with screenshots.
