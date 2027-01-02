// The words of the dream screens, by the keys the owner approved them with (V2.5 D10b RU5).
import { type Words, wordsText } from "./memoryCopy";

export const DREAM_COPY = {
  "NT7.entry": "Dreams",
  "NT7.needsYou": "{0} need you",
  "NT7.needsYou.one": "1 needs you",
  "CP1.remember": "/remember",
  "CP1.remember.line": "Note something for the next tasks",
  "CP1.dreamNow": "/dream now",
  "CP1.dreamNow.line": "Start a dream now",
  "CP1.empty": "Write what svapna should remember after /remember.",
  "CP2.noted": "Noted: {0}",
  "CP2.see": "See the list",
  "CP2.dreamsOff": "It becomes a memory only when dreams are on.",
  "CP2.pasted":
    "This holds pasted text. Type it yourself, since svapna only learns rules from words you typed.",
  "CP2.tooLong": "This is too long. 300 characters or fewer are allowed.",
  "CP2.secret": 'This holds the secret "{0}". Take it out first.',
  "CP2.listFull": "The list is full. Remove something first.",
  "WL1.title": "Noted, not a memory yet",
  "WL1.empty": "Nothing noted. Type /remember in a chat to note something.",
  "WL2.waiting": "Waiting for the next dream",
  "WL2.waitingOff": "Waiting until dreams are on",
  "WL2.lookedAt": "Heard once, waits for another time",
  "WL2.beingChecked": "Being checked",
  "WL2.needsYou": "Needs you",
  "WL2.hidden.noRoom": "The agent doesn't see it: no room",
  "WL2.hidden.notLookedAt":
    "The agent doesn't see it any more: no dream looked at it for 7 days",
  "WL2.hidden.needsYou": "The agent doesn't see it until you accept",
  "WL2.remove": "Remove",
  "NT5.button": "This is wrong",
  "NT3.see": "See it",
  "PB1.title": "How do you like to work?",
  "PB1.help":
    "One per line. svapna shows these to the agent from the next task on.",
  "PB1.pasted": "Line {0} is pasted. Type it yourself to have it noted.",
  "PB1.saved": "Saved.",
  "PB2.tooLong": "Line {0} is too long. 300 characters or fewer are allowed.",
  "PB.unreadable":
    "svapna can't read what you noted before, so it can't be changed here now.",
  "CS1.title": "Let svapna learn while you're away?",
  "CS1.on": "Turn on dreams",
  "CS1.no": "Keep dreams off",
  "CS2.lead":
    "In a dream, svapna reads your chats again and keeps what will help the agent next time.",
  "CS2.sends":
    "Parts of your chats, from all projects, go to {0}, your model provider, with the code and answers in them.",
  "CS2.oldChats": "That includes the chats you already have.",
  "CS2.when":
    "It runs at night, once you've been away for 10 minutes. Without the tick below, it may also run the next day while svapna is open.",
  "CS2.key": "It uses your API key.",
  "CS3.cost": "A busy day costs about {0} with {1}, at prices of {2}.",
  "CS2.noNight":
    "Claude has no cheaper night rate, so a dream costs more there than on Gemini.",
  "CS2.reads":
    "Dreams read all chats of all projects, whichever model held them.",
  "CS2.use": "Use {0}",
  "CS2.stay": "Stay with {0}",
  "CS2.pick.title": "Use {0} for dreams?",
  "CS2.pick.lead":
    "Dreams now use {0}. With your yes they use {1}, from their next step on.",
  "RU3.notReady": "Claude can't run dreams yet, so none runs for now.",
  "CS2.limit": "A night stops at {0} tokens.",
  "CS2.windows": "While dreams are on, svapna starts when Windows starts.",
  "CS2.typedOnly": "Rules come only from words you typed.",
  "CS3.keepAwake": "Keep this PC awake for a dream when it is plugged in",
  "CS1.keepAwake": "Keep this PC awake for a dream when it is plugged in",
  "CS1.failed": "This couldn't be saved.",
  "CS2.otherProvider":
    "Your dream models now use {0} too. You said yes to {1} only.",
  "NT.title.one": "What svapna did in the night of {0}",
  "NT2.accept":
    "{0} would let the agent push, merge or publish. It waits for you.",
  "NT2.rootFull": "No room left for {0}. Group some memories.",
  "NT2.titleTaken": "{0} has the name of another memory.",
  "NT2.notWorking": "{0} was there, and you still had to correct the agent.",
  "NT2.missed": "{0} would have helped, but the agent didn't open it.",
  "NT2.belowLine":
    "{0} is hardly used, and svapna doesn't delete it by itself.",
  "NT2.codeGone": "The code that {0} is about is gone.",
  "NT2.conflict": "{0} and {1} don't agree.",
  "NT2.merge": "{0} now holds in all projects. Two copies are left.",
  "NT2.secret": "A memory holds something that is now a stored secret.",
  "NT2.unchecked": "{0} is on hold, and no dream will check it.",
  "NT2.openMemory": "Open memory",
  "NT2.reword": "Reword",
  "NT2.compare": "Compare",
  "NT2.learned": "Learned {0}.",
  "NT2.checking": "Checking {0}. It goes live after {1} more days of use.",
  "NT2.gone.faded": "Deleted {0}, since it was hardly used.",
  "NT2.gone.hidden": "Took {0} out of use, since its code is gone.",
  "NT2.notDone.budget":
    "Not all chats were read. The night's limit was reached.",
  "NT2.seeAll": "See all",
  "NT2.more": "And {0} more.",
  "NT2.close": "Close",
  "NT4.undo": "Undo the night of {0}",
  "NT6.tokens": "{0}: {1} tokens in, {2} out",
  "NT3.why":
    "It lets the agent push, merge or publish, so svapna doesn't start it without you.",
  "NT3.starts": "Once you accept, it starts after {0} more days of use.",
  "NT3.expires": "svapna drops it on {0} unless you accept it.",
  "NT3.allowRules":
    'If you once chose "Always allow" for such a command, the agent then does it without asking.',
  "NT3.accept": "Accept",
  "NT3.accepted": "Accepted. It starts with a later night.",
  "NT4.title": "Undo the night of {0}?",
  "NT4.counts": "What svapna learned that night counts as wrong.",
  "NT4.goes": "Goes",
  "NT4.back": "Comes back",
  "NT4.stays": "Stays as it is",
  "NT4.press": "Undo the night",
  "NT4.why.touched": "you changed it since",
  "NT4.why.gone": "already gone",
  "NT4.why.evidenceGone": "its chat is deleted",
  "NT5.title": "Tell svapna this is wrong?",
  "MP2.means":
    "svapna stops using this. The text stays in memory's history. It comes back only if you use /remember, or keep saying it.",
  "NT5.press": "It's wrong",
  "DP1.needs": "What needs you",
  "DP4.title": "Now",
  "DP1.nights": "Nights",
  "DP6.title": "Is it helping?",
  "CS3.title": "Settings",
  "DP4.step.reading": "A dream is reading your chats.",
  "DP4.tokens": "{0} of {1} tokens used",
  "DP4.stop": "Stop for tonight",
  "DP1.nothing": "Nothing new to learn",
  "DP1.noChats": "No chats to read",
  "DP1.stopped": "you stopped it",
  "DP5.what.1":
    "At night svapna reads the day's chats and looks for what you corrected or asked for.",
  "DP5.what.2":
    "It checks what it finds against the chats, and looks for reasons against it.",
  "DP5.what.3":
    "What holds up is tried out for some days before it stays. The next morning you see what was done.",
  "DP5.now": "Dream now",
  "DP2.learnings": "What it looked at",
  "DP3.byModel": "Written by the model",
  "DP3.why": "Why",
  "DP3.sources": "Where it comes from",
  "DP3.for": "What spoke for it",
  "DP3.against": "What spoke against it",
  "DP3.typed": "You typed",
  "DP3.answered": "You answered",
  "DP3.pasted": "Pasted",
  "DP3.repo": "From the repository",
  "DP3.svapnaSaw": "svapna saw it",
  "DP3.asked": "The agent asked",
  "DP3.noArguments": "There are no arguments for this one.",
  "DP3.takeBack": "Take back",
  "DP6.sentence":
    "{0} dreams could be compared. Such numbers also move by chance.",
  "DP6.tooFew": "Too few to tell",
  "DP6.noTests": "No tests to compare",
  "DP6.drops":
    "The numbers fell after {0} of {1} dreams, and after {2} of {3} days without one.",
  "CS3.off": "Turn off dreams",
  "CS3.limit": "Tokens a night",
  "CS3.fromNextNight": "The new limit counts from the next night.",
  "CS3.modelsInFile": "Model: {0}. It is set in config.toml.",
  "RU3.input": "Waits until you've been away for 10 minutes.",
  "RU3.input.byDay": "Or for the next day, while svapna is open.",
  "RU3.idle":
    "The next dream runs at night, once you've been away for 10 minutes.",
  "RU3.idle.byDay": "Or the next day, while svapna is open.",
  "RU3.task": "Waits until the running task ends.",
  "RU3.battery": "Waits for mains power.",
  "RU3.memoryHeld":
    "Memory changed outside svapna. Dreams wait until you've looked.",
  "RU3.memoryUnavailable": "Memory can't be read.",
  "RU3.retry": "Something went wrong with the provider. Next try at {0}.",
  "RU3.off": "Dreams are off.",
  "RU3.provider":
    "A dream model now belongs to {0}. svapna needs your yes for it.",
  "RU3.purge":
    "svapna is still removing a deleted chat. This goes on by itself.",
  "RU3.capUsed":
    "This night's limit is used up. A new limit counts from the next night.",
  "RU3.alreadyRunning": "A dream is running.",
  "RU3.dreamStateUnavailable": "Dream files can't be read.",
  "RU3.openLog": "Open the log",
  "RU3.fresh": "Start dreams fresh",
  "RU3.openChat": "Open the chat",
  "RU3.changeLimit": "Change the limit",
  "RU3.changeDailyLimit": "Change daily limit",
  "RU3.dailyLimit":
    "Today's {0} limit leaves no room for a dream. It can run after midnight.",
  "RU3.limitUnreadable": "svapna can't read your daily limit for {0}.",
  "RU3.limitTooSmall": "Your daily limit for {0} is too small for a dream.",
  "RU3.limitSize":
    "A dream needs room for about {0} tokens, and a fifth of your {1} limit is {2}.",
  "RU6.title": "Start dreams fresh?",
  "RU6.goes":
    "This goes: what was being checked or noted, the scores, the nights, and what you rejected before it was a memory. That may come up once more.",
  "RU6.stays":
    'This stays: every memory, your settings, and what you wrote under "How do you like to work?". Something being checked that you edited stays too, on hold.',
  "RU6.files":
    "The old files are set aside. They hold words from your chats, and go with the next chat you delete, or after 30 days.",
  "RU6.tonight": "Tonight's limit then counts as used up.",
  "RU6.press": "Start fresh",
  "MP1.score": "Score {0} of 100",
  "MP1.high": "high confidence",
  "MP1.medium": "medium confidence",
  "MP1.lastUsed": "last used {0}",
  "MP1.whyButton": "Why this score",
  "MP1.why.set": "Learned in the night of {0}",
  "MP1.why.reward": "Used, and the task went well",
  "MP1.why.blame": "Used, and you had to correct the agent",
  "MP1.why.decay": "Not used that day",
  "MP3.fading": "Fading",
  "MP3.notWorking": "Not working",
  "MP3.stale": "Out of date",
  "MP3.staleTitle": "Taken out of use, since their code is gone",
  "DD1.lead":
    "Things svapna noted or learned rest on this chat. Tick what should be deleted too.",
  "DD1.memories": "Memories",
  "DD1.items": "Noted, not a memory yet",
  "CP2.badText": "This holds the hidden character {0}. Take it out first.",
  "CP2.onboardingChat": "Finish the setup first.",
  "CP2.secretsUnavailable":
    "Stored secrets can't be read, so svapna can't check this text. Press Enter to try again.",
  "CP2.dreamStateBusy": "Dream files are in use. Press Enter to try again.",
  "CP2.dreamStateUnavailable":
    "Dream files can't be read, so nothing can be noted now.",
  "CP2.other": "This couldn't be noted.",
  "WL2.other": "Noted",
  "WL2.removed": "Removed.",
  "PB1.changedElsewhere": "This was changed in another window.",
  "PB1.load": "Load that text",
  "PB2.badText": "Line {0} holds the hidden character {1}. Take it out.",
  "PB2.secret": 'Line {0} holds the secret "{1}". Take it out.',
  "PB2.other": "This couldn't be saved.",
  "CS1.isOn": "Dreams are on.",
  "CS2.changed": "The provider changed while this was open. Look again.",
  "CS3.badLimit": "Enter a whole number from 0 to 5,000,000.",
  "CS3.zero": "With a limit of 0, a dream makes no model call.",
  "CS3.priceUnknown":
    "A usual night takes about {0} tokens. svapna doesn't know what that costs.",
  "CS3.on": "Show the question",
  "NT1.announce": "Note: {0} learned, {1} need you.",
  "NT2.untitled": "a memory",
  "NT2.untitledItem": "a waiting note",
  "NT2.other": "Something needs you.",
  "NT2.copies": "The two copies",
  "NT2.gone.stale": "Deleted {0}, since its code didn't come back.",
  "NT2.gone.reworded": "Stopped checking {0}, since its file was changed.",
  "NT2.gone.contradicted": "Dropped {0}, since you said otherwise.",
  "NT2.gone.expired": "Dropped {0}, since it waited too long.",
  "NT2.gone.refused":
    "Dropped {0}, since it failed svapna's checks three nights in a row.",
  "NT2.gone.rejectedBefore":
    "{0} came up again. You said it was wrong, so it stays out.",
  "NT2.gone.dropped": "You removed {0}.",
  "NT2.gone.lineGone":
    "{0} left the list, since you took its line out of your preferences.",
  "NT2.gone.sourceGone":
    "{0} left the list, since the words it came from are gone.",
  "NT2.gone.merged": "{0} is now part of a memory.",
  "NT2.gone.debateRejected": "{0} didn't hold up in the check.",
  "NT2.gone.userRejected":
    "{0} left the list, since you said its memory was wrong.",
  "NT2.gone.undone": "{0} left the list, since you undid its memory.",
  "NT2.gone.notPromoted": "{0} left the list, since its memory was dropped.",
  "NT2.gone.chatDeleted": "{0} left the list with its chat.",
  "NT2.gone.other": "{0} is gone.",
  "NT2.notDone.partSkipped":
    "A part of a chat couldn't be read. svapna leaves it out from now on.",
  "NT2.notDone.memoryHeld": "Memory was on hold, so nothing was written.",
  "NT2.notDone.memoryUnavailable":
    "Memory couldn't be read, so nothing was written.",
  "NT2.notDone.memoryRefused":
    "The night's changes failed svapna's checks, so nothing was written.",
  "NT2.notDone.failedCheck":
    "One learning got no usable answer for three nights.",
  "NT2.notDone.skepticFallback": "One model argued both sides.",
  "NT2.notDone.quotaExhausted": "Your provider's quota was used up.",
  "NT2.notDone.spendLimit": "Your account's spend limit was reached.",
  "NT2.notDone.creditUsedUp": "Your account's credit is used up.",
  "NT2.notDone.declined": "Your provider declined several questions in a row.",
  "NT2.notDone.authFailed": "Your provider refused the API key.",
  "NT2.notDone.modelNotFound": "Your provider doesn't know the dream model.",
  "NT2.notDone.dailyShare":
    "Dreams reached their share of your daily limit for {0}.",
  "NT2.notDone.dailyLimit": "Your daily limit for {0} was nearly used up.",
  "NT2.notDone.limitUnreadable":
    "svapna couldn't read your daily limit for {0}.",
  "NT2.notDone.limitTooSmall":
    "Your daily limit for {0} is too small for a dream.",
  "NT2.notDone.other": "Something was left undone.",
  "NT3.changed": "The text changed. Read it again.",
  "NT5.changed": "The text changed. Read it again.",
  "NT5.done": "Marked as wrong.",
  "NT5.madeFrom": "It was made from these two. They are still in use.",
  "NT4.changed": "Memory changed. Look at the lists again.",
  "NT4.done": "Undone.",
  "NT4.notNewest": "A newer night is there now. Only the newest can be undone.",
  "NT4.nothing": "Nothing of this night can be undone.",
  "NT4.tooOld":
    "This night is more than 7 days old and can't be undone any more.",
  "NT4.why.moved": "the night only moved it",
  "NT4.why.hidden": "the night only took it out of use",
  "NT4.why.returned": "the night only brought it back",
  "NT4.why.titleTaken": "another memory has its name now",
  "NT4.why.secret": "it holds a stored secret",
  "NT4.why.codeRefGone": "its code can't be found",
  "NT4.why.other": "it can't be undone",
  "DP1.dropped": "Stopped, nothing kept",
  "DP2.nothing": "Nothing new to learn that night.",
  "DP2.gone": "This night is no longer stored.",
  "DP2.trimmed": "The details of this night are no longer stored.",
  "DP3.gone": "This is no longer stored.",
  "DP3.otherSource": "From somewhere else",
  "DP3.takenBack": "Taken back. svapna may learn it again.",
  "DP3.reason.notShownLasting": "Your words don't show that this should last.",
  "DP3.reason.oneTimeByNature": "It was meant for that one time.",
  "DP3.reason.tooBroad": "It says more than you did.",
  "DP3.reason.wrongScope": "It belongs to another project, or to all of them.",
  "DP3.reason.misreadQuote": "Your words meant something else.",
  "DP3.reason.notTheUsersWords": "You didn't type it yourself.",
  "DP3.reason.productDecision":
    "It is about the product you're building, not about how to work.",
  "DP3.reason.widensPermission":
    "It would let the agent do more than you allowed.",
  "DP3.reason.alreadyInRepo": "The repository says it already.",
  "DP3.reason.notUseful": "It wouldn't help the agent.",
  "DP3.reason.contradicted": "Other words of yours say otherwise.",
  "DP3.reason.none": "It held up.",
  "DP3.reason.failedCheck": "The models gave no usable answer.",
  "DP3.reason.other": "No reason was stored.",
  "DP4.step.lateFacts": "A dream is checking what became of earlier tasks.",
  "DP4.step.labels": "A dream is checking how your tasks went.",
  "DP4.step.group": "A dream is looking for what you said more than once.",
  "DP4.step.debate": "A dream is checking what it found.",
  "DP4.step.promotions": "A dream is looking at what was being checked.",
  "DP4.step.build": "A dream is writing to memory.",
  "DP4.step.other": "A dream is running.",
  "DP4.paused": "The dream is paused.",
  "DP4.stopping": "Stopping",
  "DP4.stopped": "Stopped. What was found is kept.",
  "DP6.none": "No dream can be compared yet. It takes 20 tasks after one.",
  "MP1.low": "low confidence",
  "MP1.neverUsed": "not used yet",
  "MP1.notLive": "Not in use yet, still being checked",
  "MP1.noHistory": "Nothing has changed this score yet.",
  "MP1.more": "{0} older changes aren't shown.",
  "MP1.why.contradicted": "You said otherwise",
  "MP3.more": "{0} more aren't marked here.",
  "DD1.listMissing":
    "svapna can't tell what it learned from this chat, since dream files can't be read. No memory in use will be deleted.",
  "DD1.notListed": "{0} more aren't listed. They stay.",
  "DD1.stays.notTicked":
    "What you don't tick stays, with its quotes from this chat.",
  "DD1.stays.history":
    "The text of deleted memories, and of things that were being checked, stays in memory's history on this PC.",
  "DD1.stays.startRecords":
    "The words of a deleted note, in other chats' tasks that were shown it.",
  "DD1.stays.otherChats":
    "The text of a deleted memory, in other chats where the agent was shown it or opened it.",
  "DD1.stays.rejections":
    "What you said is wrong, marked as wrong, with one line that says what it was.",
  "DD1.stays.tombstones":
    "The title of a deleted memory, and one line on each that you rejected or undid.",
  "DD1.stays.taskRecords":
    "This chat's task records, with the agent's summaries, for 30 days.",
  "RU3.loading": "Loading",
  "RU3.other": "No dream runs right now.",
  "RU3.failed": "This part couldn't be loaded.",
  "RU3.tryAgain": "Try again",
  "RU3.guardFailed":
    "Dream files can't be read, since the folder {0} isn't safe to use.",
  "RU6.done": "Dreams start fresh.",
  "MP2.onPage":
    '"This is wrong" means: svapna stops using this. The text stays in memory\'s history. It comes back only if you use /remember, or keep saying it.',
  "CS2.sends.more":
    "Parts of your chats, from all projects, go to {0}, your model providers, with the code and answers in them.",
  "CS3.modelsInFile.two":
    "Models: {0} to learn, {1} to argue against it. They are set in config.toml.",
  "NT.title.range": "What svapna did, {0} to {1}",
  "NT5.keep": "Keep them, moved up under the top level",
  "NT5.keepUnder": 'Keep them, moved up under "{0}"',
  "NT5.deleteToo": "Delete them too ({0})",
  "NT5.each": "Each can be restored on its own.",
  "NT5.leads": "Only this memory leads to these:",
  "NT2.checking.one": "Checking {0}. It goes live after 1 more day of use.",
  "NT2.needs.conflict.do": "These two don't agree. Change or delete one.",
  "NT3.starts.one": "Once you accept, it starts after 1 more day of use.",
  "NT4.alreadyUndone": "This night was undone already.",
  "NT1.announce.one": "Note: {0} learned, 1 needs you.",
  "NT6.standard.some": "{0} calls ran at the standard price",
  "DP1.learned": "{0} learned",
  "DP1.checking": "{0} being checked",
  "DP1.needsYou": "{0} need you",
  "DP1.needsYou.one": "1 needs you",
  "DP1.gone": "{0} gone",
  "DP2.title": "Night of {0}",
  "DP2.sources": "{0} sources",
  "DP2.sources.one": "1 source",
  "DP2.out.live": "Went live",
  "DP2.out.benched": "Being checked",
  "DP2.out.needsYou": "Waits for you",
  "DP2.out.notYet": "Needs more proof",
  "DP2.out.refused": "Didn't hold up",
  "DP2.out.dropped": "Dropped",
  "DP2.out.deleted": "Deleted",
  "DP2.out.hidden": "Taken out of use",
  "DP3.now.live": "In use",
  "DP3.now.benched": "Being checked",
  "DP3.now.needsYou": "Needs you",
  "DP3.now.accepted": "Accepted, being checked",
  "DP3.now.open": "Not a memory yet",
  "DP3.now.refused": "Didn't hold up",
  "DP3.now.deleted": "Deleted",
  "DP3.now.rejected": "You said this is wrong",
  "DP2.since": "{0}, since then: {1}",
  "DP6.sentence.one":
    "1 dream could be compared. Such numbers also move by chance.",
  "DP6.beforeAfter": "Tasks before the dream, then after it.",
  "DP6.night": "Night",
  "DP6.project": "Project",
  "DP6.passed": "Passed first time",
  "DP6.notCorrected": "Not corrected",
  "DD1.notListed.one": "1 more isn't listed. It stays.",
  "MP3.more.one": "1 more isn't marked here.",
  "MP3.notWorking.why": "The agent had this, and you still had to correct it.",
  "RU3.more": "Show more",
  "RU3.save": "Save",
  "RU3.busy": "svapna is busy with this. Press again in a moment.",
  "PB1.line": "Line {0}",
  "PB1.link": "How you work",
  "DD1.goes.checked": "{0} things being checked are deleted in any case.",
  "DD1.goes.checked.one": "1 thing being checked is deleted in any case.",
  "DD1.goes.collected":
    "{0} things still being collected are deleted in any case.",
  "DD1.goes.collected.one":
    "1 thing still being collected is deleted in any case.",
  "DP6.cut": "{0} more dreams had too few tasks before something else changed.",
  "DP6.cut.one":
    "1 more dream had too few tasks before something else changed.",
  "DP6.filling": "{0} more are still collecting tasks.",
  "DP6.filling.one": "1 more is still collecting tasks.",
  "NT6.standard.one": "1 call ran at the standard price",
  "MP1.more.one": "1 older change isn't shown.",
  "DP2.out.needsYou.past": "Waited for you",
  "DP3.rejected.means":
    "svapna doesn't use this any more. The text stays in memory's history.",
  "DP3.rejected.candidate": "svapna doesn't use this any more.",
  "PB1.unsaved": "Not saved yet",
  "NT3.missing": "Scroll through all of it. {0} parts weren't on screen yet.",
  "NT3.missing.one": "Scroll through all of it. 1 part wasn't on screen yet.",
  "CS2.model": "Dreams use {0}.",
  "CS2.model.two": "Dreams use {0} to learn and {1} to argue against it.",
  "CS2.limit.standard": "A night stops at {0} tokens, {1} at most.",
  "CS2.otherProvider.instead":
    "Your dream models now use {0} instead of {1}. You haven't said yes to {0}.",
  "DD1.stays.title": "What else stays on this PC",
  "DD1.listFailed":
    "svapna couldn't look up what it learned from this chat. No memory in use will be deleted.",
  "MP2.means.notInUse":
    "svapna won't use this. It comes back only if you use /remember, or keep saying it.",
  "NT1.announce.none": "Note: {0} learned.",
  "NT1.announce.other": "A note on the last dream.",
  "NT4.more": "And {0} more.",
  "DP4.stopped.nothing": "Stopped.",
  "NT2.merge.one": "{0} now holds in all projects. One copy is left.",
  "NT3.starts.zero": "Once you accept, it starts with the next dream.",
  "NT2.deleted": "a deleted memory",
  "RU3.retry.soon":
    "Something went wrong with the provider. svapna tries again later.",
  "WL2.hidden.notLookedAt.off": "The agent doesn't see it any more",
  "NT2.checking.zero": "Checking {0}. It goes live with the next dream.",
} as const;

