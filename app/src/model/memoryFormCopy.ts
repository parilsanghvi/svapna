// The strings for changing memory: the forms, the refusals of a write, links, and the delete dialog (M5 FM, PB, LN, DR).
import type { MemoryKind } from "../generated/MemoryKind";
import type { FormKind } from "./memory";
import {
  KIND_LABEL,
  LOAD_COPY,
  NODE_COPY,
  PAGE_COPY,
  type Words,
} from "./memoryCopy";

export const WRITE_COPY = {
  running: "Saving. Other changes wait until it's done.",
  unsaved: "Unsaved changes",
  drafts: "Unsaved drafts",
  noTitle: "A new memory with no title yet",
  add: "Add a memory",
  arrange: "Arrange the top level",
  group: "Group under a new heading",
  edit: "Edit",
  pin: "Pin",
  unpin: "Unpin",
  move: "Move",
  changeLinks: "Change links",
  addUnder: "Add a memory under this",
  delete: "Delete",
  restoreVersion: "Restore this version",
  restore: "Restore",
};

const CHANGED = "This memory was changed somewhere else since you opened it.";
const DELETED =
  "This memory was deleted somewhere else, so this can't be saved.";
const LOST =
  "The connection dropped while saving, so svapna can't tell if it worked.";
const EXISTS = "This memory was restored somewhere else.";
const NOW_DELETED = "This memory was deleted somewhere else.";
const OTHERWISE = "Memory changed somewhere else. Nothing here was affected.";

export const FORM_COPY = {
  title: "Title",
  summary: NODE_COPY.summary,
  openWhen: NODE_COPY.openWhen,
  text: NODE_COPY.text,
  codeRefs: NODE_COPY.codeRefs,
  pinned: "Pinned",
  notPinned: "Not pinned",
  where: "Where",
  under: "Under",
  kind: "Kind",
  openWhenHelp:
    'Say when an agent should open this, for example "Before changing the database schema".',
  pinnedHelp:
    "A pinned memory keeps its place when svapna later tidies memory by itself. Nothing does that yet.",
  thisProject: "This project",
  allProjects: "All projects",
  addRef: "Add a reference",
  remove: "Remove",
  refHelp: "The branch and commit come from the project's folder as it is now.",
  noHead: "svapna couldn't read the project's branch and commit.",
  noCommits: "This project has no commits yet, so it can't be referenced.",
  save: "Save",
  discard: "Discard changes",
  saving: "Saving…",
  saved: "Saved.",
  again: `${OTHERWISE} Press Save again.`,
  pinAgain: `${OTHERWISE} Press it again.`,
  changedShort: CHANGED,
  changed: `${CHANGED} The saved text is shown under yours.`,
  keep: "Keep my text",
  reload: "Reload",
  deletedShort: DELETED,
  deleted: `${DELETED} You can still copy your text.`,
  parentGone:
    "The memory you chose to put this under isn't there any more. It goes to the top level unless you pick another.",
  lostShort: LOST,
  lost: `${LOST} Look at the list before you do it again.`,
  failedAway: "Not saved: ",
  notSaved: "The connection dropped before this was saved. Press Save again.",
  savedNow: "Saved now: ",
  refLimit: "A memory can have at most 10 code references.",
  tooLong: "This is far too long to save.",
  refsHidden:
    "A memory for all projects can't point to code. Your code references are kept in case you switch back to This project. Otherwise they aren't saved.",
};

// The kinds a user can pick; only a dream makes the others.
type PickedKind = Exclude<MemoryKind, "behavior" | "aiFailure">;

export const KIND_HELP: Record<PickedKind, string> = {
  index: "groups other memories.",
  userPreference: "how you like things done.",
  projectConvention: "how a project does things.",
  projectPointer: "where something is.",
};

export const KINDS: readonly PickedKind[] = [
  "index",
  "userPreference",
  "projectConvention",
  "projectPointer",
];

export const kindLabel = (kind: MemoryKind): string => `${KIND_LABEL[kind]}:`;

const count = (n: number): string => n.toLocaleString("en-US");

