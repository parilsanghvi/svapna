// The strings of M5's appendix by id, typed from docs/specs/m5-memory-view.md and never read from the app (m5-memory-view-tests.md "Conventions").
export const M5 = {
  "PG-1": "Memory",
  "PG-2": "Memory for <name>",
  "PG-3": "Memory for all projects",
  "PG-4": "Memory for <name>",
  "PG-5":
    "What svapna remembers in every project. A new task starts with the top level, and the agent can open the rest.",
  "PG-6":
    "What svapna remembers in this project. A new task starts with the top level, and the agent can open the rest.",
  "PG-7": "Back",
  "PG-8": "Projects with no chats",
  "PG-9": "A project svapna has no folder for",
  "PG-10": "And <n> more projects.",
  "PG-11": "Memory for a project with no folder",
  "LD-1": "Loading memory…",
  "LD-2": "svapna's memory is starting…",
  "LD-3": "svapna couldn't read memory just now.",
  "LD-4": "Memory is changing too fast to show.",
  "LD-5": "Try again",
  "LD-6": "This memory isn't there any more.",
  "LD-6b": "See it in deleted memories",
  "LD-7": "No memories in this project yet.",
  "LD-8": "No memories for all projects yet.",
  "LD-9": "svapna doesn't know this project any more.",
  "LD-10": "Saving. Other changes wait until it's done.",
  "SN-1": "needs you",
  "SN-2": "not working",
  "SN-3":
    "Memory was changed outside svapna. svapna isn't using the change, and nothing can be saved until you decide. · See the change",
  "SN-4":
    "svapna's memory isn't working, so it can't be shown or changed. · See why",
  "SN-5":
    "Memory was changed outside svapna. Tasks don't use the change until you accept it. · Open Memory",
  "SN-6": "svapna's memory isn't working. Tasks run without it. · Open Memory",
  "SN-7":
    "Memory had been changed outside svapna, so this task didn't use the change. · Open Memory",
  "SN-8":
    "svapna's memory wasn't working, so this task ran without it. · Open Memory",
  "TR-1":
    "Heading · Preference · Convention · Pointer · How you work · Lesson learned",
  "TR-2": "All projects",
  "TR-3": "Pinned",
  "TR-4": "Protected",
  "TR-5": "Out of date",
  "TR-6": "Shared",
  "TR-7": "Already shown above",
  "TR-8": "Filter by title",
  "TR-9": "<n> memories",
  "TR-10": 'No title has "<text>".',
  "TR-11":
    "Use in the last <n> finished tasks. · opened <n>, declared <n> · in the last <n> tasks in all projects",
  "TR-12": "Checking code references…",
  "TR-13": "Some code references couldn't be checked. · Check again",
  "TR-13b":
    "Code references checked. / Code references checked. <n> out of date.",
  "TR-14":
    "Add a memory · Arrange the top level · Group under a new heading · Deleted memories",
  "TR-15": "Unsaved changes",
  "TR-16": "Unsaved drafts",
  "TR-17": "A new memory with no title yet",
  "ND-1":
    "Summary · When to open it · Text · Links · Code references · Use · Evidence · History · Details",
  "ND-2": "Formatted · As written",
  "ND-3":
    "Not written by svapna, so it's shown as written. / Not written by svapna.",
  "ND-4": "Formatting would hide part of this text, so it's shown as written.",
  "ND-5": "No text.",
  "ND-6": "Leads to · May conflict with · Linked from",
  "ND-7": "Top level",
  "ND-8": "None.",
  "ND-9": "File · Name in the file · Branch · Commit",
  "ND-12": "And <n> more.",
  "ND-13":
    "In the last <n> finished tasks: shown at the start in <n>, listed in <n>, opened in <n>, declared in <n>.",
  "ND-14": "Counted in all projects.",
  "ND-15":
    "Id · Where · Kind · Written by · Model · Dream version · Created · Changed · Protected",
  "ND-16":
    "You wrote or changed this memory's text. svapna marks it so that its own later rewriting leaves it alone.",
  "ND-17": "This is how the memory was on <time>.",
  "ND-18": "A memory that isn't there any more",
  "ND-19": "Older versions aren't listed.",
  "ND-20": "Checking…",
  "ND-21": "Found on <branch>. / Found at its commit.",
  "ND-22":
    "Out of date: this file isn't on <branch> any more. / Out of date: this file isn't there any more.",
  "ND-23":
    "Out of date: <name> isn't in this file on <branch> any more. / Out of date: <name> isn't in this file.",
  "ND-24": "The commit it was recorded at isn't in this checkout.",
  "ND-25":
    "Not checked: svapna doesn't know where this project's folder is now.",
  "ND-26": "Not checked: the project's folder isn't a git repository.",
  "ND-27": "Not checked: git is missing or too old.",
  "ND-28": "Not checked: the file isn't downloaded in this checkout.",
  "ND-29": "Not checked: its branch is gone, and svapna found no main branch.",
  "ND-30": "Not checked this time. · Check again",
  "ND-31": "Can't be checked: the reference doesn't point to anything here.",
  "ND-40": "Changed outside svapna",
  "ND-41": "Removed outside svapna",
  "ND-42": "You added it",
  "ND-43": "You added or grouped memories under it",
  "ND-44": "You edited it",
  "ND-45": "You pinned or unpinned it",
  "ND-46": "You changed its links",
  "ND-47": "You deleted it",
  "ND-48": "Its links changed when you deleted another memory",
  "ND-49": "You restored it",
  "ND-50": "You restored a memory under it",
  "ND-51": "Changed by svapna",
  "ND-52": "This version can't be read.",
  "ND-53":
    "Edit · Pin / Unpin · Move · Change links · Add a memory under this · Group under a new heading · Delete · Restore this version",
  "ND-54": "Date · Source · Project · Snippet · Fingerprint",
  "ND-55":
    "You typed it · You pasted it · From the project's files · From a tool's output · Other · Your reply to svapna · svapna saw it happen",
  "ND-56": "Not protected",
  "ND-57": "leads here · may conflict",
  "ND-58": "You changed it",
  "ND-59": "You · svapna",
  "ND-60": "All projects · This project",
  "DL-1": "Deleted memories",
  "DL-2": "No deleted memories.",
  "DL-3": "Older ones aren't listed.",
  "DL-4":
    "svapna doesn't use these. Their text stays in the memory history on this PC, so you can restore them.",
  "DL-5": "Deleted <date> · Restore",
  "HC-1": "Memory was changed outside svapna",
  "HC-2":
    "Something other than svapna changed the memory on this PC. svapna did not write the text below.",
  "HC-3":
    "Until you decide, tasks use memory as it was before, and nothing can be saved.",
  "HC-5":
    "svapna has no earlier memory to go back to. Until you decide, tasks run without memory.",
  "HC-6": "Added · Removed · Changed",
  "HC-7": "memory · top level · deleted entry · set-aside memory",
  "HC-7b": "set-aside memory: svapna won't use it or show it.",
  "HC-8": "Files that don't belong in memory. svapna didn't read them.",
  "HC-9": "And <n> more changes. / And <n> more files.",
  "HC-9b": "Show more · Show more of this change",
  "HC-10": "Reading the change…",
  "HC-11":
    "svapna couldn't read the change in time. You can try again. / svapna couldn't read the change in time. You can try again, or undo it.",
  "HC-12":
    "This change is too large to show in full, so svapna can't accept it.",
  "HC-13": "svapna's memory no longer points to any version.",
  "HC-14": "svapna's memory points to something svapna can't read.",
  "HC-15":
    "svapna's checks found no problem in how this change is written. They don't judge what it says. Read it before you accept it.",
  "HC-16": "svapna can't accept this change:",
  "HC-17":
    "svapna couldn't finish checking this change. It checks again when you accept. · Check this change again",
  "HC-18": "Checking the change…",
  "HC-19": "Accept the change · Undo the change",
  "HC-20":
    "Undo puts memory back as it was before. svapna keeps the undone version on this PC, but this page can't bring it back.",
  "HC-21": "Memory changed again. This is the change as it is now.",
  "HC-22": "Change accepted. / Change undone. / The change is gone.",
  "HC-23": "Cut here: the change is longer than svapna shows.",
  "HC-24": "This isn't text, so svapna can't show it.",
  "HC-25": "Only the line endings changed.",
  "HC-26":
    "It has files that don't belong in memory, so svapna can't accept it.",
  "HC-27": "Undo this change?",
  "HC-28":
    "Memory goes back to how it was before the change. svapna keeps the undone version on this PC, but this page can't bring it back.",
  "HC-29": "Cancel · Undo the change",
  "HC-30": "svapna can't accept this change.",
  "HC-31": "Accepting… · Undoing…",
  "HC-32": "This path is longer than svapna shows.",
  "HC-33": "Go to the end of the change",
  "HC-34":
    "svapna can't accept this change until all of it is listed. Show more, above, lists the rest.",
  "UN-1": "svapna's memory isn't working",
  "UN-2": "Chats and tasks still work, without memory.",
  "UN-3":
    "svapna's memory needs git, and git isn't installed. Install it, then check again.",
  "UN-4": "svapna's memory needs a newer git. Update it, then check again.",
  "UN-5":
    "svapna found something in its memory folder that it didn't put there, so it stopped using memory.",
  "UN-5a":
    "svapna didn't put this here. Don't open it. Move it out of the memory folder, then check again.",
  "UN-5b":
    "This is a link, not a real file or folder, and svapna doesn't follow links in its memory folder. If you put it there, put the real file or folder back in its place. Otherwise delete the link, which leaves what it points to alone. Then check again.",
  "UN-5c":
    "A file in svapna's memory folder is shared with another place on the same disk, so svapna stopped using memory.",
  "UN-5d":
    "Don't delete this file: it is most likely part of svapna's memory. A second copy of the memory folder on this disk shares it. Copying the folder with git clone or some backup tools does that. Delete that copy, or move it to another disk, then check again.",
  "UN-6": "The memory folder is missing from svapna's data folder.",
  "UN-7":
    "This memory was written by a newer version of svapna. Update svapna, then check again.",
  "UN-8": "Part of the memory is damaged, so svapna stopped using it.",
  "UN-9": "svapna couldn't read its memory.",
  "UN-10":
    "svapna checked its memory and found problems, so it isn't using it:",
  "UN-11":
    "svapna couldn't use its memory folder. Another program may have it open, or the disk may be full.",
  "UN-12": "svapna can't use its memory right now.",
  "UN-13": "Check again · Start memory fresh · Open the log",
  "UN-14": "Checking…",
  "UN-15": "It still isn't working.",
  "UN-16": "svapna's memory is working again.",
  "UN-18": "Start memory fresh?",
  "UN-19":
    "All memory, for every project, is set aside, and svapna starts with an empty one. The old files move to a new folder in <data folder>, with a name that starts with memory.broken-. svapna doesn't delete them, and can't load them again. If they hold a password or key, it stays in that folder.",
  "UN-20": "Cancel · Start fresh",
  "UN-21":
    "svapna couldn't move the old memory aside. Another program may have it open. Try again.",
  "UN-22": "Starting fresh…",
  "FM-1": 'Add a memory · Edit "<title>" · Restore "<title>"',
  "FM-2":
    "Title · Summary · When to open it · Text · Code references · Pinned · Where · Under · Kind",
  "FM-3":
    'Say when an agent should open this, for example "Before changing the database schema".',
  "FM-4":
    "A pinned memory keeps its place when svapna later tidies memory by itself. Nothing does that yet.",
  "FM-5": "This project · All projects",
  "FM-6":
    "Heading: groups other memories. · Preference: how you like things done. · Convention: how a project does things. · Pointer: where something is.",
  "FM-7":
    "<n> of <limit> characters / <n> of <limit> bytes / <n> over the limit",
  "FM-8": "Add a reference · Remove",
  "FM-9": "The branch and commit come from the project's folder as it is now.",
  "FM-10":
    "svapna couldn't read the project's branch and commit. / This project has no commits yet, so it can't be referenced.",
  "FM-11": "Save · Discard changes · Restore · Cancel",
  "FM-12": "Saving…",
  "FM-13": "Saved.",
  "FM-13b": "Not saved: <heading>",
  "FM-14":
    "Memory changed somewhere else. Nothing here was affected. Press Save again. / Memory changed somewhere else. Nothing here was affected. Press it again. (for Pin)",
  "FM-15":
    "This memory was changed somewhere else since you opened it. The saved text is shown under yours. · Keep my text · Reload",
  "FM-16":
    "This memory was deleted somewhere else, so this can't be saved. You can still copy your text.",
  "FM-17":
    "The memory you chose to put this under isn't there any more. It goes to the top level unless you pick another.",
  "FM-18":
    "The connection dropped while saving, so svapna can't tell if it worked. Look at the list before you do it again.",
  "FM-18b": "The connection dropped before this was saved. Press Save again.",
  "FM-19": "Saved now: <value> / Pinned / Not pinned",
  "FM-20": "A memory can have at most 10 code references.",
  "FM-21": "This is far too long to save.",
  "FM-22":
    "Save needs a title. / Save needs a summary. / Save needs when to open it. / Save needs a title and a summary. / Save needs a title and when to open it. / Save needs a summary and when to open it. / Save needs a title, a summary and when to open it.",
  "FM-23":
    "A memory for all projects can't point to code. Your code references are kept in case you switch back to This project. Otherwise they aren't saved.",
  "PB-1": "This can't be blank.",
  "PB-2": "Too long: <actual>, and the limit is <limit>.",
  "PB-3": "<where> has too many items: <actual>, and the limit is <limit>.",
  "PB-4":
    "This has a hidden or control character memory doesn't store: <mark>. Remove it.",
  "PB-5":
    'Another memory here already has this title: "<title>". / More than one memory here has this title: <path>',
  "PB-6":
    "The top level is full. Group some memories under a heading, move them lower, or shorten their titles and hints.",
  "PB-7":
    "<where> is too long to open, counting the titles and hints of what it leads to. Shorten it or link fewer memories.",
  "PB-8":
    'Nothing would lead to "<title>" any more. List it somewhere first. / Nothing would lead to this memory any more: <path>',
  "PB-9": "The top level is missing.",
  "PB-10": "<where> links to a memory that isn't there.",
  "PB-11": "<where> links to another project's memory.",
  "PB-12": "A memory for all projects can't link to one project's memory.",
  "PB-13": "<where> has a link that isn't allowed or is there twice.",
  "PB-20": "That commit isn't in this project's folder.",
  "PB-21": "That file isn't in the project at that commit.",
  "PB-22": "That name isn't in the file at that commit.",
  "PB-23": "A folder can't have a name in it. Leave the name out.",
  "PB-24":
    "svapna couldn't check this reference, so it can't be saved. Remove it, or try again later.",
  "PB-24b":
    "svapna couldn't check this reference, so the change can't be accepted. Check this change again later.",
  "PB-25": 'Use a path inside the project, with "/" between folders.',
  "PB-26": "This file may hold secrets, so memory can't point to it.",
  "PB-27": "That isn't a full commit id. / That isn't a branch name.",
  "PB-28":
    "This reference is already here. / A memory for all projects can't point to code.",
  "PB-29": "Remove this reference",
  "PB-30":
    "This holds the value of <name>. Memory never stores those. Take it out. A version saved earlier still holds it. / This holds a private key. Memory never stores those. Take it out. A version saved earlier still holds it. / This holds a key saved in svapna. Memory never stores those. Take it out. A version saved earlier still holds it.",
  "PB-40":
    "<where>: svapna's record of this memory was removed or changed by hand.",
  "PB-41": "<where> has details svapna doesn't allow.",
  "PB-42": "<where> can't be read as a memory.",
  "PB-59": "<where> has a problem this version of svapna can't describe.",
  "PB-60": "And <n> more problems.",
  "PB-60b": "<n> problems / 1 problem",
  "PB-61": "Not saved. Fix this first:",
  "PB-80": "Something went wrong in svapna's memory. Try again.",
  "PB-81":
    "svapna's memory is busy, so nothing was saved. Try again in a moment.",
  "PB-82": "Pick another place for this.",
  "PB-83": "The list changed. Pick the memories again.",
  "PB-84": 'The text can\'t start with a line "+++".',
  "PB-85": "That is too many changes at once. Make fewer at a time.",
  "PB-86":
    "svapna couldn't read this part of the change, so svapna can't accept it: <path>",
  "PB-86b": "svapna couldn't read this change, so svapna can't accept it.",
  "PB-87": "This part was written by a newer version of svapna: <path>",
  "PB-88":
    "svapna couldn't check the text for your keys, so nothing was saved. Try again.",
  "PB-88b":
    "svapna couldn't check the text for your keys, so the change wasn't accepted. Try again.",
  "LN-1":
    'Links of "<title>" · The top level · Move "<title>" · Group under a new heading',
  "LN-2": "Add a link · Move up · Move down · Remove · List it somewhere else",
  "LN-3": "This memory is listed under:",
  "LN-4": "It has to be listed somewhere.",
  "LN-5": "Pick 1 to 20 memories. They move under the new heading together.",
  "LN-6": "Pick a memory",
  "LN-8": 'Under: Top level / Under: "<title>"',
  "LN-7":
    "A memory can lead to at most 20 others, and can conflict with at most 10.",
  "DR-1": "Delete this memory?",
  "DR-2":
    "svapna stops using it, but its text stays in the memory history on this PC, so you can restore it. If it holds a password or key, change that password or key too.",
  "DR-3": "These links to it go too:",
  "DR-4": "Only this memory leads to these:",
  "DR-5":
    'Keep them, moved up under "<title>" / Keep them, moved up under the top level',
  "DR-6": "Delete them too (<n>)",
  "DR-7": "Cancel · Delete",
  "DR-8": "Each can be restored on its own.",
  "DR-9": "Deleted.",
  "DR-10": "Memory changed somewhere else. Check this again.",
  "DR-11":
    "This is the version from <time>. Restoring brings back only this memory.",
  "DR-11b": "Its links go back to how they were in that version.",
  "DR-12":
    "These links are left out, because the memories aren't there any more:",
  "DR-13": "A memory svapna has no title for",
  "DR-14":
    "This memory's title holds the value of <name>, and a deleted memory keeps its title. Edit the title first, then delete it. / This memory's title holds a private key, and a deleted memory keeps its title. Edit the title first, then delete it. / This memory's title holds a key saved in svapna, and a deleted memory keeps its title. Edit the title first, then delete it. · Edit the title",
  "DR-15":
    "This memory was restored somewhere else. Restoring now puts this version's text in its place.",
  "DR-16": "This memory was deleted somewhere else. Pick where to put it.",
  "TL-1": "The agent says these memories helped:",
  "TL-2": "and <n> more",
  "TL-3": "a memory",
  "TL-4": "svapna's memory isn't working, so this can't be opened.",
} as const;

export type CopyId = keyof typeof M5;

const ONE: Record<string, string> = {
  memories: "memory",
  projects: "project",
  changes: "change",
  files: "file",
  problems: "problem",
};

// Part `at` of an entry (" / " and " · " split it), its <...> filled in; a count of exactly 1 takes the singular.
export function c(
  id: CopyId,
  fill: Record<string, string | number> = {},
  at = 0,
): string {
  let words: string = M5[id].split(/ [/·] /)[at] ?? "";
  if (words === "") {
    throw new Error(`${id} has no part ${String(at)}`);
  }
  if (fill.n === 1) {
    words = words.replace(
      /<n>((?: more)?) (\w+)/,
      (_, more: string, many: string) => `<n>${more} ${ONE[many] ?? many}`,
    );
  }
  return words.replace(/<([a-z ]+)>/g, (_, name: string) => {
    const value = fill[name];
    if (value === undefined) {
      throw new Error(`${id} needs <${name}>`);
    }
    return String(value);
  });
}

export const part = (id: CopyId, at: number): string => c(id, {}, at);
