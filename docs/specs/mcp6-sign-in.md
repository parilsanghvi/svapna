# V2.6 MCP6: browser sign-in for MCP servers

1 Jan 2027. Built from the plan the owner approved on 1 Jan ("Yes to all"): svapna registers itself with each service; an app that the user registered comes later; a call goes out once more after a 401 and a renewal; no extra question when a service signs in at another host. Also decided that day: no longer CI on every run. It builds on MCP1 (list, keys), MCP2 (connections), MCP3, MCP4 (fingerprint) and MCP5 (screens), and follows the MCP standard of 2026-07-28. A line marked **(new)** is an engineering default that the plan doesn't hold; it is open to the owner's veto.

Only services have a sign-in. Programs don't (the standard gives them environment variables).

## 1. Parts

- **W1** A module `signin` in `crates/mcp`: `find` (where to sign in, registering, the link), `wait` (the port and the answer), `keep` (what is kept), `renew` (renewing, signing out), `http` (the client for all of them). The library is `rmcp` with its `auth` feature, which brings `oauth2` 5 and `chrono`. Their newest versions are looked up before use, and their licences and known faults are checked by cargo-deny.
- **W2** From the library: reading the service's and the sign-in server's details, registration, the link with PKCE and `state`, the issuer check, and the exchange of the code. From svapna: the HTTP client under it, keeping, renewing, the `Authorization` header, signing out. The library's own stores stay in memory and end with the sign-in.
- **W3** The library writes codes and tokens to its log lines. They stay out of svapna's log (the filter that drops `rmcp` today, and `oauth2` with it), whatever level is set, and a test proves it at the finest level with a made-up code and token.

## 2. What is kept

- **K1** An entry gains `signIn = { first = "<id>", second = "<id>" }`: two places for the same sign-in, both new with every sign-in by the user. They are ids of kept values (MCP1 K1, K2) with a place of their own, `signIn`, so the steps of MCP1 R6, a held change, a deletion and a crash treat them as they treat a key. They count in the entry's hash and fingerprint (R5). So a new sign-in asks again about remembered tools, and a renewal doesn't.
- **K2** File checks: both there, different, and only for a service; and no `Authorization` header beside them, as the key's or as a further one; neither is the id of another kept value of the entry; else `badEntry`.
- **K3** The value is JSON: version, number, SHA-256 of the whole address the sign-in is for, issuer, the host of the sign-in page, the addresses for tokens and for signing out, the `resource` that was sent, the client's id, its secret, the secret's end and way of sending it if the service gave one, the port, the access token, its end and when to renew it, the renewal token, the rights asked for and granted, and when the user signed in. Nothing else of the service's details. Over 16,384 characters it isn't kept (`signInFailed`). It doesn't count toward the 65,536 of MCP1 C4.
- **K4 Two places in turn.** The first write goes to `first`. Each later one goes to the other place, with the next number, and is read back; then the older one is emptied. A place is emptied of every part it could have (MCP1 K2a), also before it is written. Reading takes both places under the same lock as writing: the whole one with the highest number counts, and an older or broken one that a crash left is emptied then. If either can't be read now, the answer is `keyUnavailable`, since the other may hold a renewal token that is used up; only a newer one in memory (K7) is used all the same, and by U3 that is always the newest. While the list can't be read, nothing is emptied.
- **K5** It is given out only when kind, scheme, host and port fit (MCP1 K4) and the address's hash is that of the accepted entry's whole address, path and "?" part included. One that doesn't fit, as after a change from outside that the user accepted, is emptied; a held change empties nothing. An entry whose places hold nothing whole counts as one without a sign-in.
- **K6** A write happens under the list's lock, and only while the accepted entry still names these places. So a renewal that ends after Sign out leaves nothing behind.
- **K7** If a renewed sign-in can't be written, svapna uses it from memory and writes again at the next use. What is in memory belongs to these two places and goes with them.

## 3. Signing in

