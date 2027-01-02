// Every sentence about MCP servers and their tools, once (V2.6 MCP5); {x} is filled in.
export const SERVER_COPY = {
  // The way in, on a project's settings page.
  "in.title": "MCP servers",
  "in.help":
    "Programs and services whose tools the agent can use in this project.",
  "in.count": "{n} added.",
  "in.open": "Open MCP servers",
  // The MCP servers page.
  "page.title": "MCP servers for {project}",
  "page.titleShort": "MCP servers · {project}",
  "page.lead":
    "Programs on this PC and services on the web whose tools the agent can use. svapna asks before each call, until you allow a tool and remember it.",
  "page.none": "This project has no MCP servers yet.",
  "page.add": "Add an MCP server",
  "page.count": "{n} MCP servers.",
  "page.countOne": "1 MCP server.",
  "page.bad": "{n} have a problem.",
  "page.badOne": "1 has a problem.",
  "page.signIn": "{n} need a sign-in.",
  "page.signInOne": "1 needs a sign-in.",
  "page.on": "On",
  "page.edit": "Edit",
  "page.service": "Service",
  "page.program": "Program",
  "page.allProjects": "All projects",
  "page.showMore": "Show more",
  "page.andMore": "And {n} more.",
  // How a server is doing.
  "state.tools": "{n} tools, read {when}.",
  "state.toolsOne": "1 tool, read {when}.",
  "state.leftOut": "{n} more can't be used.",
  "state.off": "Off. Its key is kept.",
  "state.offNoKey": "Off.",
  "state.never":
    "Not used yet. svapna reads its tools when a chat first starts it.",
  "state.unread": "svapna hasn't read its tools yet.",
  "state.held":
    "It is part of the change above, so you can edit it once you have decided.",
  "state.heldOff":
    "It is part of the change above, so you can edit it or turn it on once you have decided.",
  "state.reading": "Reading its tools…",
  "state.older": "svapna still has the {n} tools it read {when}.",
  "state.olderOne": "svapna still has the 1 tool it read {when}.",
  "state.enterKeyAgain":
    "The saved key of {server} can't be used. Press Edit and enter the key again.",
  "state.tryAgain": "Try again",
  // The sign-in in the browser, on a server's row (V2.6 MCP6).
  "sign.needed": "{server} needs you to sign in.",
  "sign.orKey": "If you have a key for it, press Edit and enter that instead.",
  "sign.in": "Sign in",
  "sign.finding": "Asking {server} where to sign in…",
  "sign.waiting": "Waiting for you in the browser, at {host}.",
  "sign.openAgain": "Open again",
  "sign.copyLink": "Copy link",
  "sign.cancel": "Cancel",
  "sign.finishing": "Finishing the sign-in…",
  "sign.again": "The sign-in at {server} has run out.",
  "sign.againAsks":
    "After you sign in, svapna asks again about the tools you allowed on it.",
  "sign.inAgain": "Sign in again",
  "sign.more": "A call needed more than this sign-in covers: {rights}.",
  "sign.unavailable":
    "svapna can't read the sign-in from Windows Credential Manager right now. It tries again at the next use.",
  "sign.off": "Off. Its sign-in is kept.",
  // The sign-in in a server's details.
  "sign.title": "Sign-in",
  "sign.done": "Signed in at {host} on {date}.",
  "sign.kept": "It is kept in Windows Credential Manager.",
  "sign.renews": "svapna renews it by itself.",
  "sign.runsOut":
    "The service lets it run out after a while, and then you sign in again.",
  "sign.rights": "What {server} says it covers:",
  "sign.out": "Sign out",
  "sign.outAsk":
    "Sign out of {server}? Chats can't use its tools until you sign in again, and then svapna asks again about the tools you allowed on it. If a chat is calling it now, svapna stops waiting, but the call may already have run.",
  // What to do about a problem, after the daemon's sentence.
  "fix.notInstalled": "Install the program, or correct the command.",
  "fix.startFailed": "Check the command and its arguments.",
  "fix.unsafeArgument":
    "Enter the program itself instead of the batch file, or a path without “%”.",
  "fix.endedByItself": "The next call starts it again.",
  "fix.wrongKey": "Press Edit and enter the key again.",
  "fix.movedTo": "It sends svapna to:",
  "fix.notReached": "Check the URL and your internet connection.",
  "fix.connectionBroke": "Check your internet connection.",
  "fix.notProved":
    "Check the URL. If it is right, only the service can repair this.",
  "fix.serverError": "Only the service can repair this.",
  "fix.notAToolServer":
    "Check the URL in the service's docs. It often ends in “/mcp”.",
  "fix.tooOld": "Look for a newer version of this server.",
  "fix.tooLarge": "svapna can't use this server until it sends less.",
  "fix.listTooLong": "svapna can't use this server until its list is shorter.",
  "fix.placeholder":
    "{server} can't be used yet. Press Edit and replace the placeholder in {field}.",
  // A server's details.
  "more.address": "URL",
  "more.command": "Command",
  "more.args": "Arguments",
  "more.env": "Environment variables",
  "more.headers": "Headers",
  "more.keyAgain": "It has to be entered again. Press Edit.",
  "more.key": "Key",
  "more.keySaved": "Saved. It is sent in the header {header}.",
  "more.pathHidden":
    "Everything after the host is saved. svapna never shows it.",
  "more.noKey": "None",
  "more.where": "Shows in",
  "more.only": "Only {project}",
  "more.all": "All projects",
  "more.added": "Added",
  "more.id": "Id",
  "more.idHelp": "You need the id to write a rule for this server by hand.",
  "more.hidden": "[hidden]",
  "more.tools": "Tools",
  "more.refresh": "Refresh",
  "more.theirs": "These are {server}'s own words. svapna hasn't checked them.",
  "more.programTools":
    "svapna reads this list each time a chat starts the program.",
  "more.delete": "Delete this server",
  // Delete a server.
  "del.text":
    "Delete {server}? Its saved key or sign-in, its secret values and every tool you allowed on it go too. If a chat is calling it now, svapna stops waiting, but the call may already have run. Rules of yours that block it or always ask stay in the rules file, but they won't hold for a server you add later.",
  "del.yes": "Delete",
  "del.failed": "svapna couldn't do that. Try again.",
  "del.cancel": "Cancel",
  // The list was changed outside svapna.
  "held.title": "The list of MCP servers was changed outside svapna",
  "held.lead":
    "Nothing below counts yet. Until you decide, svapna uses the servers as you last left them.",
  "held.added": "Added",
  "held.removed": "Removed",
  "held.changed": "Changed",
  "held.wasOn": "Switch",
  "held.on": "On",
  "held.off": "Off",
  "held.name": "Name",
  "held.where": "Shows in",
  "held.then": "Before",
  "held.now": "In the file now",
  "held.keyGoes":
    "If you accept, svapna deletes the key saved for this server.",
  "held.runs":
    "If you accept, chats can start this program. It can read and change any file you can, without asking svapna.",
  "held.unknownProject": "A project svapna doesn't know",
  "held.hiddenPart": "A saved value that svapna never shows was changed.",
  "held.onlyForm": "Only comments, the order or the form changed.",
  "held.again":
    "The list changed again while this was open. Below is what it holds now.",
  "held.formOpen":
    "The form you were filling in is still open. Back takes you there, with everything you entered.",
  "held.missing":
    "The file with the list is gone, so the change removes every server, in all projects.",
  "held.keysGo":
    "If you accept, svapna deletes the keys saved for these servers.",
  "held.wait": "You can't add, edit or turn on a server until you decide.",
  "held.back": "Put it back",
  "held.backHelp":
    "“Put it back” writes your last list over the file. Changes made in the file by hand are lost.",
  "held.backMissing": "“Put it back” writes your last list to a new file.",
  "held.end": "Go to the end of the change",
  "held.accept": "Accept the change",
  "held.acceptAbove": "Accept only what you or a program you trust changed.",
  "held.line":
    "The list of MCP servers was changed outside svapna. svapna doesn't use the change until you accept it.",
  "held.lineShort": "MCP servers changed outside svapna.",
  "held.lineCard": "MCP servers changed",
  "held.see": "See the change",
  "bad.title": "svapna can't read the list of MCP servers",
  "bad.text":
    "Until this is repaired, the agent can't use any MCP server. Your keys are safe.",
  "bad.file": "File:",
  "bad.again": "If you correct the file by hand, press “Try again” afterwards.",
  "bad.cannotOpen":
    "Another program has the file open, or Windows doesn't let svapna read it. Close that program, then press “Try again”.",
  "bad.empty": "The file is empty.",
  "bad.notToml": "The file isn't valid TOML.",
  "bad.otherVersion": "The file was written for another version of svapna.",
  "bad.badEntry":
    "One server in the file breaks a rule, such as two servers with one name.",
  "bad.tooLarge": "The file is over 1 MB or has over 100 servers.",
  "bad.line":
    "svapna can't read the list of MCP servers, so the agent can't use any.",
  "bad.lineCard": "MCP servers can't be read",
  "bad.keysLeft":
    "{n} deleted keys are still in Windows Credential Manager, because Windows didn't let svapna remove them. svapna tries again at its next start.",
  "bad.keysLeftOne":
    "1 deleted key is still in Windows Credential Manager, because Windows didn't let svapna remove it. svapna tries again at its next start.",
  // Old beside new.
  "chg.skip": "{n} characters are the same",

  // The form.
  "form.add": "Add an MCP server",
  "form.edit": "Edit {server}",
  "form.pasteTitle": "Paste to fill in the form",
  "form.pasteHelp":
    "Most MCP servers show a block of JSON in their docs, with “mcpServers”, and in it “command”, “args” and “env”, or “url” and “headers”. Nothing is saved until you press Save.",
  "form.paste": "JSON from the server's docs",
  "form.fill": "Fill in the form",
  "form.filled": "The form is filled in from the JSON. Nothing is saved yet.",
  "form.pick": "The JSON has {n} servers. Pick the one to add now.",
  "form.pickHelp":
    "That fills in the form at once. To add another one later, paste the JSON again.",
  "form.leftEmpty":
    "Left empty, because the JSON has only a placeholder there: {fields}.",
  "form.toFill": "Still a placeholder, so replace it: {fields}.",
  "form.folder":
    "“{from}” is filled in as “{to}”, because the program starts in the project's folder, in the chat's own copy.",
  "form.sse":
    "The JSON has the type “sse”, the old form of MCP with two addresses. svapna speaks the newer HTTP form, so this may not connect.",
  "form.unused": "Not used by svapna: {fields}.",
  "form.pasteAgain": "Paste other JSON",
  "form.kind": "What is it?",
  "form.program": "A program on this PC (stdio)",
  "form.service": "A service with a URL (HTTP)",
  "form.name": "Name",
  "form.nameHelp": "The agent and the cards call it by this name.",
  "form.command": "Command",
  "form.commandHelp": "A program's name, such as npx, or its full path.",
  "form.args": "Arguments",
  "form.argsHelp":
    "One in each box, in this order. Without the Secret tick, svapna stores the text and shows it in plain.",
  "form.argIn": "argument {n}",
  "form.arg": "Argument {n}",
  "form.addArg": "Add an argument",
  "form.env": "Environment variables",
  "form.envHelp":
    "With the Secret tick, a value goes to Windows Credential Manager and is never shown again. Without it, svapna stores the value and shows it in plain.",
  "form.envName": "Name",
  "form.envValue": "Value",
  "form.addEnv": "Add a variable",
  "form.secret": "Secret",
  "form.remove": "Remove",
  "form.address": "URL",
  "form.addressHelp":
    "svapna always hides what comes after a “?”. The rest is stored and shown in plain, unless you tick this.",
  "form.addressSecret": "Secret: hide everything after the host",
  "form.key": "Key",
  "form.keyHelp":
    "It goes to Windows Credential Manager and is never shown again. Leave this empty if the service needs no key or has you sign in through the browser.",
  "form.signedIn":
    "You are signed in at {host}. Entering a key here or changing the URL signs you out.",
  "form.more": "More options",
  "form.keySent": "svapna sends the key as {example}.",
  "form.header": "Header the key is sent in",
  "form.headerHelp":
    "Change this only if the service's docs name another header.",
  "form.headerAs": "{header}: Bearer [your key]",
  "form.headerPlain": "{header}: [your key]",
  "form.headers": "Headers",
  "form.headersHelp": "Some services need more than the key.",
  "form.addHeader": "Add a header",
  "form.headersSentOne": "svapna sends 1 more header.",
  "form.headersSent": "svapna sends {n} more headers.",
  "form.where": "Where the agent can use it",
  "form.all": "In all projects",
  "form.allHelp": "Without the tick, only {project} has it.",
  // What svapna can't protect from, below "What is it?" on the form and on the card.
  "risk.title": "What svapna can't protect you from",
  "risk.program":
    "This program can read and change any file you can, without asking svapna.",
  "risk.env":
    "It gets the same environment variables as the agent's commands, such as GITHUB_TOKEN.",
  "risk.files":
    "When a program's own files load other files, svapna doesn't notice changes to those before it starts the program.",
  "risk.docker":
    "svapna ends the program after use, but not a container it left running in the background with “-d”.",
  "risk.service":
    "What the agent sends to this service leaves this PC, and svapna can't undo what its tools change there.",
  "risk.local":
    "This service runs on this PC. It may read and change files here without asking svapna.",
  // Editing a server.
  "form.linesPasted": "{n} lines pasted. svapna never shows them.",
  "edit.saved": "Saved. svapna never shows it.",
  "edit.newKey": "Enter another key",
  "edit.newValue": "Enter another value",
  "edit.rest": "The part from “?” on is saved. svapna never shows it.",
  "edit.replaces":
    "What you typed from “?” on replaces the saved part when you save.",
  "edit.replacesPath":
    "What you typed after the host replaces the saved part when you save.",
  "edit.restGone":
    "The saved part from “?” on doesn't move to a new address. Add it above if it is still needed.",
  "edit.restGonePath":
    "The saved part after the host doesn't move to a new address. Add it above if it is still needed.",
  "edit.restAgain":
    "svapna can't keep the saved part of the URL here. Add it above if it is still needed.",
  "edit.removeRest": "Remove that part",
  "edit.removeKey": "Remove the key",
  "edit.pauses":
    "After a change here, svapna asks again before every tool you allowed on this server, until you allow and remember it again.",
  "edit.host":
    "The address leads somewhere else now, so enter the key again. svapna never sends a saved key to a new address.",
  "edit.untick":
    "Enter this again. svapna doesn't turn a saved secret into plain text.",
  // Save, and why it can't.
  "save.save": "Save",
  "save.cancel": "Cancel",
  "save.fix": "Nothing is saved yet. Correct the {n} fields marked above.",
  "save.fixOne": "Nothing is saved yet. Correct the field marked above.",
  "save.held":
    "The list was changed outside svapna. Decide about that change first. What you entered stays here.",
  "save.unreadable":
    "svapna can't read the list now, so nothing was saved. What you entered stays here.",
  "save.moved":
    "This server was changed somewhere else since you opened it. Reload to see it. What you entered here is lost then.",
  "save.reload": "Reload",
  "save.gone":
    "This server was deleted somewhere else, so there is nothing to change.",
  "save.keyNotStored":
    "Windows Credential Manager didn't take the key, so nothing was saved. Try again.",
  "save.keyUnavailable":
    "svapna can't read Windows Credential Manager now, so nothing was saved. Try again.",
  "save.servers": "The list is full. svapna takes 100 MCP servers.",
  "save.tooMuch":
    "This server holds too much. Shorten its arguments, variables or headers.",
  "save.full":
    "The file with the list would get too large, so nothing was saved.",
  "save.values":
    "The secret values of one server may have 65,536 characters together.",
  "save.offline": "svapna is reconnecting. What you entered stays here.",
  "leave.text": "Leave without saving? What you entered here is lost.",
  "leave.stay": "Stay",
  "leave.leave": "Leave",
  // A field svapna can't take.
  "err.name": "Give the server a name.",
  "err.address": "Enter the URL.",
  "err.command": "Enter the command.",
  "err.secret": "Enter a value, or remove this one.",
  "err.envName": "Give this variable a name.",
  "err.headerName": "Give this header a name.",
  "err.tooLong": "This is too long. The limit is {n} characters.",
  "err.tooMany": "svapna takes at most 100 here.",
  "err.badCharacter": "This holds a character svapna doesn't take: {char}.",
  "err.nameTaken": "Another MCP server already has this name.",
  "err.mixed":
    "This name mixes Latin letters with others that look like them: {chars}.",
  "err.mixedYes": "Use this name anyway",
  "err.notAnAddress": "This isn't a web address.",
  "err.badScheme": "The URL has to start with “https://”.",
  "err.needsHttps":
    "Use “https://”. Only a server on this PC may go without it.",
  "err.login": "Take the user name and the password out of the URL.",
  "err.fragment": "Take out the part from “#” on.",
  "err.header": "svapna sets this header itself, so you can't use it here.",
  "err.path":
    "Enter a program's name, such as npx, or a full path, such as C:\\Tools\\server.exe.",
  "err.twice": "This name is there twice.",
  "err.headerTwice":
    "This header is there twice. The one the key is sent in counts too.",
  "err.badCharacterAny": "This holds a character svapna doesn't take.",
  "err.other": "svapna can't take this.",
  "err.again": "Enter this again. The saved value can't be used here.",

  // The card before a call.
  "card.showAll": "Show all",
  "card.showLess": "Show less",
  "card.head": "{tool} on {server}",
  "card.service": "This is a service, so what the call sends leaves this PC.",
  "card.sent": "What the call sends:",
  "card.nothing": "The call sends no input.",
  "card.cut": "… {rest} of {n} characters are hidden.",
  "card.cutList": "… {rest} of {n} entries are hidden.",
  "card.cutLines": "… {rest} of {n} lines are hidden.",
  "card.cutPlace": "… {rest} more characters",
  "card.more": "More below",
  "card.odd":
    "The hidden part holds {n} characters you couldn't see or could mistake for others.",
  "card.oddOne":
    "The hidden part holds 1 character you couldn't see or could mistake for another.",
  "card.moreInputs": "{n} more inputs are hidden.",
  "card.moreInputsOne": "1 more input is hidden.",
  "card.whole": "All {n} characters:",
  "card.theirs": "{server} says this about the tool. svapna hasn't checked it.",
  "card.title": "Title:",
  "card.does": "Description:",
  "card.reads": "Only reads:",
  "card.yes": "yes",
  "card.no": "no",
  "card.notSaid": "not said",
  "card.covers":
    "Allow and remember covers this tool on this server in {project}, with any input.",

  // Why a card asks, or has only two answers.
  "why.auto":
    "In Auto, svapna asks before every call to an MCP tool, also for a tool you allowed.",
  "why.plan":
    "In Plan, svapna asks before every call to an MCP tool, also for a tool you allowed.",
  "why.readOnly":
    "In a read-only chat, svapna asks before every call to an MCP tool, also for a tool you allowed.",
  "why.always": "A rule of yours makes svapna ask each time.",
  "why.paths":
    "The input mentions a secret file or svapna's own folder, so svapna asks each time:",
  "why.rulesHeld":
    "The permission rules were changed outside svapna. Until you press “Acknowledge” in the notice about that change, svapna asks each time and can't remember an answer.",
  "why.rulesBad":
    "svapna can't read the permission rules, so it asks each time and can't remember an answer.",
  "why.mayHaveRun":
    "An earlier call of this tool may have run, and svapna doesn't know how it ended. Check that before you allow another.",
  "why.askOnce":
    "You allowed this tool before. If you allow this call, svapna goes by that again.",

  // What changed since you allowed a tool.
  "chg.tool":
    "You allowed this tool before. {server} changed it since then, so svapna asks again.",
  "chg.server":
    "You allowed this tool before. The settings of {server} were changed since then, so svapna asks again.",
  "chg.both":
    "You allowed this tool before. The settings of {server} and the tool itself were changed since then, so svapna asks again.",
  "chg.record":
    "A rule allows this tool, but svapna has no record that you allowed it on a card, so svapna asks.",
  "chg.same":
    "The tool changed in a part that isn't shown here, such as the end of a very long text.",
  "chg.theirs":
    "{server}'s own words, old and new. svapna hasn't checked them.",
  "chg.then": "When you allowed it",
  "chg.now": "Now",
  "chg.titleOf": "Title",
  "chg.description": "Description",
  "chg.reads": "Only reads",
  "chg.newInput": "New input {name}",
  "chg.goneInput": "Removed input {name}",
  "chg.changedInput": "Changed input {name}",
  "chg.none": "Not there",
  "chg.moreInputs": "{n} more inputs changed.",
  "chg.moreInputsOne": "1 more input changed.",

  // The card before a program starts.
  "start.head": "Start {server}?",
  "start.why":
    "This chat changed files that the command names, so svapna asks before it starts the program:",
  "start.new": "New file",
  "start.notShown":
    "svapna doesn't show this file here, because it may hold secrets.",
  "start.cut": "The file goes on, but svapna shows no more of it here.",
  "start.risk": "svapna doesn't notice changes to other files that these load.",
  "start.covers":
    "Allow in this chat lets this server start without asking until one of these files changes again. Calls of its tools still ask as usual.",
  "start.yes": "Allow in this chat",

  // Lines in the chat.
  "line.failedAlone": "Failed: {name}",
  "line.doneAlone": "Done: {name}",
  "line.waiting": "Waiting for your answer: {tool} on {server}",
  "line.starting":
    "Starting {server} for the first time. It may be downloading, which can take up to 3 minutes.",
  "line.startingAgain": "Starting {server}…",
  "line.running": "Calling {tool} on {server}…",
  "line.done": "Called {tool} on {server}",
  "line.pictureOne": "1 picture left out",
  "line.picture": "{n} pictures left out",
  "line.soundOne": "1 sound left out",
  "line.sound": "{n} sounds left out",
  "line.fileOne": "1 file left out",
  "line.file": "{n} files left out",
  "line.cut": "long answer, the agent got the first 4,000 characters",
  "line.lost": "the answer was over 1 MB, and the rest is lost",
  "line.failed": "Failed: {tool} on {server}",
  "line.denied": "You denied {tool} on {server}",
  "line.blocked": "Blocked by a rule of yours: {tool} on {server}",
  "line.stopped": "May have run: {tool} on {server}. You stopped it.",
  "line.broke": "May have run: {tool} on {server}. The call broke off.",
  "line.restart": "May have run: {tool} on {server}. svapna restarted.",
  "line.notSent": "Not sent: {tool} on {server}",
  "line.needsSignIn": "Not sent: {tool} on {server}. It needs a sign-in.",
  "line.needsMore":
    "Not done: {tool} on {server}. The sign-in doesn't cover it.",
  "line.signInAgain": "Not sent: {tool} on {server}. Its sign-in has run out.",
  "line.notPermitted": "Not done: {tool} on {server}. The server refused it.",
  "line.lookupSignIn": "{server} needs a sign-in",
  "line.lookupSignIns": "{n} servers need a sign-in",
  "line.notStarted": "You didn't let {server} start",
  "line.lookup": "Looked for an MCP tool: {query}",
  "line.lookupAll": "Looked for MCP tools",
  "line.search": "Searched the rest of a long answer: {query}",
  "line.read": "Read more of a long answer",
  "line.sent": "Sent:",
  "line.wouldSend": "It would have sent:",
  "line.answer": "{server} answered. These are its own words:",
  "line.nothing": "{server} sent an empty answer.",
  "line.wrote": "{server} wrote this:",
  "line.misfit":
    "svapna's check against {server}'s description found this, partly in {server}'s words:",
  "line.rule": "It ran without a card, because you allowed this tool before.",
  "line.look":
    "svapna doesn't know how this call ended. Look on {server} before you try it again.",
  "line.notSentWhy":
    "The tool, its server or the connection changed while the card waited, so svapna sent nothing.",

  // After an answer, folded.
  "fold.remembered": "Allowed and remembered: {tool} on {server}",
  "fold.start": "Allowed in this chat: {server} may start",

  // The Discard card.
  "disc.many":
    "The task also made {n} calls to MCP tools, reads included. Discard doesn't undo those.",
  "disc.one":
    "The task also made 1 call to an MCP tool. Discard doesn't undo it.",

  // MCP tools in the rules list.
  "rules.title": "MCP tools",
  "rules.help":
    "“Allow” comes only from your answer on a card. Rules that deny or ask are written by hand in the rules file.",
  "rules.tool": "Tool",
  "rules.rule": "Rule",
  "rules.every": "Every tool",
  "rules.allow": "Allow",
  "rules.deny": "Deny",
  "rules.ask": "Ask",
  "rules.off": "This server is off.",
  "rules.gone": "A server that isn't in the list",
  "rules.goneHelp":
    "This rule does nothing, because its server isn't in the list.",
  "rules.restsChanged":
    "Paused, because the server was changed. The next call asks.",
  "rules.restsRecord":
    "Paused, because svapna has no record that you allowed it on a card. The next call asks.",
  "rules.unknown":
    "This tool wasn't in the last list svapna read from {server}. Check the name in the rules file.",

  // The notice in a read-only chat.
  "ro.services":
    "Read-only holds for this folder only. An MCP server with a URL can still change things where it runs, so svapna asks before each call. MCP servers that are programs don't start here.",
  "ro.short": "Read-only, except services",
} as const;

export type ServerKey = keyof typeof SERVER_COPY;
export type Filling = Readonly<Record<string, string | number>>;

// A sentence with its gaps filled.
export function serverText(key: ServerKey, filling: Filling = {}): string {
  return SERVER_COPY[key].replace(/\{(\w+)\}/g, (gap, name: string) =>
    String(filling[name] ?? gap),
  );
}

type Counted = {
  [K in ServerKey]: `${K}One` extends ServerKey ? K : never;
}[ServerKey];

// The sentence for a number, with its own words for one.
export function countText(
  key: Counted,
  n: number,
  filling: Filling = {},
): string {
  return serverText(n === 1 ? `${key}One` : key, { n, ...filling });
}

// D6: what the Discard question adds when the task called MCP tools.
export const sentCallsText = (n: number): string =>
  n === 1
    ? SERVER_COPY["disc.one"]
    : serverText("disc.many", { n: n.toLocaleString() });