export function countCopy(
  n: number,
  limit: number,
  unit: "characters" | "bytes",
): string {
  return n > limit
    ? `${count(n - limit)} over the limit`
    : `${count(n)} of ${count(limit)} ${unit}`;
}

export const SAVE_REFUSED = {
  fixFirst: "Not saved. Fix this first:",
  removeRef: "Remove this reference",
  parent: "Pick another place for this.",
  entries: "The list changed. Pick the memories again.",
  body: 'The text can\'t start with a line "+++".',
  tooMany: "That is too many changes at once. Make fewer at a time.",
  noSecrets:
    "svapna couldn't check the text for your keys, so nothing was saved. Try again.",
  unknownProject: LOAD_COPY.unknownProject,
};

export const LINK_COPY = {
  topLevel: "The top level",
  add: "Add a link",
  up: "Move up",
  down: "Move down",
  remove: "Remove",
  elsewhere: "List it somewhere else",
  listedUnder: "This memory is listed under:",
  last: "It has to be listed somewhere.",
  groupHelp: "Pick 1 to 20 memories. They move under the new heading together.",
  pick: "Pick a memory",
  limit:
    "A memory can lead to at most 20 others, and can conflict with at most 10.",
};

// LN-8.
export const underWords = (title: string | null): Words =>
  title === null ? [`Under: ${NODE_COPY.topLevel}`] : ["Under: ", { title }];

// FM-22, in the pieces between its links.
export const NEEDS_COPY = {
  starts: (button: string) => `${button} needs `,
  title: "a title",
  summary: "a summary",
  openWhen: "when to open it",
  before: (at: number, of: number) =>
    at === 0 ? "" : at === of - 1 ? " and " : ", ",
};

// FM-1, LN-1: a form's heading, also its draft's name (FM6).
export function formHeading(
  form: FormKind,
  id: string | null,
  title: string | null,
): Words {
  switch (form) {
    case "add":
      return [WRITE_COPY.add];
    case "group":
      return [WRITE_COPY.group];
    case "links":
      return id === "root"
        ? [LINK_COPY.topLevel]
        : title === null
          ? [PAGE_COPY.memory]
          : ["Links of ", { title }];
    default:
      return title === null
        ? [PAGE_COPY.memory]
        : [`${FORM_VERB[form]} `, { title }];
  }
}

const FORM_VERB = {
  edit: WRITE_COPY.edit,
  restore: WRITE_COPY.restore,
  move: WRITE_COPY.move,
};

const SECRET_TITLE =
  ", and a deleted memory keeps its title. Edit the title first, then delete it.";

export const REMOVE_COPY = {
  title: "Delete this memory?",
  text: "svapna stops using it, but its text stays in the memory history on this PC, so you can restore it. If it holds a password or key, change that password or key too.",
  links: "These links to it go too:",
  orphans: "Only this memory leads to these:",
  keep: (title: string | null): Words => [
    "Keep them, moved up under ",
    title === null ? "the top level" : { title },
  ],
  deleteToo: (n: number) => `Delete them too (${count(n)})`,
  each: "Each can be restored on its own.",
  cancel: "Cancel",
  delete: "Delete",
  done: "Deleted.",
  again: "Memory changed somewhere else. Check this again.",
  secret: (name: string | null): Words =>
    name === "private key"
      ? [`This memory's title holds a private key${SECRET_TITLE}`]
      : name === null || name === "svapna key"
        ? [`This memory's title holds a key saved in svapna${SECRET_TITLE}`]
        : [
            "This memory's title holds the value of ",
            { value: name },
            SECRET_TITLE,
          ],
  editTitle: "Edit the title",
};

export const RESTORE_COPY = {
  from: (time: string): Words => [
    "This is the version from ",
    time,
    ". Restoring brings back only this memory.",
  ],
  onlyThis: "Restoring brings back only this memory.",
  linksBack: "Its links go back to how they were in that version.",
  dropped:
    "These links are left out, because the memories aren't there any more:",
  noTitle: "A memory svapna has no title for",
  existsShort: EXISTS,
  exists: `${EXISTS} Restoring now puts this version's text in its place.`,
  nowDeletedShort: NOW_DELETED,
  nowDeleted: `${NOW_DELETED} Pick where to put it.`,
};
