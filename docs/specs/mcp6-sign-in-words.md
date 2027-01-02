# V2.6 MCP6: the words of the browser sign-in

Approved by the owner on 1 Jan 2027 with the pictures. The daemon sends the sentences under "When a sign-in fails" and those marked `daemon.` whole, in `text`; the window only shows them.

## On the MCP servers page

| Key | Words |
| --- | --- |
| `page.signIn` | {n} need a sign-in. |
| `page.signInOne` | 1 needs a sign-in. |
| `sign.needed` | {server} needs you to sign in. |
| `sign.orKey` | If you have a key for it, press Edit and enter that instead. |
| `sign.in` | Sign in |
| `sign.finding` | Asking {server} where to sign in… |
| `sign.waiting` | Waiting for you in the browser, at {host}. |
| `sign.openAgain` | Open again |
| `sign.copyLink` | Copy link |
| `sign.cancel` | Cancel |
| `sign.finishing` | Finishing the sign-in… |
| `sign.again` | The sign-in at {server} has run out. |
| `sign.againAsks` | After you sign in, svapna asks again about the tools you allowed on it. |
| `sign.inAgain` | Sign in again |
| `sign.more` | A call needed more than this sign-in covers: {rights}. |
| `sign.unavailable` | svapna can't read the sign-in from Windows Credential Manager right now. It tries again at the next use. |
| `sign.off` | Off. Its sign-in is kept. |

## In a server's details

| Key | Words |
| --- | --- |
| `sign.title` | Sign-in |
| `sign.done` | Signed in at {host} on {date}. |
| `sign.kept` | It is kept in Windows Credential Manager. |
| `sign.renews` | svapna renews it by itself. |
| `sign.runsOut` | The service lets it run out after a while, and then you sign in again. |
| `sign.rights` | What {server} says it covers: |
| `sign.out` | Sign out |
| `sign.outAsk` | Sign out of {server}? Chats can't use its tools until you sign in again, and then svapna asks again about the tools you allowed on it. If a chat is calling it now, svapna stops waiting, but the call may already have run. |
| `del.text` | Delete {server}? Its saved key or sign-in, its secret values and every tool you allowed on it go too. If a chat is calling it now, svapna stops waiting, but the call may already have run. Rules of yours that block it or always ask stay in the rules file, but they won't hold for a server you add later. |

## In the form

| Key | Words |
| --- | --- |
| `form.keyHelp` | It goes to Windows Credential Manager and is never shown again. Leave this empty if the service needs no key or has you sign in through the browser. |
| `form.signedIn` | You are signed in at {host}. Entering a key here or changing the URL signs you out. |

## When a sign-in fails

| Key | Words |
| --- | --- |
| `daemon.noSignIn` | {server} offers no sign-in in the browser. Press Edit and enter a key. |
| `daemon.noRegistration` | {server} only lets in apps it knows, and svapna isn't one of them. If it can give you a key, press Edit and enter it. |
| `daemon.unsafeSignIn` | svapna stopped the sign-in, because {why}. Only the service can repair this. |
| `why.http` | the sign-in page isn't encrypted |
| `why.pkce` | the service doesn't protect the browser's answer |
| `why.resource` | the service's description names another server |
| `why.issuer` | the answer came from somewhere else than the sign-in page |
| `why.private` | it leads into a private network |
| `daemon.signInServerNotReached` | {host} can't be reached. Check your internet connection. |
| `daemon.signInDenied` | The sign-in was refused or cancelled at {host}. |
| `daemon.asksTooMuch` | {host} refused part of what svapna asked for. Press Sign in once more, and svapna asks for less. |
| `daemon.signInTimedOut` | Nothing came back from the browser within 10 minutes. |
| `daemon.signInFailed` | {host} sent an answer that svapna can't use. |
| `daemon.noPort` | svapna found no free port on this PC for the browser's answer. |
| `daemon.signInNotStored` | svapna couldn't save the sign-in in Windows Credential Manager. |
| `daemon.signInChanged` | The server was changed during the sign-in. |

## In a chat

| Key | Words |
| --- | --- |
| `line.needsSignIn` | Not sent: {tool} on {server}. It needs a sign-in. |
| `line.needsMore` | Not done: {tool} on {server}. The sign-in doesn't cover it. |
| `line.signInAgain` | Not sent: {tool} on {server}. Its sign-in has run out. |
| `line.notPermitted` | Not done: {tool} on {server}. The server refused it. |
| `line.lookupSignIn` | {server} needs a sign-in |
| `line.lookupSignIns` | {n} servers need a sign-in |
| `daemon.needsSignIn` | {server} needs a sign-in in the browser first. It starts on svapna's MCP servers page. |
| `daemon.signInAgain` | The sign-in at {server} has run out. A new one starts on svapna's MCP servers page. |
| `daemon.notPermitted` | {server} refused this. The signed-in account may not be allowed to do it. |
| `daemon.signInNotReached` | The sign-in at {server} couldn't be renewed, because its sign-in server didn't answer as it should. |
| `daemon.needsMoreRights` | {server} refused this, because the sign-in doesn't cover it. A new sign-in on svapna's MCP servers page can add what is missing. |

## In the browser, after the sign-in

| Key | Words |
| --- | --- |
| `web.title` | svapna |
| `web.text` | You can close this tab and go back to svapna. |
