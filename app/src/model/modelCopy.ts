// The words of the model menu, the key card and Claude's chats (Claude C5).
import type { JudgeCause } from "../generated/JudgeCause";
import type { ModelJob } from "../generated/ModelJob";
import type { ProviderId } from "../generated/ProviderId";

export const JOB_NAME: Record<ModelJob, string> = {
  autoChecks: "Auto mode's checks",
  endCheck: "Check at a task's end",
  dreams: "Dreams",
};

export const MODEL_COPY = {
  menu: "Models",
  choose: "Choose a model",
  chat: "This chat",
  all: "All of svapna",
  needsKey: "needs a key",
  next: "The next step uses the new model.",
  same: "Same provider as the chat",
  sameNow: (model: string) => `Same provider as the chat, now ${model}`,
  sameAsks:
    "Same provider as the chat. Claude can't do this job yet, so Auto asks you.",
  sameSkips:
    "Same provider as the chat. Claude can't do this job yet, so this check is left out.",
  notYet: "Claude can't do this job yet.",
  checksGemini: "Gemini Decision 2 and Helium",
  dreamsRead:
    "Dreams read all chats of all projects, whichever model held them.",
  dreamsOff: "Off",
  back: "Back to all models",
  now: (model: string) => `Now on ${model}.`,
  failed: (model: string | null) =>
    model === null
      ? "The model couldn't be changed."
      : `The model couldn't be changed. This chat stays on ${model}.`,
  newChats:
    "New chats keep the model they had, because config.toml couldn't be written.",
  jobFailed: "That couldn't be saved, so nothing changed.",
  dropped:
    "The connection dropped before svapna confirmed the new model. Check it once svapna is connected again.",
  more: "Show more",
  less: "Show less",
  checkOff:
    "Claude can't check commands yet, so Auto asks you about each command that svapna's own rules don't settle.",
  checkUntested: (model: string) =>
    `svapna hasn't tested ${model} for this, so Auto asks you about each command that its own rules don't settle.`,
};

export const END_CHECK_NOT_READY =
  "The check at the end didn't run: Claude can't do this job yet.";

export const CHECK_MESSAGE_DECLINED =
  "Claude declined a message of this task that the check would have to read, so svapna asks.";

// C4 J3, J5: why Auto asks about every command of a chat; told once.
export const checkOffCopy = (cause: JudgeCause, model: string): string =>
  cause === "notMeasured"
    ? MODEL_COPY.checkUntested(model)
    : MODEL_COPY.checkOff;

const MAKER: Record<ProviderId, string> = {
  gemini: "Google",
  claude: "Anthropic",
};

const NAME: Record<ProviderId, string> = { gemini: "Gemini", claude: "Claude" };

export const WAY_COPY = {
  declined: (why: string | null) =>
    why === null
      ? "Claude declined this request."
      : `Claude declined this request: ${why}`,
  half: "Not finished.",
  onlyGemini:
    "Claude won't get this message again. Write a new one, or switch to Gemini.",
  onlyNew: "Claude won't get this message again. Write a new one to go on.",
  both: "Both Claude models declined what a tool returned. Write a new message, or switch to Gemini.",
  bothOnlyNew:
    "Both Claude models declined what a tool returned. Write a new message to go on.",
  noKey: (provider: string) =>
    `svapna has no ${provider} key. Add one to go on.`,
  noKeyAtAll: "svapna has no API key. Add one to go on.",
  badKey: (provider: ProviderId) =>
    `${MAKER[provider]} rejected your ${NAME[provider]} key. Replace it to go on.`,
  saved: "The key is saved.",
  write: "Write a new message",
  switch: "Switch model",
  switchGemini: "Switch to Gemini",
  addKey: "Add a key",
  replaceKey: "Replace key",
  continue: "Continue",
  tryAgain: "Try again",
  changeLimit: "Change daily limit",
};

const THEN: Record<ModelJob, (provider: string) => string> = {
  autoChecks: (p) => `Once it is saved, Auto mode's checks move to ${p}.`,
  endCheck: (p) => `Once it is saved, the check at a task's end moves to ${p}.`,
  dreams: (p) => `Once it is saved, svapna asks you about dreams on ${p}.`,
};

const JOB_IN_LIST: Record<ModelJob, string> = {
  autoChecks: "Auto mode's checks",
  endCheck: "the check at a task's end",
  dreams: "dreams",
};

function listed(names: readonly string[]): string {
  const last = names.at(-1) ?? "";
  return names.length < 2
    ? last
    : `${names.slice(0, -1).join(", ")} and ${last}`;
}

export const KEYS_COPY = {
  title: (provider: ProviderId) => `${NAME[provider]} API key`,
  titleAny: "Your API key",
  which:
    "svapna works with a key from Google or from Anthropic. One is enough.",
  choice: {
    gemini: "Gemini, from Google",
    claude: "Claude, from Anthropic",
  } satisfies Record<ProviderId, string>,
  needs: (provider: ProviderId) =>
    `svapna needs a ${NAME[provider]} API key. It is kept in Windows Credential Manager.`,
  kept: "The key is kept in Windows Credential Manager.",
  replaces:
    "The new key replaces the stored one. It is kept in Windows Credential Manager.",
  thenChat: (model: string) => `Once it is saved, this chat moves to ${model}.`,
  thenJob: (job: ModelJob, provider: ProviderId) => THEN[job](NAME[provider]),
  thenDreams: (provider: ProviderId) =>
    `Once it is saved, dreams move to ${NAME[provider]}.`,
  get: (provider: ProviderId) => `Get a ${NAME[provider]} key`,
  url: {
    gemini: "https://aistudio.google.com/apikey",
    claude: "https://platform.claude.com/keys/api-keys",
  } satisfies Record<ProviderId, string>,
  save: "Save key",
  notNow: "Not now",
  empty: "Paste your key first.",
  looksClaude: "That looks like a Claude key. Save it as your Claude key?",
  saveClaude: "Save as Claude key",
  replaceClaude: "Replace my Claude key",
  notClaude: "That isn't a Claude API key. It starts with sk-ant-.",
  notApi: "That is an admin key or a login token. svapna needs an API key.",
  notStored: "The key couldn't be saved. Paste it again.",
  savedClaude: "Your Claude key is saved. A Gemini key is still needed.",
  list: "API keys",
  stored: "A key is stored.",
  none: "No key.",
  add: "Add a key",
  replace: "Replace",
  remove: "Remove",
  close: "Close",
  ask: (provider: ProviderId) =>
    `Remove your ${NAME[provider]} key? Chats on ${NAME[provider]} will stop until you add a key.`,
  askJobs: (provider: ProviderId, jobs: readonly ModelJob[]) =>
    `So will what else uses ${NAME[provider]}: ${listed(jobs.map((job) => JOB_IN_LIST[job]))}.`,
  yes: "Remove key",
  no: "Cancel",
  notRemoved: "The key couldn't be removed.",
};