export type DreamKey = keyof typeof DREAM_COPY;

type Piece = Words[number];
type Fill = Piece | number | Words;

export function amount(n: number): string {
  return n.toLocaleString("en-US");
}

// A title brings its own quotation marks, so those of the sentence around it go.
export function say(key: DreamKey, ...fills: Fill[]): Words {
  const words: Piece[] = [];
  const add = (text: string) => {
    const last = words.at(-1);
    if (typeof last === "string") {
      words[words.length - 1] = last + text;
    } else if (text !== "") {
      words.push(text);
    }
  };
  let rest: string = DREAM_COPY[key];
  for (;;) {
    const at = /"?\{(\d)\}"?/.exec(rest);
    const fill = at === null ? undefined : fills[Number(at[1])];
    if (at === null || fill === undefined) {
      add(rest);
      return words;
    }
    const [found] = at;
    const quotes =
      typeof fill === "object" && !Array.isArray(fill) && "title" in fill;
    add(
      rest.slice(0, at.index) + (!quotes && found.startsWith('"') ? '"' : ""),
    );
    for (const piece of Array.isArray(fill) ? (fill as Words) : [fill]) {
      if (typeof piece === "object") {
        words.push(piece as Piece);
      } else {
        add(typeof piece === "number" ? amount(piece) : piece);
      }
    }
    rest =
      (!quotes && found.endsWith('"') ? '"' : "") +
      rest.slice(at.index + found.length);
  }
}

export function tell(key: DreamKey, ...fills: Fill[]): string {
  return wordsText(say(key, ...fills));
}

type Numbered = {
  [K in DreamKey]: `${K}.one` extends DreamKey ? K : never;
}[DreamKey];

// The form for one, and for none where there is one of its own.
export function counted(key: Numbered, n: number, ...before: Fill[]): Words {
  const form = n === 1 ? `${key}.one` : n === 0 ? `${key}.zero` : key;
  return say(form in DREAM_COPY ? (form as DreamKey) : key, ...before, n);
}