- **S1** `toolServers.signIn` is refused for a program, a server that is off, one with an `Authorization` header, and as an edit would be (MCP1 R4: held, unreadable). The reasons are `notAService`, `unknownServer`, `hasKey` and MCP1's.
- **S2 Finding.** svapna connects once as usual, without a sign-in. If that works, the tools are read and nothing else happens, unless a use of this entry ended with a 401 before, or there is a sign-in that has run out or lacks a right: then the attempt goes on, with that challenge if there is one. svapna keeps it in memory until a sign-in, a sign-out or a change of the entry. A 401 gives the challenge. From it, or from the well-known addresses, come the service's details and the sign-in server's. svapna goes on only when: the details were really published (the library's guessed addresses count as none), they name this server as the standard demands (its own address or a parent of it by whole parts of the path, at the same scheme, host and port, without a "?" part), the issuer is the one looked up (a slash after a bare host makes no difference), `S256` is listed, and the service registers apps. All of it within 30 seconds. Of several sign-in servers, the first that publishes its details counts.
- **S2a The older way.** A service without details of its own, such as Atlassian's, works only if its sign-in server's details lie at its own scheme, host and port and name exactly that as the issuer. The `resource` is then the address as entered, without its "?" part; else it is the one the service publishes.
- **S2b** Where a path that the user ticked as secret, or any part of it, would go along in `resource`, it is `noSignIn`. So only the bare host may be named then.
- **S3 Registering** as "svapna", a native app without a secret, with one callback address and the rights to sign in and renew. A registration that is kept for the same issuer is used again if its port is free, else svapna registers anew, with another free port. It also registers anew when the secret has ended, and after an attempt that used the kept one and didn't succeed, a cancelled one too, until the daemon ends, since a service that has forgotten svapna may show that only in the browser.
- **S4 Rights.** What the 401 names, else what the service's own details list, else none. Never the list of the sign-in server; the library would take that, so svapna names the rights itself. When something is asked for and the sign-in server lists `offline_access`, that is added, as the standard allows, since many give no renewal without it. If the service then answers `invalid_scope`, the failure says that another press asks for less, and until the daemon ends svapna leaves out that right and those of S5 for this server. If it had added none of them, it is `signInFailed` with the service's words. **(new)**
- **S5 More rights.** A 403 with `insufficient_scope` keeps the rights it names in memory, for this entry, at most 2,000 characters in all. The next sign-in asks for them together with those asked for and granted before. They go with a new sign-in, a sign-out or a change of the entry. Without a name of a right the 403 is `notPermitted`.
- **S6 The link** is checked like an address of A1, by its text only, since svapna itself never connects there, and is at most 8,192 characters long; a longer one is `signInFailed`. The daemon gives it to the window that pressed, which opens it; the daemon opens nothing. Every window gets it with the state, for "Open again" and "Copy link".
- **S7 Waiting.** One port on `127.0.0.1` and `::1`; if one of them is taken, another port, 10 tries, and then `signInFailed` with a sentence of its own (`daemon.noPort`); without IPv6, `127.0.0.1` alone. The address is `http://localhost:<port>/callback`. The port is taken before registering and kept until the answer. The waiting ends after 10 minutes.
- **S7a One attempt** for each server, from the press to S10. Cancel, a second press, a change or the end of the entry, turning the server off, and the daemon's end stop it wherever it is, also during the exchange. Its port is free before the next attempt looks for one. Once S10 writes, it is done.
- **S8 The answer** is a `GET` of `/callback` with `Host: localhost:<port>` and the `state` svapna sent, which is compared in constant time. Anything else, a field given twice too, gets 404 and changes nothing. One over 64 KB is closed. With the right `state` but neither a code nor an error it is `signInFailed`. At most 8 connections at once, 64 KB and 5 seconds each, since the browser sends along the cookies of everything on `localhost` (approved on 1 Jan 2027; the plan had said 8 KB); a ninth closes the oldest. **(new)** Another program of the same user could take over the port. It would get a code that is worth nothing without the PKCE secret. The browser always gets the same page: "You can close this tab and go back to svapna.", with `no-store`, `no-referrer`, `nosniff` and a policy that loads nothing.
- **S9** Then, in this order: the issuer check of the standard's table, also for an error answer (a sign-in page at another scheme, host or port than the issuer's gives no link at all unless the answers name the issuer, since one service could otherwise have another's code sent to itself: `unsafeSignIn`, "the service doesn't protect the browser's answer"); an error of the service; the exchange, within 30 seconds. If a check fails, nothing of the answer is shown. The token's kind must be `Bearer` in any letter case, and the token printable ASCII without a space and not empty. Without rights in the answer, those asked for count as granted.
- **S10 Keeping it** is one change of the list by MCP1 R6, from the entry as it was when the user pressed. If the entry is another one by then, or the list is held or unreadable, nothing is kept (`signInChanged`); nor if the server is off. The old sign-in works until this change is done, and is then deleted; the service isn't told, since some would end the new one too.
- **S11** After that svapna reads the tools, as after an edit.

## 4. Addresses

- **A1** Every address from the service's or the sign-in server's details, when it is read, when it is used and when it comes back from the key store: `https`, a host, no user name or password, no "#" part. The client connects only to public addresses, which it checks where it connects, not only by name. If the MCP server itself is on this PC (MCP2 S1), loopback is allowed too, also with `http`. Other addresses in a private network are refused.
- **A2** The MCP server itself, its scheme, host and port as the user entered them, may be asked for its details wherever it lies. So a server in a private network works with a public sign-in server.
- **A3** A `GET` follows a redirect to the same scheme, host and port, 3 times at most. A `POST` follows none. Requests to the MCP server itself keep MCP2 S2.
- **A4** 30 seconds and 1 MB for each answer, no pooled connections, the proxy of MCP2 S1. Behind a proxy, which looks up names itself, only what its text shows can be refused: private and local numbers, also as IPv4 inside IPv6, `localhost`, `*.localhost` and `*.local`, with a dot at the end too.
- **A5** Before a press svapna contacts none of these addresses. After a sign-in it contacts two, those it kept for tokens and for signing out. No later answer changes them.

## 5. Using it

- **U1** Each request to the service takes the newest token when it goes out, as `Authorization: Bearer`. It goes only where the key would go (MCP2 S3) and only to requests for this entry. A redirect of MCP2 S2 to another path of the same origin keeps it: whoever sends it has the token already.
- **U2 Renewing** happens when a request is about to go out and less than 30 seconds are left, or less than half the token's life if that is shorter. No timer. Without an end, or with one too far to count, the token counts until a 401. A new token that is over already is used once. A life that is negative or a text makes the answer unusable.
- **U3** One renewal at a time for a server, across all chats, in a task of its own: a Stop ends the waiting, not the renewal, since the service may have used up the old token already. Requests that come meanwhile wait for it. If the time for connecting and reading the list ends meanwhile, that is `signInNotReached`.
- **U4** The request names the renewal token, the client, and the same `resource` as the sign-in. An answer without a new renewal token keeps the old one; without rights, the old rights. It passes the checks of S9 and the length of K3, else it counts as "any other answer".
- **U5** How it can end:

  | The sign-in server | Then |
  | --- | --- |
  | gives a token | it is kept (K4) and used |
  | says `invalid_grant`, `invalid_client` or `unauthorized_client`, with the status 400 or 401 | the tokens are deleted, the registration only for the last two; state `again` |
  | can't be reached, or any other answer | the sign-in stays. A token that hasn't ended is still used, unless a 401 began the renewal; else `signInNotReached`. Each request that waited goes by its own reason: the clock or a 401. An address that no longer passes A1 counts as "any other answer" |

- **U6 A 401** on a request that carried a token: if a newer token is there by now, or a renewal gives one, the same request goes out once more, a call too. This is the only case in which a call is sent twice (MCP2 S4, C1). A second 401 is `signInAgain`, and the tokens stay, so a fault of the service costs no sign-in; the next use tries again. A 401 without a way to renew is `signInAgain` too, and ends the sign-in (U8).
- **U7 A 403** with a sign-in: with `insufficient_scope` it is `needsMoreRights`, else `notPermitted`. Nothing is sent again.
- **U8** Once the sign-in has ended (no token that counts, no way to renew; the value says so), a use fails with `signInAgain` and asks nobody.
- **U9 Blanked out** (MCP2 part 10, MCP3 S3), each by itself: both tokens and the client's secret, the newest ones and those a running connection has used; during a sign-in also the code and the PKCE secret, in whatever the sign-in server says. The value's other parts aren't secret.

## 6. Signing out

- **O1** `toolServers.signOut` is one change of the list: the places go, the registration with them. Its connections end, its saved tools go, and "allow" rules for it rest, since the fingerprint is new. Like Delete it works while a change from outside is held; only an unreadable list refuses it.
- **O2** Then the service is told, if it named an address for that: the renewal token, else the access token, with its kind and the client as in U4, once, 10 seconds, in the background; not if the key store can't be read. A renewal that is going on is waited for, and its newer token is told instead. Whatever comes back, the user is signed out.
- **O3** The same happens when the user deletes the server, enters an `Authorization` header or changes the URL, each in the app. **(new)** Another name, tick or header keeps the sign-in.
- **O4** A change from outside that takes the sign-in away deletes what was kept and tells nobody. Turning a server off keeps everything.

## 7. For the app

| Method | Does |
| --- | --- |
| `toolServers.signIn { projectId, serverId }` | S1 to S6. Answers `{ link?, host? }`, without them when no sign-in was needed or it failed; the state says why |
| `toolServers.cancelSignIn { projectId, serverId }` | S7a; does nothing when there is none |
| `toolServers.signOut { projectId, serverId }` | O1 |

All three are on both allow-lists and refuse a caller inside the agent job before anything is read, as every method of the list does. `signIn` refuses a server with an `Authorization` header with the reason `hasKey`, a program with `notAService`. So does `toolServers.list`, which holds the link. The protocol's version goes up by one.

`ToolServerView.signIn?`:

- `state`: `needed`, `finding`, `waiting`, `finishing` (from the answer to S10), `done`, `again`, `unavailable` (the key store can't be read now). Absent when the server hasn't asked for a sign-in, or has an `Authorization` header.
- `host?` of the sign-in page, in ASCII; `signedInAt?`; `renews`, whether svapna can renew it; `rights?`, those granted, at most 100 of 256 characters.
- `link?` while waiting.
- `needsMore?: [right]` (S5).
- `fault?`, why the last sign-in failed: kind, sentence, the service's words. It goes with the next press, a change of the entry (`signInChanged` with the one after), or the daemon's end. Cancel, a second press, Delete and Off leave none.

`needed` is: no sign-in, and the last reading or call ended with `needsSignIn`. `again` is: a sign-in that U8 calls ended, or a last reading or call with `signInAgain`. Every change of it is told by `toolServers.listRead`.

`OutsideLine.signIn?: [{ serverId, server }]`: the servers that failed with `needsSignIn`, `signInAgain` or `needsMoreRights`, for a call the one, for a lookup all it met. The line says so and has the link "Open MCP servers", which opens the page at the first of them. Such a call is `notSent`, and after a 403 `failed`.

For a call the line also carries `fault?`, the kind when it is one of `needsSignIn`, `signInAgain`, `needsMoreRights` or `notPermitted`, since each has words of its own.

**How it looks:** the [pictures](https://claude.ai/artifact/UhHcN2Y7qSL9mr7Dhn8B3a) and the [words](mcp6-sign-in-words.md) the owner approved on 1 Jan 2027. What they can't show:

- A server that only needs a sign-in has no "problem": the page counts it apart ("1 needs a sign-in."), and its sentence isn't red.
- After a failed sign-in, its sentence takes the place of "needs you to sign in".
- While a sign-in runs, the server still counts as needing one. So does one with `needsMore`. `unavailable` counts as a problem.
- "svapna renews it by itself" shows only with `renews`.
- Names of rights and hosts are outside text (MCP5 B2).
- The window that pressed opens the link once. A window that reconnects or opens later never opens it by itself.
- The focus goes from "Sign in" to "Open again", and back to the row's button when it ends, unless the user has moved it. Each change of the state is read out once.

## 8. Faults

`needsBrowserLogin` becomes `needsSignIn`. New for uses: `signInAgain`, `needsMoreRights`, `notPermitted`, `signInNotReached`. The agent and the chat's line get the same sentence, so none says "you":

| Kind | Sentence |
| --- | --- |
| `needsSignIn` | {server} needs a sign-in in the browser first. It starts on svapna's MCP servers page. |
| `signInAgain` | The sign-in at {server} has run out. A new one starts on svapna's MCP servers page. |
| `needsMoreRights` | {server} refused this, because the sign-in doesn't cover it. A new sign-in on svapna's MCP servers page can add what is missing. |
| `notPermitted` | {server} refused this. The signed-in account may not be allowed to do it. |
| `signInNotReached` | The sign-in at {server} couldn't be renewed, because its sign-in server didn't answer as it should. |

A 401 without an `Authorization` header is always `needsSignIn`, whatever the challenge says. With one it stays `wrongKey`, also when a login is offered. None of them has "may have run" (MCP2 C2), `signInNotReached` included: either nothing was sent, or a 401 came first. In the chat it is `failed`, without a link; `needsSignIn` and `signInAgain` are `notSent`; after a 403 the call is `failed` and counts as sent. A saved failure `needsBrowserLogin` is read as `needsSignIn`.

For the page only, in `signIn.fault`: `noSignIn`, `noRegistration`, `unsafeSignIn` (with one of svapna's reasons: not encrypted, no S256, names another service, private network, another issuer), `signInServerNotReached`, `asksTooMuch` (S4), `signInDenied`, `signInTimedOut`, `signInFailed`, `signInNotStored`, `signInChanged`. Their words stand with the pictures. The service's own words, from a refused registration or an error answer that passed the checks, stand apart, blanked out, cleaned and cut at 4,000 characters (MCP2 part 10). Nothing of them reaches the agent.

## 9. What changes in approved specs

| Line | Change |
| --- | --- |
| MCP1 L1, L3a, R5, K1, K2, K4 | `signIn` in an entry, its checks, in the fingerprint, its place, written again in turn, tied to the whole address |
| MCP2 S4, C1 | once more after a 401 (U6) |
| MCP2 S5 | the sign-in's addresses, after a press (A5) |
| MCP2 part 10 | the faults above |
| MCP3 S3 | the tokens (U9) |
| The plan's R4 | 64 KB for an answer from the browser instead of 8 KB (S8) |
| MCP5 D4, part 1 | `signIn` on the line; the new states of a row |
| Architecture, sections 5 and 8 | svapna talks to a service's sign-in server; the agent's programs run with the user's rights and could read a sign-in as they could a key |

## 10. Tests

All of them against a made-up service and sign-in server on this PC, in the test's own process; no real service, browser, key store or svapna folder. Times come from `Limits`; the clock, the lookup of names, the proxy and the ports are given when the connections are made, in code only, and the daemon gives the real ones. So nothing waits in real time. They join the existing test programs of `svapna-mcp`, the daemon and the window, so no run gets another program to build. **No test of this spec takes more than a second**; one that must goes on the list of tests for full runs only (C24.22). The pull request names the time of a normal run before and after; the new libraries have to be compiled too. If it grew by more than a few seconds, the slowest tests go to the full runs.

One test goes through every request of a sign-in (both descriptions, registering, the exchange, renewing, signing out), each with a private address and with a redirect, and proves that svapna's own client refuses it.

Before the owner's check with a real service, the look at the real app includes a link of about 4,000 characters, which Windows may cut.

## 11. Not here

The public page that describes svapna, an app the user registered, sign-in servers in a private network, company-managed sign-in, sign-in without a browser, a service that works without a sign-in but could do more with one.

## Review (Neon, then Fable, 1 Jan 2027)

Neon's 12 findings on the first draft are worked in, but for two: another rule for redirects (A3, U1) and an exclusive port (S8). Fable's 10 on the second and 6 on the words are worked in. Settled by Fable, open to the owner's veto:

1. `offline_access` is asked for when the sign-in server lists it (S4).
2. A key or another URL, entered in the app, signs out and tells the service; another name, tick or header doesn't (O3).
3. An MCP server in a private network works with a public sign-in server (A2).
4. A token goes along with a redirect to the same scheme, host and port, never for a call (U1).
5. Another program of the same user could take over the waiting port and gains nothing by it (S8).
6. After a second 401 the sign-in stays kept, and the next use tries again (U6).
7. The page in the browser says the same after a yes, a no and an error (S8).

**After the test author's 26 questions (1 Jan, evening).** Settled by Fable, open to the owner's veto:

8. Sign out works also while an outside change of the list waits, as Delete does (O1).
9. A service that names itself with a "?" part is refused; its host or a parent folder counts as itself (S2).
10. `https://host` and `https://host/` are the same sign-in server (S2, S9).
11. A server whose path is ticked as secret gets no browser sign-in if that path would be sent along (S2b).
12. A list that became unreadable or held during a sign-in shows `signInChanged` (S10).
13. After a service refused the rights, the next press leaves out the one for renewing and those a refused call had named, until svapna restarts (S4).
14. A list in which a place of a sign-in is also another value's is a bad entry (K2).
15. Turning a server off stops its sign-in (S7a).
16. A sign-in is thrown away only after a clear refusal by the standard (U5).
17. A renewed sign-in in memory is used even when the key store can't be read (K4).
18. Of several sign-in servers the first that describes itself counts (S2).
19. Signing out always works here; when the key store can't be read, the service isn't told (O2).
20. A server that needs more rights counts as needing a sign-in, as in the pictures.
21. After any attempt that didn't succeed svapna registers anew (S3).

**After the window was built (2 Jan).** Settled by the main session within the approved spec, open to the owner's veto:

22. "You are signed in at {host}. Entering a key here…" stands only at an empty key field. A server that also keeps a key in another header, such as `X-Api-Key`, shows that key's own line there; its sign-in shows on the page and in the details.
23. When Windows can't open the browser, the row says the page's usual "svapna couldn't do that. Try again."; "Copy link" stays beside it.

**Four questions.** On 2 Jan the owner left these decisions to the project's coordinator, who took the recommendations; open to the owner's veto:

24. svapna remembers that a call wanted a sign-in where connecting works without one, so "Sign in" works there (S2).
25. The older way is taken only at the service's own address (S2a).
26. "svapna found no free port on this PC for the browser's answer." (S7).
27. A new sign-in ends the connections of other chats, and a call that runs there is told "{server} is turned off or was removed." That stays for now and has an issue of its own.

**After the tests were automated (2 Jan).** Settled by the main session, each only adding a stop, open to the owner's veto:

28. A sign-in page at another address than the issuer's works only if the service promises to name the issuer in the browser's answer (S9). Of the 18 services measured on 1 Jan only Slack is of that kind, and it lets no new app register anyway.
29. A service that names its own address with a slash more or less than the user entered is refused, as the standard says (S2).
30. Of a path ticked as secret no part may go along, not even one in front (S2b).

**After the first test run (2 Jan).** Settled in the same way:

31. The cleaning of memories knows the secrets of every sign-in as well: both tokens and the app's secret, and those replaced or signed out in this run. Of each server the newest 100 are remembered, about two days of steady use; what drops out has run out or been used up.
32. An answer that breaks off halfway is `signInFailed`, like any other that can't be used; `signInServerNotReached` is for silence (section 8).

**After the security review of the final code (2 Jan).** An independent reviewer found nothing serious, three medium and six small faults; all nine are repaired. What a user or a service can notice, open to the owner's veto:

33. A service that names more than 20 sign-in servers, or a finding that needs more than 20 documents, is `signInFailed`. Otherwise one long list could hold up the whole daemon.
34. What the library really sends as `resource` counts, for S2b and for the renewals (U4): svapna reads it from the finished link.
35. Kept values are looked for in one pass, so an answer's length alone says how long that takes. Of two that overlap, the one that begins first is blanked out, and of those the longest. If the search can't be built, the whole text is hidden.
36. A use that began before a change of the entry fails as "turned off or was removed", and never ends the newer sign-in.

**The look at the real app (2 Jan)** went through with the built app, its own data folder and a made-up service on this PC: the line in the chat without a sign-in, signing in, Cancel (the old link is dead), "Open again" (the same link), rights that a call lacked and the sign-in that added them, one that ran out, and signing out (the service was told). No token or code lay in the data folder or in the logs that could be read. One flaw, older than the sign-in, was repaired: the focus frame of a server's row cut through the line below. T-MCP6-54, a long link in the PC's own browser, still waits for the owner's word.
