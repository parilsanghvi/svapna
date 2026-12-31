// The words of the C5 pictures as approved (31 Dec 2026), apart from the app: a changed word fails a case here.
export const WORDS = {
  "menu.choose": "Choose a model",
  "menu.chat": "This chat",
  "menu.gemini": "Gemini Helium",
  "menu.opus": "Claude Opus 5.6",
  "menu.sonnet": "Claude Sonnet 5.6",
  "menu.needsKey": "needs a key",
  "menu.next": "The next step uses the new model.",
  "menu.all": "All of svapna",
  "menu.checks": "Auto mode's checks",
  "menu.end": "Check at a task's end",
  "menu.dreams": "Dreams",
  "menu.same": "Same provider as the chat",
  "menu.sameNow": "Same provider as the chat, now {model}",
  "menu.checksGemini": "Gemini Decision 2 and Helium",
  "menu.pickGemini": "Gemini",
  "menu.pickClaude": "Claude",
  "menu.sameAsks":
    "Same provider as the chat. Claude can't do this job yet, so Auto asks you.",
  "menu.sameSkips":
    "Same provider as the chat. Claude can't do this job yet, so this check is left out.",
  "menu.dreamsRead":
    "Dreams read all chats of all projects, whichever model held them.",
  "menu.notYet": "Claude can't do this job yet.",
  "menu.dreamsOff": "Off",
  "menu.back": "Back to all models",
  "fail.chat": "The model couldn't be changed. This chat stays on {model}.",
  "fail.newChats":
    "New chats keep the model they had, because config.toml couldn't be written.",
  "fail.job": "That couldn't be saved, so nothing changed.",
  "fail.offline":
    "The connection dropped before svapna confirmed the new model. Check it once svapna is connected again.",
  "key.titleClaude": "Claude API key",
  "key.titleGemini": "Gemini API key",
  "key.titleAny": "Your API key",
  "key.which":
    "svapna works with a key from Google or from Anthropic. One is enough.",
  "key.google": "Gemini, from Google",
  "key.anthropic": "Claude, from Anthropic",
  "key.needs":
    "svapna needs a {provider} API key. It is kept in Windows Credential Manager.",
  "key.kept": "The key is kept in Windows Credential Manager.",
  "key.then": "Once it is saved, this chat moves to {model}.",
  "key.thenChecks": "Once it is saved, Auto mode's checks move to {provider}.",
  "key.thenEnd":
    "Once it is saved, the check at a task's end moves to {provider}.",
  "key.thenDreams":
    "Once it is saved, svapna asks you about dreams on {provider}.",
  "key.thenDreamsYes": "Once it is saved, dreams move to {provider}.",
  "key.replaces":
    "The new key replaces the stored one. It is kept in Windows Credential Manager.",
  "key.savedClaude": "Your Claude key is saved. A Gemini key is still needed.",
  "key.saved": "The key is saved.",
  "key.get": "Get a {provider} key",
  "key.save": "Save key",
  "key.notNow": "Not now",
  "key.looksClaude":
    "That looks like a Claude key. Save it as your Claude key?",
  "key.saveClaude": "Save as Claude key",
  "key.replaceClaude": "Replace my Claude key",
  "key.notClaude": "That isn't a Claude API key. It starts with sk-ant-.",
  "key.notApi":
    "That is an admin key or a login token. svapna needs an API key.",
  "key.notStored": "The key couldn't be saved. Paste it again.",
  "keys.title": "API keys",
  "keys.stored": "A key is stored.",
  "keys.none": "No key.",
  "keys.replace": "Replace",
  "keys.remove": "Remove",
  "keys.add": "Add a key",
  "keys.close": "Close",
  "keys.ask":
    "Remove your {provider} key? Chats on {provider} will stop until you add a key.",
  "keys.askJobs": "So will what else uses {provider}: {jobs}.",
  "keys.jobChecks": "Auto mode's checks",
  "keys.jobEnd": "the check at a task's end",
  "keys.jobDreams": "dreams",
  "keys.yes": "Remove key",
  "keys.no": "Cancel",
  "chat.now": "Now on {model}.",
  "chat.moved": "Claude was busy",
  "chat.wait": "Claude is busy, retrying in {n} s",
  "chat.more": "Show more",
  "chat.less": "Show less",
  "chat.declined": "Claude declined this request: {why}",
  "chat.declinedPlain": "Claude declined this request.",
  "chat.write": "Write a new message",
  "chat.switch": "Switch model",
  "chat.switchGemini": "Switch to Gemini",
  "chat.continue": "Continue",
  "chat.onlyGemini":
    "Claude won't get this message again. Write a new one, or switch to Gemini.",
  "chat.onlyNew":
    "Claude won't get this message again. Write a new one to go on.",
  "chat.bothDeclined":
    "Both Claude models declined what a tool returned. Write a new message, or switch to Gemini.",
  "chat.bothDeclinedOnly":
    "Both Claude models declined what a tool returned. Write a new message to go on.",
  "chat.half": "Not finished.",
  "chat.noKey": "svapna has no {provider} key. Add one to go on.",
  "chat.noKeyAtAll": "svapna has no API key. Add one to go on.",
  "chat.badKey": "{who} rejected your {provider} key. Replace it to go on.",
  "chat.addKey": "Add a key",
  "chat.replaceKey": "Replace key",
  "chat.checkOff":
    "Claude can't check commands yet, so Auto asks you about each command that svapna's own rules don't settle.",
  "chat.checkUnmeasured":
    "svapna hasn't tested {model} for this, so Auto asks you about each command that its own rules don't settle.",
  "chat.askDeclined":
    "Claude declined a message of this task that the check would have to read, so svapna asks.",
  "chat.endNotReady":
    "The check at the end didn't run: Claude can't do this job yet.",
  "use.gemini": "Gemini {calls} calls · {in} in ({cached} cached) · {out} out",
  "use.claude":
    "Claude {calls} calls · {in} in ({cached} cached, {written} written) · {out} out",
  "use.claudeOnly":
    "{calls} calls · {in} in ({cached} cached, {written} written) · {out} out",
} as const;

export type WordId = keyof typeof WORDS;

export function c(id: WordId, vars: Record<string, string> = {}): string {
  return WORDS[id].replace(/\{(\w+)\}/g, (_, name: string) => {
    const value = vars[name];
    if (value === undefined) {
      throw new Error(`${id} needs ${name}`);
    }
    return value;
  });
}
