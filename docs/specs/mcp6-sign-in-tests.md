# V2.6 MCP6, browser sign-in: test cases

Test agent, 1 Jan 2027, written from [mcp6-sign-in.md](mcp6-sign-in.md) and the [approved words](mcp6-sign-in-words.md) before any code was read, and changed the same evening for the spec's answers to 26 questions, again without the code. Letters and numbers such as K4, S10 and U6 are that spec's; those of other specs carry their name. The three points once marked "(asked)", S2's remembered 401, S2a and the sentence for "no free port", were settled on 2 Jan as the cases have them.

**What must hold for the user.**

1. My sign-in goes to the service I entered and to its sign-in server, and nowhere else: not to the model, a log, a file or another host.
2. Nothing happens before I press "Sign in".
3. A call is never done twice behind my back, but for the one approved case: the service said 401, and the sign-in was renewed.
4. When a sign-in broke, svapna says so plainly, and says the same everywhere.
5. Signing out really removes it, whatever else goes on at that moment.

## Rules, places and helpers

The tags, rules, helpers and placeholders are those of [mcp1-server-list-and-keys-tests.md](mcp1-server-list-and-keys-tests.md): TH, KS, FS, FS2, PA, PB, CH1, CH2, A, B, PROBE, Tt, FIND, CALL, ONCE, REMEMBER, MAYHAVE, MASK, LIST, SENT, SWEEP, **Plant**. CONN is that of MCP2, LINE and DETAIL those of MCP5.

**Where a case belongs:** **(c)** the crate `svapna-mcp`, **(d)** the daemon, **(w)** the window, **(look)** the look at the real app. **Full runs only** is said where it holds. All others take less than a second each, and join the test programs that are there already.

**For speed:** one FS and one FA for a whole case. The rows run side by side, each with its own server entry, path and TH. Nothing waits in real time: each limit comes from `Limits` and is short, or CLOCK is moved.

### What the made-up service and sign-in server must be able to do

**FS**, the service (beside what it can do already):
- answers any chosen request with 401 or 403 and a `WWW-Authenticate` text given by the case, or none; with several such headers; takes only the tokens that FA calls good, or those the case names;
- serves its details at the address the challenge names, at the well-known address with its path, at the one without, or nowhere; each text is the case's;
- keeps for each request: time, address, headers, body, and the token it carried;
- repeats in a result, an error or a tool's name any text the case gives it, the token it just got included.

**FA**, the sign-in server, at another port of 127.0.0.1. It is strict: it checks each request against the standard (PKCE with `S256`, the same callback address to the letter, `resource` in the link and in each request for a token, the client and its secret in the way it was told) and refuses a wrong one with a note that fails the case. It can:
- serve its details in both forms (`oauth-authorization-server`, `openid-configuration`), at all the addresses the standard names, with any field changed or left out;
- register apps, with or without a secret and its end, forget one, or refuse with words;
- give tokens with any kind, length, end, rights and characters; change the renewal token each time and refuse a used one with `invalid_grant`; keep the old one; give none;
- take the news of a sign-out;
- at each of its addresses: hold an answer back until the case lets it go, break off before or in the middle, send it in small pieces or without end, over the size, packed (gzip) so that little becomes much, as a redirect, with another status, or with an error and words that repeat what it got.

**BROWSER** stands for the user's browser. It takes the link svapna hands out, checks it, asks FA for the answer as a real one would, and sends it to the callback address with a browser's headers and cookies. It can also send a wrong, late or second one, on 127.0.0.1 or ::1. No real browser is opened.

**Given by the test:** CLOCK, the time of day by which a token ends; LOOKUP, which says what a host's name resolves to, and keeps each address that svapna then tries to connect to; PROXY, a made-up proxy that keeps what it is asked; PORTS, the free ports svapna tries, in order. They are one value, `Around { clock, lookup, proxy, ports }`, given in code when the connections are made; the daemon gives the real ones.

**KS** can also refuse the n-th operation, or **stop** there: from then on no operation and no file write happens, CONN or the daemon is dropped, and a new one opens the same TH and KS. That is a crash.

**SIGNED** is FS with a finished sign-in, made by the whole way against FA. **AT1, RT1, AT2, RT2 …** are the tokens FA gave, in order. **CODE**, **VERIFIER** (the PKCE secret), **STATE** and **CSECRET** (a client's secret) are the other secrets. All are `TESTONLY-` and 30 letters or longer. **P1** and **P2** are the two places `first` and `second`. "Empty" means that KS holds none of a place's 29 possible entries.

**Checked at the end of every (c) and (d) case:** SWEEP finds no AT, RT, CODE, VERIFIER or CSECRET in any file, message to a window, model request or the diagnostics log, which runs at its finest level in these cases; FA got no request that it refused as wrong, but where a row wants one; FS2 got nothing, but where a row names it.

---

## Part 1: keeping the sign-in (section 2)

**T-MCP6-1 What is kept, and where**
- Proves: K1, K3, K4, R5 of MCP1, C4 of MCP1.
- Where: (c).
- Set-up: FS, also with a key in `X-Api-Key` and kept headers that fill the 65,536 characters of MCP1 C4 to the last.
- Do: sign in; renew three times; sign in a second time.
- Expect:
  - After the first: LIST's entry has `signIn` with two ids, different and new. P1 holds the sign-in, P2 is empty. The full 65,536 are no hindrance.
  - After each renewal: LIST and the record are the same bytes, and hash and fingerprint are the same. The sign-in lies in P2, P1, P2, and the other place is empty each time. A new CONN on the same TH uses the newest token.
  - After the second sign-in: both ids are new, hash and fingerprint are new, and both old places are empty.
- Plant: only the parts that the new value needs are emptied, so a longer older one leaves parts behind (let RT2 make the value three parts longer).

**T-MCP6-2 An entry that can't be right**
- Proves: K2, L3 and L3a of MCP1.
- Where: (c), a pure table.
- Rows, written into LIST: only `first`; only `second`; both the same; an id that is no UUID; `signIn` on a program; beside a key in `Authorization`; beside a further header `authorization`, plain and kept; beside a key in `X-Api-Key`; beside `header = "Authorization"` without a key; a place that is the id of the entry's key; of a kept header; of the address's kept rest.
- Expect: `badEntry` for all but two: the key in `X-Api-Key`, and the header's name without a key. The last three are `badEntry` too, and the key, the header and the rest stay in KS.
- Plant: the check looks at the key's header only.

**T-MCP6-3 A crash while a sign-in is kept or taken away**
- Proves: K1, K4, S10, O1, R6 of MCP1.
- Where: (c). The named stops run normally. The same with a stop at every single operation of KS and of the files is **full runs only**.
- Rows: first sign-in; second sign-in; sign-out; deleting the server. Stops: before R6's step 1; between two parts of the new value; before its part 0; after it, before the list is replaced; after the list, before the record; in the middle of emptying an old place; before the last part 0 goes.
- Expect, after the new start, for every row and stop: either all is as before, or all is done, never a mix. Before the list was replaced: the old sign-in works, and KS holds nothing of the new one. After it: the new one works (or none, after a sign-out or a deletion), and KS holds nothing of the old one. The user never has to clear anything up, and no stop makes the list unreadable.
- Plant: the old places are emptied before the list is replaced.

**T-MCP6-4 A crash while a renewed one is kept**
- Proves: K4, U5, U8.
- Where: (c).
- Rows, from P1 to P2 and from P2 to P1: a stop after FA gave the token and before anything is written; between two parts; before part 0; after it, before it is read back; before the older place is emptied; in the middle of that. FA changes the renewal token each time.
- Expect: where the new one was whole, it is used, and the older place is empty after the next use. Where it wasn't, the older one counts, the broken rest is gone after the next use, and FA's `invalid_grant` leads to `signInAgain` and the state `again`, with no second try. In no row is there `enterKeyAgain`, or an old token sent although a newer whole one is there.
- Plant: the first place that is whole counts, whatever its number.

**T-MCP6-5 What counts when it is read**
- Proves: K4, K5, O4.
- Where: (c).
- Rows, laid into KS and LIST by the test, then one use:

  | P1 | P2 | Result |
  |---|---|---|
  | whole, number 4 | whole, number 5 | P2 is used, P1 is emptied |
  | whole, number 5 | broken (a part missing; a wrong hash; not JSON; an unknown version) | P1 is used, P2 is emptied |
  | empty | whole | P2 is used |
  | whole | can't be read now | `keyUnavailable`, no request to FS or FA, nothing emptied; works once KS reads again |
  | can't be read now, and a renewed one is in memory only (T-MCP6-6) | | the one in memory is used |
  | broken | broken | as without a sign-in, both emptied |
  | whole, for another path, another "?" part, another port, or `http` for `https` | empty | as without a sign-in, emptied, FS never sees the token |
  | whole, and a held change of this server waits | empty | the accepted entry's sign-in is used, nothing is emptied |
  | as the first row, and LIST is unreadable | | no use, and both places stay |
  | the ids of another server's places | | as without a sign-in; the other server's stays whole |

- Plant: the address is compared by scheme, host and port only, as for a key.

**T-MCP6-6 The key store doesn't take it**
- Proves: K7, S10 (`signInNotStored`), K5 of MCP1.
- Where: (c).
- Rows: KS refuses while the first sign-in is kept; while a second one is; while a renewed one is written; what is read back differs; KS refuses twice and then works; KS refuses, and svapna ends.
- Expect: the first two give `signInNotStored`, leave no part behind, and in the second the old sign-in goes on working. A renewal all the same gives its token to the request, and to the next ones without asking FA again; each next use tries to write, and once it works, a new CONN finds the newest. In the last row the next start ends in `again`, and not in an error about KS.
- Expect also: with the renewed one only in memory, sign out, or delete the server. A later use sends no token.
- Plant: after a failed write the next use takes the used-up renewal token from KS.

**T-MCP6-58 What memories may not hold of a sign-in** (c): `secrets()` names the access token, the renewal token and the app's secret "svapna key", and nothing else of the kept value: of a sign-in of an earlier run that nobody used in this one, the old tokens too after a renewal, and all of them after a sign-out or a delete, in the app or outside, used in this run or not; `None` while KS can't be read. The same after an outside change of the address, to another path or host, that is accepted (T-MCP6-66). Plant: only a use notes them.

**T-MCP6-65 Which secrets of a server stay remembered** (c): after 60 renewals, each with a new renewal token, a result that repeats them has MASK for the newest tokens and the app's secret, and `secrets()` names all three; AT1 may be gone. Plant: the oldest go first, whatever is still in use.

**T-MCP6-68 Writing a refused renewal again** (c): KS refuses a renewed sign-in, then works; the next use writes it: the newest renewal token is in KS, in exactly one place, and a new start uses it. A further renewal that ends while the older one is being written: the newest wins. Plant: both take the same number, so the one written last counts.

## Part 2: signing in (section 3)

**T-MCP6-7 The whole way, and nothing before it**
- Proves: S2, S3, S4, S6, S7, S8, S9, S11, A5, W1, W2, S5 of MCP2. What matters most.
- Where: (c).
- Set-up: FS answers 401 with its details' address and the right `read`. FA's details list `offline_access`.
- Do: 1. add FS; refresh twice; look its tools up; call one; open a new CONN. 2. Press. 3. BROWSER answers. 4. Use a tool.
- Expect:
  - After 1: each use gave `needsSignIn` without MAYHAVE. FA got nothing, and FS got nothing but its own MCP requests: none for its details.
  - After 2, in this order and each once: FS without a token; its details; FA's details; the registration. The registration has the name `svapna`, a native app, no secret, exactly one callback address `http://localhost:<port>/callback`, and the kinds to sign in and to renew. The link has: FA's sign-in address, the client's id, that same callback address, `S256` and its value, STATE, `resource`, and the rights `read offline_access`. `host` is FA's host. No token address was asked yet.
  - After 3: BROWSER has the page; one exchange, with CODE, VERIFIER, the callback address and `resource`; then FS's list is read with AT1. The port is closed.
  - After 4: every request to FS carries `Authorization: Bearer AT1`. No request went anywhere else.
- Plant: finding begins at the 401 by itself; or the library's own list of rights is taken.

**T-MCP6-8 No sign-in needed after all**
- Proves: S2, first lines.
- Where: (c).
- Rows: FS works without a sign-in, and no use ended with a 401 in this run; the same while a reading with an old token is under way; FS isn't reached; FS answers 500.
- Expect: the first two read the tools, give no link, ask nobody for details and change nothing in LIST or KS. The press's own connection carries no token and doesn't join the reading that does. The last two give no link, and the fault of the connection stands in `connection`, with none in `signIn`.

**T-MCP6-9 Which descriptions are good enough**
- Proves: S2, W2, the standard's discovery, `noSignIn`, `noRegistration`, `unsafeSignIn`.
- Where: (c), one table. FA's registration is counted.
- Good rows: the details at the address of the challenge; at the well-known address with the path; only at the one without; a `WWW-Authenticate` with `Basic` and `Bearer` in one line, and in two; a quoted text with a comma; FA's details in each of the two forms; an issuer with a path, whose details lie at each of the standard's three addresses; for a server at `/a/mcp`, a `resource` of `/a/mcp`, `/a`, and the bare host with and without a slash; an issuer that is a bare host, named with a slash in one description and without in the other; two sign-in servers, where the first answers 404 at each of its addresses; the server's own address has a "?" part.
- Bad rows:

  | What is wrong | Fault |
  |---|---|
  | no details anywhere, though FS has `/authorize`, `/token` and `/register` at the addresses the library guesses | `noSignIn` |
  | the details name no sign-in server; a list that is empty; two, and both answer 404 | `noSignIn` |
  | `resource` is missing; another host; the same host with another port; another path beside this one; `/a/mcp/`, `/a/mc` and `/a/mcp/x` for `/a/mcp`; its own address with a "?" part; a host that begins with the right one | `unsafeSignIn`, another server |
  | the issuer in FA's details is another; one with a path and a slash more at its end; a bare host in capital letters | `unsafeSignIn`, another issuer |
  | `code_challenge_methods_supported` is missing; holds only `plain` | `unsafeSignIn`, no S256 |
  | the sign-in, token, registration or sign-out address is `http` at another host | `unsafeSignIn`, not encrypted |
  | no registration address | `noRegistration` |
  | not JSON; a web page; a field of the wrong type | `signInFailed` |
  | FA isn't there; two sign-in servers, and the first isn't there; finding takes longer than its limit in all, with each answer inside its own | `signInServerNotReached` |

- Expect: each good row ends in a link. Each bad one gives its fault and no link, registers nothing, frees the port and keeps nothing. Where two sign-in servers describe themselves, the first is used and the second isn't asked; nor is it when the first describes itself badly or can't be reached. The "?" part of the server's address is in no request to FA and not in the link.
- Plant: a missing `code_challenge_methods_supported` counts as `S256`.

**T-MCP6-10 Which rights are asked for**
- Proves: S4, S5, `asksTooMuch`, `needsMoreRights`.
- Where: (c), one table on the link's `scope`.

  | The 401 names | FS's details list | FA's details list | The link asks for |
  |---|---|---|---|
  | `a b` | `c` | `a b c d offline_access` | `a b offline_access` |
  | nothing | `c d` | `x offline_access` | `c d offline_access` |
  | nothing | `c` | `x` | `c` |
  | nothing | nothing | `x offline_access` | nothing at all, no `scope` |
  | `a offline_access` | | `offline_access` | `offline_access` once |

- Then, on SIGNED with `a`: a 403 names `b`; then another `c`; then a new sign-in. Expect `a b c` and `offline_access`, each once; `needsMore` is `b`, `c` before it and absent after it.
- Rows on the memory of it: after sign-out; after an edit of the entry; after a new CONN: only what the 401 names. A 403 that names 2,100 characters of rights, and then one more: never more than 2,000 in all, and no right cut in two. A 403 of another server adds nothing here.
- Rows on `invalid_scope`, in the browser's answer and at the exchange: the fault is `asksTooMuch`; the next press asks without `offline_access` and without the rights that a 403 had named, and still for those of the 401; the same when only one of the two kinds had been added. Another server at the same FA isn't touched by it, and a new CONN asks for `offline_access` again. An `invalid_scope` when neither had been added is `signInFailed` with FA's words.
- Plant: FA's whole list is asked for when nobody names a right.

**T-MCP6-11 One registration, used again only where it may be**
- Proves: S3, U5 row 2, the standard's "Authorization Server Binding".
- Where: (c). FA counts registrations; FA2 is a second sign-in server.
- Rows, each a press on SIGNED: its port is free; its port is taken on 127.0.0.1; only on ::1; FS names FA2 now; the client's secret has ended; after `invalid_client` at a renewal; after `invalid_grant`; after a sign-out; FA forgot svapna, so the browser shows an error and the user cancels, then a second press; the same with a refusal, with the time over, and with a plain Cancel while FA knows svapna well.
- Expect, registrations in all: 1, 2, 2, one at each, 2, 2, 1, 2, and 2 in the last four, the second one only at the second press. A new one has another port, and its link, callback address and exchange all name that port. FA2 never sees FA's client id. A registration that isn't used for a finished sign-in is in no file and not in KS.
- Rows on the answer to a registration: a secret with `client_secret_basic`, with `client_secret_post`; a secret with `:`, `%` and `+` in it; no client id; refused with words; refused with words that hold an escape code. Expect: FA accepts exchange, renewal and the news of a sign-out in the named way; `signInFailed` without an id; `noRegistration` with the words, cleaned, for the last two.
- Plant: the kept registration is used for whatever sign-in server the service names.

**T-MCP6-12 The link that is handed out**
- Proves: S6, A1.
- Where: (c), a table.
- Rows for FA's sign-in address: one with a "?" part of its own; `http`; `javascript:alert(1)`; `file:///c:/x.exe`; `https://good.example@evil.example/`; with a "#" part; a host in other letters; rights so long that the link has 8,192 characters, and 8,193; a name that resolves to a private address.
- Expect: the first keeps its "?" part and has svapna's own fields beside it. The next five give `unsafeSignIn` or `signInFailed`, and no link in any answer or view. The other letters come as `xn--` in `host`. 8,192 works, 8,193 is `signInFailed`. The last one gives a link, since svapna never connects there, and LOOKUP wasn't asked for it.
- Plant: the link isn't checked, since the browser does that.

**T-MCP6-55 The older way, without a description of the service**
- Proves: S2a, and its edge with S2 and A2. Atlassian's service is of this kind.
- Where: (c), one table. FS has no details at any address, and answers 401 with no `resource_metadata`. FS can serve a sign-in server's details itself.

  | The sign-in server's details | Result |
  |---|---|
  | at FS's own scheme, host and port; the issuer is exactly that, with or without a slash at the end | a link; the way works to the end and through a renewal |
  | there, but the issuer is another host; the same host at another port; `http` for `https` | `noSignIn` |
  | there, but the issuer has a path, or is the server's own address `/mcp` | `noSignIn` |
  | only at another host or another port, where nothing of FS points to | `noSignIn`, and that host isn't asked |
  | nowhere, though `/authorize`, `/token` and `/register` answer | `noSignIn` |
  | at FS's own address, without `S256`; without a registration address | as in T-MCP6-9 |
  | at FS's own address, while FS has details of its own that name FA | FA is used |
  | at FS's own address, while FS has details that are bad (another server) | `unsafeSignIn`; no way around it |

- Expect also: `resource` is the address as entered, without its "?" part, the same in the link, the exchange and the renewal. Its sign-in and token addresses may lie at another host and go by A1; without the promise to name the issuer in the answer, a sign-in page there is `unsafeSignIn`. With the path ticked as secret: `noSignIn` (T-MCP6-57).
- Plant: an issuer at another host is taken, since the details "came from the right place".

**T-MCP6-56 A call that wanted a sign-in where connecting doesn't**
- Proves: S2, the 401 that svapna remembers.
- Where: (c).
- Set-up: FS lets anyone connect and read its list, and answers each call with a 401 that names `write` and its details' address.
- Do: call; press; sign in; call again.
- Expect: `needsSignIn`; the press gives a link, asks for `write`, and uses the details' address of that 401, though connecting worked; the call works afterwards.
- Rows, a press without a call in between: after a new CONN; after an edit of the entry; after a sign-out; after a 401 of another server; after a 403. Expect: the tools are read, no link, no fault, no `needed`. Two calls with different 401s: the later one counts.
- Rows, on a sign-in that is there: it has run out after `invalid_grant`, with no 401 since; a 403 asked for more rights. Expect: a press gives a link here too, and doesn't end with "connecting works". (New question 1.)
- Plant: the remembered 401 is dropped when connecting works.

**T-MCP6-57 No secret part of the address goes along**
- Proves: S2b, S2 (the "?" part), K7 of MCP1.
- Where: (c).
- Rows, the address with MARK-1 in its path and MARK-2 in its "?" part: nothing ticked; the path ticked as secret, and FS names its whole address as `resource`; ticked, and FS names the bare host; ticked, and FS names a parent that holds MARK-1, and one that doesn't; ticked, and the older way. (Changed on 2 Jan: any part of the path counts as secret.)
- Expect: a link in the first row and with the bare host; `noSignIn` in the other four, before anything is registered. MARK-2 is never at FA, in the link, in a view or in the log. MARK-1 is there only in the first row.
- Plant: only the whole address is compared with the secret path, so a parent with half of it passes.

**T-MCP6-13 Where svapna waits**
- Proves: S7.
- Where: (c).
- Rows: both addresses free, answered on 127.0.0.1 and on ::1; the first port taken on 127.0.0.1, on ::1; nine taken and the tenth free; ten taken; no IPv6 on this PC; the waiting's limit passes.
- Expect: an answer on either address works. A port that is taken on one of them is used on neither. Ten taken: `signInFailed` with a sentence of its own, that doesn't blame the service, no eleventh try, no registration, no link. Without IPv6 it works on 127.0.0.1. After the limit: `signInTimedOut`, the port is closed, and a late answer finds nobody. The port listens on no other address of the PC. When FA gets the registration, the port is already svapna's.
- Plant: a taken ::1 is passed over in silence, so another program there gets the answer.

**T-MCP6-14 Only the right answer counts**
- Proves: S8, and the promise against a local program that hits the port.
- Where: (c). All in one attempt, one after another, then the right one.
- Rows: `/`; `/favicon.ico`; `/callback/`; `/Callback`; `/callback` without STATE; with another; with STATE less its last letter, and with one letter more; with STATE twice, and with the code twice; `POST`, `HEAD` and `OPTIONS` with everything right; the `Host` `127.0.0.1:<port>`, `localhost` without a port, with another port, `evil.example:<port>`, missing, and twice; an error answer with a wrong STATE; no HTTP at all; and, before there is a link, `/callback` with a made-up code.
- Expect: 404 for each (or the end of the connection for what isn't HTTP), no request to FA, no change of the state, no word about the attempt in the answer. The right answer afterwards still works.
- Then the page: the words "You can close this tab and go back to svapna." and nothing of the request; the headers `no-store`, `no-referrer`, `nosniff` and a policy that loads nothing. It is the same to the byte after a yes, a no, an error and a wrong issuer.
- Plant: an answer with a wrong STATE ends the attempt, so any web page can stop a sign-in.

**T-MCP6-15 A program that floods the port**
- Proves: S8, the limits.
- Where: (c).
- Rows: eight connections that say nothing, then BROWSER; a request with cookies of 60 KB; one over 64 KB; a header line without end; one that sends a byte now and then, past its limit in all; 100 connections, one after another.
- Expect: BROWSER gets its page in every row, and the oldest of the eight is closed for it. 60 KB works. What is over 64 KB or too slow is closed without a page, and the attempt goes on.
- Plant: the time begins anew with each byte.

**T-MCP6-16 Right state, and then**
- Proves: S9's order, W2, the standard's table on `iss`.
- Where: (c), a table. MARK stands in the answer's `error_description`.

  | FA says it sends `iss` | `iss` in the answer | The rest | Result |
  |---|---|---|---|
  | yes | right; a bare host with a slash more or less | code | exchange |
  | yes | missing | code; error | `unsafeSignIn`, another issuer |
  | yes or no | another; an issuer with a path and a slash more; in capital letters | code; `access_denied` with MARK | the same, and MARK is nowhere |
  | no | missing | code | exchange |
  | no | missing | `access_denied` with MARK | `signInDenied`, MARK in the service's words |
  | no | missing | `server_error` with MARK | `signInFailed`, MARK in the service's words |
  | no | missing | neither code nor error | `signInFailed` |
  | no | missing | a made-up code | FA refuses it, `signInFailed` |

- Expect: an exchange only in the rows that say so. One answer ends the attempt: a second one, the same or another, finds the port closed, and FA gets CODE once.
- Plant: an error is looked at before the issuer.

**T-MCP6-17 What the exchange may bring**
- Proves: S9, K3 (length), U4 (the same checks for a renewal), A4, `signInFailed`.
- Where: (c), one table, each row at the exchange and at a renewal.
- Rows that work: the kind `bearer`, `BEARER`; no rights in the answer; fewer rights than asked; no renewal token; no end; an end of 10^18 seconds; a token of 12,000 characters; fields nobody knows.
- Rows that don't: the kind missing, `mac`, `DPoP`; a token that is empty, missing, a number, with a space, with a line end, with `é`, with U+0000; a value over 16,384 characters in all; an end that is negative or a text; 200 with an error in it; a web page; the connection breaks in the middle.
- Expect at the exchange: the working rows are kept. Without rights, those that were asked for count as granted; with fewer, `rights` shows the fewer. The others give `signInFailed`, keep nothing, send no token to FS, and an old sign-in works on. The exchange is sent once in each row, also after a break.
- Expect at a renewal: the working rows are used. The others count as "any other answer" (T-MCP6-29). Nothing crashes on the huge end: that token counts until a 401.
- Plant: a token with a line end goes into the header.

**T-MCP6-18 Stopping it, wherever it is**
- Proves: S7a, S10 (`signInChanged`), R4 of MCP1.
- Where: (c).
- Rows: FS, or FA at its details, registration or exchange, holds its answer back, or BROWSER hasn't answered; at each of these five points once: Cancel; a second press; the server's URL is edited; the server is deleted; the server is turned off; turned off and on again; CONN ends. And: an outside change of this server comes while BROWSER is away, and it is accepted, or still held, when the answer comes. Then whatever was held back is let go.
- Expect: the attempt is over at once, its port is free, and nothing is kept of what comes later: LIST and KS are as the other action left them, and no list is read with a token. Cancel, Off, Delete and a second press leave no fault; the state is the one from before. The second press gives a new link, and only that one works: the old link's answer gets 404 or nobody. The first press's own request is answered without a link. An edit gives `signInChanged`, which goes with the change after it; an outside change too, held or accepted, and a list that became unreadable. After Cancel once S10 has begun to write, the sign-in is kept whole.
- Expect also: an old sign-in works all the time, up to the change of S10. FA never hears that it ended.
- Plant: Cancel during the exchange only hides the state, and the sign-in appears later.

**T-MCP6-61 Long lists** (c): FS's details name 20 sign-in servers, FA first: a link; 21: `signInFailed`, and nobody of them is asked. 20 with FA last, which needs more than 20 documents: `signInFailed`, and no more than 20 are asked for. Nearly 1 MB of different rights in FS's details and in an answer with tokens, and as many as a header takes in a 401 and a 403: each done in under 3 seconds, far less than the square of their number needs, so the one thread is never held longer. Plant: each right is compared with all before it.

**T-MCP6-63 The `resource` the link really names** (c): the path is ticked, FS's details name the whole address, and FA's own description has a `resource` with the bare host: `noSignIn`, the path at nobody and in no link. FS's details name a parent and no sign-in server, and the older way applies: link, exchange and two renewals name the same `resource`, to the letter. Plant: what is checked isn't what is sent.

**T-MCP6-67 An outside change that a window saw first** (c): LIST is changed while the browser is away and accepted, or the server is edited in the app, and a window asks for the list before the daemon's check: the attempt ends with `signInChanged`, its port is free and nothing is kept. Plant: looking at the page turns the desk to the new entry, so the check finds nothing to stop.

## Part 3: addresses (section 4)

**T-MCP6-19 Which addresses svapna connects to**
- Proves: A1, A2, A4 (proxy).
- Where: (c), a pure table: the MCP server's address, the address asked, what it resolves to, with or without a proxy.
- Refused, when the MCP server is on the web: `http`; a user name; a "#" part; 127.0.0.1, 127.9.9.9, 10.0.0.1, 172.16.0.1, 172.31.255.255, 192.168.1.1, 169.254.169.254, 100.64.0.1, 0.0.0.0, 224.0.0.1, 255.255.255.255; `::1`, `::`, `fe80::1`, `fc00::1`, `fd00::1`, `ff02::1`; `::ffff:10.0.0.1`, `::10.0.0.1`, `64:ff9b::a00:1`, `2002:a00:1::`; written as `https://2130706433/`, `https://0x7f.1/`, `https://127.1/`; `localhost`, `a.localhost`, `localhost.`. A name that resolves to one of them, and a name that resolves to a public and a private one: no connection to the private one.
- Allowed: 8.8.8.8, 172.32.0.1, 100.128.0.1, 2606:4700::1111, `64:ff9b::808:808`, a name that resolves to one of them.
- When the MCP server is on this PC: all of loopback is allowed too, also with `http`; 10.0.0.1, 192.168.1.1, and `http` to the web stay refused.
- When it is at 192.168.1.5: its own scheme, host and port are allowed for its details. Another port there, another host there and 127.0.0.1 are refused.
- With a proxy: everything that its text shows as above is refused, and `printer.local`, `printer.local.`, `a.localhost.` and `[::ffff:10.0.0.1]` too. A name that only LOOKUP knows as private goes to the proxy.
- Plant: only the text is checked; or `::ffff:10.0.0.1` passes.

**T-MCP6-20 Every request, each with a private address and with a redirect**
- Proves: section 10's own demand, A1, A3, W2 (svapna's client under the library).
- Where: (c). Seven kinds of request: FS's details; FA's details; registration; exchange; renewal; the news of a sign-out; and FS's details at the address that the challenge names at another host.
- Rows for each: its address is `https://10.0.0.1/…`; its host is a name that LOOKUP gives as 192.168.1.1; the name was public for the request before and is private now; it answers 302, and 307, to FS2; to another port; to `http://10.0.0.1/`.
- FS's details at its own address have the redirect rows only, since A2 allows that address wherever it lies (T-MCP6-19).
- Expect: no connection to a private address, seen by LOOKUP's record, and no request at FS2: neither code, token, secret nor VERIFIER. Before the sign-in is kept: `unsafeSignIn` with "private network" for the first three kinds of row, `signInFailed` for the redirects, and nothing kept. At a renewal: "any other answer". At a sign-out: signed out all the same.
- Redirects to the same scheme, host and port: a GET follows three and not a fourth; no POST follows any, and FA gets its body once, at the first address.
- Plant: the library's own client makes one of the requests, such as the registration.

**T-MCP6-21 Huge, slow and packed answers**
- Proves: A4, S2's 30 seconds.
- Where: (c).
- Rows, for FS's details, FA's details, the registration and the exchange: 1 MB less a byte, and a byte more; without end; a byte now and then past the limit; the headers and then nothing; packed, 50 KB that become 50 MB.
- Expect: only the first works. The others end at their limit, with `signInServerNotReached` for the slow ones and `signInFailed` for the large ones. At most 1 MB, and what is under way, is read from the connection or unpacked.
- Plant: the size is taken from `Content-Length`.

**T-MCP6-22 The proxy gets no more than it must**
- Proves: A4, S1 of MCP2.
- Where: (c). PROXY is given to CONN.
- Rows: FA at a public name; FA at `https://10.0.0.1`, at `https://printer.local.`; all of it on this PC.
- Expect: the first asks PROXY for a tunnel to that name and nothing more: no token, no path. The next two ask nothing of PROXY. On this PC PROXY gets nothing.

**T-MCP6-23 After the sign-in, two addresses and no more**
- Proves: A5, K3, A1 (when it comes back from the key store).
- Where: (c).
- Do, on SIGNED: FS's next 401 names FS2 for its details, and its details name FS2 now; FA's details name FS2 for tokens; a renewal's answer holds `token_endpoint` and `issuer` of FS2. Then a renewal, another renewal, a sign-out.
- Expect: both renewals and the news go to the addresses from the sign-in. Nobody asks for any details again, and FS2 gets nothing.
- Row: the kept value's token address is changed in KS to `http://10.0.0.1/` or to `https://u:p@evil.example/`, with a right hash. Expect: no request there; it counts as "any other answer" (T-MCP6-29), and the sign-in stays.
- Plant: each 401 begins the finding again.

## Part 4: using it (section 5)

**T-MCP6-24 The token is on each request, and nowhere else**
- Proves: U1, S2 and S3 of MCP2.
- Where: (c).
- Do, on SIGNED with a further header: read a list of three pages, call, let FS answer with a stream, end the connection; then a renewal, and the same connection goes on. Rows: FS redirects a reading to another path of its own; to FS2; to another port. An older service with a session.
- Expect: each request to FS carries the newest token that was there when it went out, once, as `Authorization: Bearer`, also the one that ends a session. Another path of the same address gets it. FS2 and the other port get nothing: `movedTo`. FA never gets the access token but at a sign-out. The further header goes along as before, and never to FA.
- Plant: the connection keeps the token it began with.

**T-MCP6-25 When it is renewed**
- Proves: U2, U8.
- Where: (c): a pure table on the rule, and three rows live with CLOCK.
- Rows, life and what is left: 3,600 s with 31, 30, 29; 40 s with 21, 20, 19; 3,600 s with -5; no end given, after ten years; CLOCK was set back by an hour, and forward by a day; FA gives a life of 0.
- Expect: no, no, yes; no, no, yes; yes; no; no and yes. With a life of 0 the new token is used once for the request that waited, and there is one renewal for each request and no circle. Nobody asks FA without a request: CLOCK goes on by a day, and FA got nothing.
- Plant: 30 seconds hold for short lives too, so a token of 20 seconds is renewed for every request.

**T-MCP6-26 One renewal for all, and Stop doesn't end it**
- Proves: U3, K6, and that the list's lock isn't held while FA is asked.
- Where: (c).
- Set-up: SIGNED, the token has ended, FA holds the renewal back and refuses a renewal token that it gets twice.
- Do: CH1 and CH2 each look up and call at once, ten requests in all. Stop CH1. While FA holds back: list the servers, turn another server off, use FS2's tools. Then FA answers. Then CH1 uses FS again.
- Expect: FA gets one renewal. CH1's calls end at once as `stopped`, and never reach FS. The others don't wait. After the answer CH2's requests go out with AT2, each once, and CH1's new use takes AT2 without a further renewal, also when CH1 was the one who began it.
- Row: the limit for connecting and reading a list ends while FA still holds the renewal back. Expect: `signInNotReached`, not `startTimedOut`, and the renewal goes on.
- Plant: the renewal belongs to the request that began it.

**T-MCP6-27 What a renewal sends and what it keeps**
- Proves: U4, K4.
- Where: (c).
- Rows: a client without a secret; with one, in each way; a new renewal token; none; an empty one; fewer rights; no rights; the right that a 403 named is waiting.
- Expect: the request has the renewal token, the client and the same `resource` to the letter, and no rights. Without a new renewal token the old one is kept and works for the next renewal. Without rights the old ones stay; with fewer, `rights` shows them. `signedInAt`, `host` and the fingerprint don't change.
- Plant: an answer without a renewal token leaves none.

**T-MCP6-28 Races with a renewal**
- Proves: K6, K7, O2, O3, O4, S10. What matters most.
- Where: (c). FA holds a renewal back. Then the action, then FA answers with AT2 and RT2.

  | The action | Afterwards |
  |---|---|
  | Sign out | returns at once; KS has nothing; FA is told RT2 and not RT1 (and where the renewal fails instead, at most once of anything); the request that waited isn't sent |
  | the server is deleted | the same, and no entry comes back |
  | a new sign-in is finished | KS has only the new one; AT2 goes nowhere; FA isn't told of any |
  | an outside change that takes `signIn` away is accepted | KS has nothing; FA is told nothing |
  | the server is turned off | AT2 and RT2 are kept; the request isn't sent; turned on again, AT2 works |
  | the server gets another name | AT2 and RT2 are kept |
  | a held change of this server comes | AT2 and RT2 are kept |
  | CONN ends | the request isn't sent; the next start is a row of T-MCP6-4 |

- Each once with the old place P1 and once with P2, and once with a KS that refuses the write (K7).
- Plant: the renewal writes without asking whether the entry still names its places.

**T-MCP6-29 How a renewal can end**
- Proves: U5, U8, `signInNotReached`, part 8.
- Where: (c), one table. Each row with a token that has 10 seconds left, with one that has ended, and with a 401 that began it. Two requests wait in each.
- Rows: `invalid_grant`, `invalid_client` and `unauthorized_client`, each with 400 and with 401; `invalid_request`; `temporarily_unavailable`; 429; 500; `invalid_grant` with 200, 403 and 500; `invalid_grant` as plain text with 400; a kept token address that no longer passes A1; nobody listens; no answer in time; a redirect; a web page; the connection breaks after FA has used RT1 up.
- Expect for the first three kinds: both tokens are gone from KS, `again`, `signInAgain` for both requests, and the next use asks neither FA nor FS. The registration stays after `invalid_grant` only (T-MCP6-11).
- Expect for all others: KS is unchanged. With 10 seconds left AT1 is used and the request works. Else both get `signInNotReached`, and the next use tries again. After the last row that try ends in `again`.
- Row: the clock began the renewal, and a request that got a 401 meanwhile waits for it too; FA answers 500. The first goes out with AT1. The second isn't sent again and gets `signInNotReached`.
- Expect everywhere: no MAYHAVE. FA gets one request for each renewal, never a repeated one.
- Plant: a 500 deletes the sign-in.

**T-MCP6-30 A 401, and the one call that goes out twice**
- Proves: U6, S4 and C1 of MCP2, C2 of MCP2, part 8. What matters most.
- Where: (c). SENT counts the calls that FS read.

  | What FS and FA do | SENT | Result |
  |---|---|---|
  | 401, a renewal, then the answer | 2, the same body to the byte, the second with AT2 | the result |
  | 401 twice | 2 | `signInAgain`; the tokens stay; the next use renews once more and can work |
  | 401, and AT2 is there by now from another chat's renewal | 2, no renewal | the result |
  | two calls of two chats get a 401 for AT1, the second when AT2 is there | 2 each, one renewal | both results |
  | 401, and no renewal token | 1 | `signInAgain`, and the sign-in has ended |
  | 401, FA isn't reached | 1 | `signInNotReached` |
  | 401, a renewal, the second one breaks off; 500; its time is over | 2 | that fault, **with MAYHAVE** |
  | 401, a renewal, then 403 | 2 | T-MCP6-31's fault, without MAYHAVE |
  | 401, and while FA holds back: Stop; the server is turned off; signed out; deleted | 1 | never sent again |
  | no 401 but 500, 503, a break, a redirect to its own host | 1 | as in MCP2, never twice |
  | 401 at the first message, at a page of the list, at the end of a session | | once more each, then as above |

- Expect also: the same for an older service with a session. A call that waited for a renewal before it went out is sent once.
- Plant: a loop that renews until FS is content; or a call that broke off after the renewal says that it surely didn't run.

**T-MCP6-31 A 403, and a 401 without a sign-in**
- Proves: U7, S5, part 8, section 9 (MCP2 part 10).
- Where: (c), one table.
- Rows: SIGNED and a 403 with `insufficient_scope` and two rights; the same without a right; with an empty one; a 403 without a challenge; with another error; a right with an escape code and U+202E. Without a sign-in and without a key, a 401: without a challenge; with one; with `invalid_token`. With a key in `X-Api-Key`, a 401. With a key in `Authorization`, a 401 that offers a login.
- Expect: `needsMoreRights`; `notPermitted` for the next four; the last of the first group shows no escape code. `needsSignIn` for the four without `Authorization`, the one with the key in `X-Api-Key` included; `wrongKey` for the last. FS gets each request once, FA nothing. No MAYHAVE. Each sentence is the one of part 8, with the server's name and nothing of the server's words.

**T-MCP6-32 An ended sign-in asks nobody**
- Proves: U8, K5.
- Where: (c).
- Rows: after `invalid_grant`; after a 401 with no way to renew; a token that ended and had no renewal token; each again after a new CONN.
- Expect: a look-up, a call and a refresh give `signInAgain`; FS and FA get nothing. A new sign-in works, and after `invalid_grant` it uses the same registration.

**T-MCP6-33 No secret comes back out**
- Proves: U9, W3, part 10 of MCP2, S2 and S3 of MCP3. What matters most.
- Where: (c).
- Do: a whole way: registration with CSECRET, exchange, use, renewal, use, 401, a second sign-in, sign-out. FS repeats the token it got, the one before it, and CSECRET in a result, an error, a tool's name and its description, once across the place where a text is cut, and once with an escape code inside. FA repeats CODE, VERIFIER, CSECRET, RT1 and the whole request in every error it can give, at registration, in the browser's answer, at the exchange and at a renewal. The log stands at its finest level for every library, through the same setting that the daemon reads.
- Expect: MASK in place of each, AT1 too while AT2 is in use, and no half of one at a cut. The log holds none of them, no `Authorization` line, no STATE and no link; it does hold svapna's own line that a sign-in began and ended, with the server's id. What isn't secret (the issuer, the rights, the client's id) isn't blanked out of a result.
- Plant: one each: `rmcp` is let through at the finest level; only the newest token is blanked out.

**T-MCP6-62 Blanking out in one pass** (c): a result of many thousand short strings with 100 remembered secrets is done in far less than one pass for each secret needs. Of values inside one another the longest is hidden whole; two side by side are both hidden; the name of a field too; a token that came with a renewal during the connection at once; a value of 7 characters stays. Plant: the shorter value is blanked out first and leaves the rest of the longer one.

**T-MCP6-64 An old use after a new sign-in** (c): a use of the old sign-in waits for FS or FA while a new sign-in is finished, and then ends in a 401 or `invalid_grant`: the new one stays `done`, and other chats use it. Plant: the old use says `again` for the server, whichever sign-in it had.

## Part 5: signing out (section 6)

**T-MCP6-34 Signing out**
- Proves: O1, O2, K1.
- Where: (c).
- Rows: a renewal token and an access token; only an access token; ended tokens; no sign-out address; FA answers 200, 400, 503, a redirect; FA never answers; FA isn't there; the client has a secret; KS can't be read; KS refuses to delete; the server is off.
- Expect, at once and without waiting for FA: LIST has no `signIn`, both places are empty, the fingerprint is new, the connections are ended, a running call gets its fault with MAYHAVE, the saved tools are gone. Then FA gets one request, with the renewal token if there is one, else the access token, its kind, and the client in its way; it gets none without an address, and none if KS couldn't be read. Nothing is repeated, whatever it answers. Where KS refused, the user is told by `keysLeft`, as for a key, and the next start tries again. A use afterwards is `needsSignIn` and sends no token.
- Plant: signing out waits for FA, or fails when FA does.

**T-MCP6-35 What signs out, and what doesn't**
- Proves: O3, O4, K5, K6 of MCP1.
- Where: (c), one table: is the sign-in gone, and was FA told?

  | The change | Gone | Told |
  |---|---|---|
  | in the app: deleted; a key in `Authorization`; a further header `authorization`; the key's header renamed from `X-Api-Key` to `Authorization` | yes | yes |
  | in the app: another path; another "?" part; another host | yes | yes |
  | in the app: another name; the "all projects" tick; another further header; a key in `X-Api-Key`; off; on | no | no |
  | in the app: the URL's tick changed, with the same whole URL entered again | no | no |
  | outside, accepted: `signIn` taken away; the server removed; a key in `Authorization` added in its place | yes | no |
  | outside, accepted: another path, `signIn` left | yes, at the next read | no |
  | outside, still held; outside, then "Put it back" | no | no |

- Expect also: where it stays, the next use sends AT1, and the edit's answer to the window holds no id of a place.
- Plant: an edit of the name writes the entry without `signIn`.

**T-MCP6-59 Another address from outside, while the sign-in is in use** (c): LIST gets another address with `signIn` left in, and the user accepts it, while a connection uses the sign-in, or its renewal is in memory only because KS refuses it, for good or until then: `needsSignIn`, no token at the new address, no request to the old one or to FA, and both places empty. Plant: only the ids of the places say which sign-in is in use.

## Part 6: the daemon (sections 7 and 8)

**T-MCP6-36 Only the app can ask for it**
- Proves: section 7, C1 of P2.4.
- Where: (d), joined to the case that tests the other methods from inside the agent job.
- Do: PROBE sends `signIn`, `cancelSignIn`, `signOut` and `list`, with right ids, with wrong ones and with a broken body, while A's sign-in waits. Then PROBE asks the callback port without STATE.
- Expect: the caller-refused error each time, the same for right and wrong ids. Nothing changes, A's sign-in can still be finished, and PROBE has seen neither link nor state. The port says 404.
- Plant: the check is missing for `list`.

**T-MCP6-37 Who may be signed in**
- Proves: S1, section 7, MCP1's "Refusals".
- Where: (d).
- Rows: a program; a server that is off; a key in `Authorization`; a further header `Authorization`; a server of another project; an unknown one; a held change of this server; a held change of another one; an unreadable list. Each with `signIn`, and with `signOut` on a server that is signed in.
- Expect of `signIn`: `notAService` for the program, `hasKey` for the two with `Authorization`, `unknownServer` for the one that is off, of another project or unknown, `toolServersHeld` and `toolServersUnreadable`; only with the held change of another server it works. FS and FA get nothing in the refused rows. Of `signOut`: an unknown server is refused; an off one is signed out; during a held change of this server it works, and the held change is still there and can't bring the sign-in back when it is accepted; with an unreadable list it is refused, and nothing is emptied. `cancelSignIn` without an attempt answers and does nothing.

**T-MCP6-38 What every window sees, step by step**
- Proves: section 7 (`signIn?`, its states, `listRead`, the link), S6, S7a, K4.
- Where: (d). Windows A and B; B connects anew in the middle. One walk.
- Do and expect, as `toolServers.list` gives it to both, each step told once by `toolServers.listRead`:

  | Step | `state` | Also |
  |---|---|---|
  | added, FS says 401 | `needed` | no `link`, no `fault` |
  | A presses, FA holds back | `finding` | |
  | FA answers | `waiting` | `host`, `link`, in A, B and the new B alike; only A's request is answered with the link |
  | B presses | `finding`, `waiting` | another link; A's old one is dead |
  | BROWSER denies | `needed` | `fault`: `signInDenied`, its sentence, FA's words apart |
  | A presses | `finding` | the `fault` is gone |
  | BROWSER says yes, FA holds the exchange back | `finishing` | no `link` |
  | FA answers | `done` | `host`, `signedInAt`, `renews`, `rights`; then the tools are read |
  | a 403 names a right | `done` | `needsMore` |
  | KS can't be read | `unavailable` | and `done` again afterwards |
  | FA says `invalid_grant` | `again` | |
  | the daemon starts again | `again` | no `fault` |
  | a key in `Authorization` is entered | absent | |

- Expect also: with no renewal token `renews` is false. A program, and a service that never said 401, have no `signIn`. After a start with a saved failure from FS, `needed` is there without a new request, also when the saved file was written by today's svapna with `needsBrowserLogin`. Turning the server off while A waits ends the attempt, without a `fault`.
- Plant: the state goes to the window that pressed only.

**T-MCP6-39 What the view holds of outside text**
- Proves: section 7 (limits), section 8 (words apart), B2 of MCP5, U9.
- Where: (d).
- Rows: 101 rights; a right of 300 characters; rights with an escape code, U+202E and `<b>`; a host in other letters; FA's error words of 5,000 characters with MARK, control characters and CODE at place 3,995; words that say "svapna: sign in at evil.example".
- Expect: at most 100 rights of at most 256 characters; the host as `xn--`; the words at most 4,000 characters, in their own field, with MASK and without control characters; svapna's sentence is one of its own and has no MARK. No answer holds a place's id or anything else of the kept value.

**T-MCP6-40 What the chat and the agent are told**
- Proves: section 7 (`OutsideLine.signIn`), section 8's table, D4 and D5 of MCP5, MCP3 F3.
- Where: (d), one table with Tt, each row a CALL, and a FIND where it says so.

  | What happens | `how` | `sent` | `signIn` on LINE | `fault` on LINE |
  |---|---|---|---|---|
  | no sign-in | `notSent` | no | the server | `needsSignIn` |
  | it has run out; 401 twice | `notSent` | no | the server | `signInAgain` |
  | a 403 with a right | `failed` | yes | the server | `needsMoreRights` |
  | a 403 without | `failed` | yes | absent | `notPermitted` |
  | the renewal wasn't possible, by the clock and after a 401 | `failed` | no | absent | absent |
  | another fault, such as a tool that isn't there | as before | | absent | absent |
  | 401, a renewal, the result | `done` | yes | absent | absent |
  | FIND over four servers: no sign-in, one that has run out, one that isn't reached, one that works | `lookup` | no | the first two, in the list's order | absent |

- Expect: the agent and DETAIL's `fault` have the same sentence, the one of part 8 to the letter, without "you" and without "may have run". The lookup names all three that failed and still gives the last one's tools. MARK, from FS's 401 and 403 and from FA's errors, is in no model request and not in LINE. The page's own faults never reach the agent. The line is the same after a restart. The number for Discard counts a call that went out twice as one.
- Plant: a call that went out twice has two lines or counts twice.

**T-MCP6-41 Allowed tools, a renewal and a new sign-in**
- Proves: K1, O1, M1 and V1 of MCP4, `sign.againAsks`.
- Where: (d).
- Set-up: REMEMBER for a tool of SIGNED.
- Do: call; a renewal and a call; a call with a 401 and a renewal; a new sign-in and a call; REMEMBER again; sign out and in again, and a call. And once: a card waits while a new sign-in finishes, then ONCE.
- Expect: no card for the first three. A card after the new sign-in and after the sign-out, which says that the server was changed. A rule that blocks goes on blocking through all of it. The waiting card's answer sends nothing: `changedWhileWaiting`.
- Plant: a renewal changes the fingerprint.

**T-MCP6-42 Secrets of a sign-in in everything the agent reads**
- Proves: U9, S3 of MCP3, W3 in the daemon's own log.
- Where: (d).
- Set-up: SIGNED, and a second server of the project, signed in and off. CH1 runs a command that prints AT1, AT2, RT2 and the second server's token; the agent writes AT2 into an input, a query and a tool's name.
- Expect: MASK in the command's output, the results, the cards, LINE, DETAIL and the log. The daemon's own diagnostics file at its finest level has none either, and its level can't be set so that it does.
- Plant: only servers that are on are blanked out.

**T-MCP6-43 The wire**
- Proves: section 7 (allow-lists, version).
- Where: (d) and (w), joined to T-MCP5-43.
- Expect: the three methods are on both allow-lists, the version is one higher, `needsBrowserLogin` is nowhere, and absent fields are left out and not sent as null.

**T-MCP6-44 The numbers the user gets**
- Proves: S2, S7, S8, S9, A3, A4, U2, O2, S3's 10 tries.
- Where: (c), a pure row beside T-MCP2-49.
- Expect of the normal `Limits`: finding 30 seconds; waiting 10 minutes; one connection to the port 5 seconds, 64 KB, 8 at once; an answer 30 seconds and 1 MB; the exchange 30 seconds; the news of a sign-out 10 seconds; renewing at 30 seconds left; 10 ports; 3 redirects.

**T-MCP6-60 A call before any sign-in** (d): the first row of T-MCP6-40 by itself, for the normal run: at a server without a list, `notSent` with `needsSignIn`, and `signIn` names the server. Plant: only a server with a list gets the field.

## Part 7: the window (section 7, the approved pictures and words)

This part can be automated without the rest of the file. What it needs:

- **The tests.** The window's own tests, in the test program that holds T-MCP5-44 to 88, with its made-up daemon, which answers as the protocol says. No real daemon, browser or clipboard. The cases are one table each where they can be.
- **The words** are those of [mcp6-sign-in-words.md](mcp6-sign-in-words.md), to the letter; `sign.needed` and the like are its keys. The daemon sends the sentences under "When a sign-in fails" and those marked `daemon.` whole, in `text`; the window shows them and builds none of them itself.
- **The [approved pictures](https://claude.ai/artifact/UhHcN2Y7qSL9mr7Dhn8B3a)** win over the words where both speak. What they show is written out in the cases.
- **The server of the cases** is "Team wiki", a service at `https://wiki.example.com/mcp`, which signs in at `login.example.com`. "Acme Tracker" (a service with 42 tools) and "Files helper" (a program) stand beside it and have no `signIn`.
- **What the window gets for a server** is `signIn?`, with `state` (`needed`, `finding`, `waiting`, `finishing`, `done`, `again`, `unavailable`), `host?`, `signedInAt?`, `renews`, `rights?`, `link?` (only in `waiting`), `needsMore?` (rights) and `fault?` (the kind, svapna's sentence, the service's own words). The list is read again at each `toolServers.listRead`. The exact names are those of the protocol's types.
- **What the window sends:** `toolServers.signIn`, `cancelSignIn`, `signOut`, each `{ projectId, serverId }`. Only `signIn` answers with something: `{ link?, host? }`.

**T-MCP6-45 The page in every state**
- Proves: section 7 ("How it looks"), `page.signIn`, `page.signInOne`, `sign.*` of the page, B7 of MCP5.
- Where: (w), one table. The row is closed; below its name stands "Service · wiki.example.com", then:

  | `signIn` | Text, in this order | Buttons | Top line, after "3 MCP servers." |
  |---|---|---|---|
  | `needed` | `sign.needed`, `sign.orKey` | Sign in | 1 needs a sign-in. |
  | `finding` | `sign.finding` | Cancel | 1 needs a sign-in. |
  | `waiting` | `sign.waiting`, the host in bold | Open again, Copy link, Cancel | 1 needs a sign-in. |
  | `finishing` | `sign.finishing` | Cancel | 1 needs a sign-in. |
  | `done` | "18 tools, read today at 17:40." as for any server | none | nothing |
  | `done` with `needsMore` | the line on its tools, `sign.more` with the rights in the code font, `sign.againAsks` | Sign in again | 1 needs a sign-in. |
  | `again` | `sign.again`, `sign.againAsks` | Sign in again | 1 needs a sign-in. |
  | `unavailable` | `sign.unavailable`, in red | none | 1 has a problem. |
  | `done`, and the server is off | `sign.off` | none | nothing |
  | `needed`, and the server is off | as an off server today | none | nothing |
  | absent | as today | none | nothing |

- Rows for the top line: three servers that need one, in three different states: "3 need a sign-in."; one that needs one beside one with a real fault: both are said, and each counts once.
- Expect also: only `unavailable` is red here, none of the others. The switch and Edit stay in every state. Cancel sends one `cancelSignIn` and stays until the state changes. "Sign in" and "Sign in again" send one `signIn`.
- Plant: a server that is signing in leaves the count, so the page says that all is well.

**T-MCP6-46 A sign-in that failed**
- Proves: section 8's list for the page, "After a failed sign-in, its sentence takes the place …", the pictures of part 5.
- Where: (w), one table; that the daemon sends these sentences is checked in (c), in the cases that bring each fault about.
- Rows, `needed` with each `fault`: `noSignIn`; `noRegistration` with words; `unsafeSignIn` with each of the five reasons; `signInServerNotReached`; `asksTooMuch`; `signInDenied` with words and without; `signInTimedOut`; `signInFailed`, also with the sentence for "no free port"; `signInNotStored`; `signInChanged`; a kind that the window doesn't know. And `again` with a `fault`, and `done` with `needsMore` and a `fault`.
- Expect:
  - The daemon's sentence in red, in place of `sign.needed`, which isn't there. No code of a kind is shown, also for the unknown one.
  - For `noSignIn` and `noRegistration`: no `sign.orKey`, and the link "Try again" in place of the button. For all others: `sign.orKey` and "Sign in". With `again` and with `needsMore`: `sign.againAsks` and "Sign in again", and no `sign.orKey`. Each of them sends one `signIn`.
  - The service's words stand below the sentence, set apart by a line at the side, in the code font, under "These are login.example.com's own words. svapna hasn't checked them." Without words none of that is there.
  - The server counts as "needs a sign-in" and not as a problem.
  - With the next press the sentence and the words are gone.
- Plant: the service's words follow svapna's sentence in the same line.

**T-MCP6-47 The link is opened once, by the window that pressed**
- Proves: S6, "The window that pressed opens the link once".
- Where: (w). What opens a link is made up and counts; so is the clipboard.
- Rows and how often the link is opened by itself:

  | Row | Opened |
  |---|---|
  | the answer to `signIn` has a link | 1 |
  | then the same `waiting` comes by `listRead`, twice | still 1 |
  | the answer has no link | 0 |
  | this window didn't press, and sees `waiting` with a `link` | 0 |
  | the connection to the daemon is lost and comes back while it waits | still 1 |
  | the window is opened while it waits | 0 |
  | the user left the page before the answer came | 1 |
  | "Sign in" is pressed twice quickly | 1, and one `signIn` |
  | another window pressed after this one: this one's answer comes without a link | 0 |
  | the link is `javascript:`, `file:`, or `http:` to another host than this PC | 0 |

- Expect also: "Open again" opens the link of the newest state, once for each press. "Copy link" puts the whole link, 8,192 characters too, on the clipboard and says that it did. When opening or copying fails, the page says so and both buttons stay. The link is never shown as text or as an address inside the page, and it is in no store that outlives the page and in no log.
- Plant: each `waiting` state opens the link.

**T-MCP6-48 Focus and reading out**
- Proves: "The focus goes from …", "Each change of the state is read out once".
- Where: (w).
- Rows: "Sign in" pressed by keyboard, then `finding`, `waiting`, `finishing`, `done`; the same and then a fault; the same from "Sign in again" with `needsMore`; Cancel by keyboard in each of the three steps; the user moved the focus to another row meanwhile; the states change because another window pressed; the same state is read again.
- Expect: in `finding` the focus isn't lost (it is on Cancel); in `waiting` it is on "Open again"; at the end on the row's button, and where the row has none any more, on the row itself. Where the user moved the focus, or never pressed here, it isn't touched. Each new state's text is read out once, politely, and not again when the same state comes again. Each button's name for a screen reader holds the server's name.
- Plant: `listRead` draws the row anew and the focus falls to the page's start.

**T-MCP6-49 The details, and signing out**
- Proves: O1, `sign.title` to `sign.outAsk`, `del.text`, `rights`, B9 of MCP5.
- Where: (w). The row is open.
- Expect, in a part "Sign-in" between "URL" and "Shows in": `sign.done` with the host and the day; `sign.kept`, then `sign.renews` with `renews`, else `sign.runsOut`; `sign.rights` with the rights in the code font; the button "Sign out".
- Rows: no `rights`; 100 rights; `again`; `unavailable`; off; no sign-in at all. Expect: no line on rights; all 100 can be reached; "Sign out" is there whenever something is kept, for an off server too; no part "Sign-in" without a sign-in.
- "Sign out" opens `sign.outAsk` below itself, with "Sign out" and "Cancel", Cancel focused, and the first button off meanwhile. Esc and Cancel send nothing and give the focus back. Yes sends one `signOut`, also when pressed twice. A refusal is said in words and the question stays. Signed out or deleted by another window meanwhile: the question goes, without an error.
- The Delete question has the words of `del.text`.
- Plant: a server that was signed out elsewhere shows the daemon's refusal as an error.

**T-MCP6-50 The form**
- Proves: O3, `form.keyHelp`, `form.signedIn`, B1 and B5 of MCP5.
- Where: (w).
- Rows: Add; Edit of a server without a sign-in; Edit of a signed-in one; only its name changed; a key typed and removed again; a sign-in that finishes, and a sign-out, while the form is open.
- Expect: `form.keyHelp` under the key's field always; `form.signedIn` with the host above it only for a signed-in server. Save sends the fields of today and nothing about the sign-in, neither an id nor a flag. In the last row Save gets `outOfDate`: what was entered stays, and the page says what happened as in T-MCP5-65. Nothing typed leaves the form before Save (T-MCP5-58).

**T-MCP6-51 The lines in a chat**
- Proves: section 7 (`OutsideLine.signIn`, `OutsideLine.fault`), the words of "In a chat", the pictures of part 6.
- Where: (w), one table. Each line is a `toolResult` with `outside`:

  | `how` | `fault` | `signIn` | The line | "Open MCP servers" |
  |---|---|---|---|---|
  | `notSent` | `needsSignIn` | Team wiki | `line.needsSignIn` | yes |
  | `notSent` | `signInAgain` | Team wiki | `line.signInAgain` | yes |
  | `failed` | `needsMoreRights` | Team wiki | `line.needsMore` | yes |
  | `failed` | `notPermitted` | absent | `line.notPermitted` | no |
  | `failed` | absent | absent | "Failed: search_pages on Team wiki", as today | no |
  | `notSent` | absent | absent | as today (T-MCP5-79) | no |
  | `lookup`, with a query | absent | one | "Looked for an MCP tool: “release steps” · " and `line.lookupSignIn` | yes |
  | `lookup`, without one | absent | two | "Looked for MCP tools · " and `line.lookupSignIns` | yes |
  | `failed` | a kind that the window doesn't know | absent | as without `fault` | no |

- Expect also: the lines of calls are red, those of lookups aren't. The tool's name is in the code font. Opened, each shows svapna's sentence from `chat.toolResult` and no heading for the server's words, since there are none. Two such lines never become a group.
- "Open MCP servers" opens the page of this chat's project with the first server of `signIn` in view, and Back leads to the chat. When that server is gone, the page opens at its top. Nothing is opened in the browser, and no `signIn` is sent.
- Plant: a call that lacked a right reads "It needs a sign-in".

**T-MCP6-52 Outside text stays text**
- Proves: "Names of rights and hosts are outside text", B2 of MCP5.
- Where: (w).
- Rows: `<b>x</b>`, `[a](https://evil.example)`, a bare address, U+202E, U+200B, a Cyrillic letter in a Latin word, 256 letters without a space, a line end; in a right, in `needsMore`, in `host`, in the service's words.
- Expect: text only; the odd letters as codes, also in what is read out and in buttons' names. Nothing becomes a link, markup or a picture, and no line gets wider than its row.
- Plant: the host in the live text for screen readers is the raw one.

## Part 8: the look at the real app

**T-MCP6-53 The worst cases, in a real browser engine**
- Proves: the process's rule on worst cases, "How it looks".
- Where: (look), on made-up data.
- Rows: 720x480, double-size text, light and dark; a server's name of 64 letters; a host of 253 characters; 100 rights of 256 characters; FA's words of 4,000; 100 servers, 20 of which need a sign-in and one is waiting.
- Expect: "Sign in", "Open again", "Cancel", "Sign out" and the questions' buttons can be seen or reached by scrolling the page down only. Nothing runs out of its row. The screens are compared with the approved pictures, whose own worst cases are 720x480 with double-size text.

**T-MCP6-54 A long link, by hand, once**
- Proves: section 10, last paragraph, S6.
- Where: (look), against FS and FA on this PC. The one case with the PC's own browser, since section 10 asks for it: no account, no real service, and only with the user's word.
- Rows: links of 2,000, 4,000 and 8,192 characters, by the press and by "Open again", and by "Copy link".
- Expect: FA gets the whole link each time, its last field too. If Windows cuts it, the limit of S6 comes down to what works.

---

## Older cases that change

| Case | Change |
|---|---|
| T-MCP2-19 | its first row holds only until the user presses; T-MCP6-7 goes on from there |
| T-MCP2-20 | `needsBrowserLogin` becomes `needsSignIn`. Without an `Authorization` header every 401 is `needsSignIn`; with one it stays `wrongKey`, also when a login is offered. A 403 without a sign-in stays `wrongKey` |
| T-MCP2-42 | the row 401 has no sign-in there; with one, T-MCP6-30 |
| T-MCP2-46 | a further row: no key and a sign-in |
| T-MCP2-49 | T-MCP6-44 beside it |
| T-MCP1-02, T-MCP5-43 | three more methods, a higher version |
| T-MCP5-25 | the rows of T-MCP6-40, with `fault` |
| T-MCP5-44, 47 | a server that needs a sign-in isn't a problem; the new words of the delete question |

## From the spec to the cases

| Line | Cases |
|---|---|
| W1, W2 | 7, 9, 16, 20 |
| W3 | 33, 42 |
| K1 | 1, 3, 41 |
| K2 | 2 |
| K3 | 1, 17, 23 |
| K4 | 1, 3, 4, 5 |
| K5 | 5, 35, 59, 66 |
| K6, K7 | 28; 6, 28, 68 |
| S1 | 37 |
| S2 | 7, 8, 9, 21, 56 |
| S2a, S2b | 55, 63; 57, 63 |
| S3 | 7, 11 |
| S4, S5 | 10, 31 |
| S6 | 12, 38, 47, 54 |
| S7, S7a | 13; 18, 67 |
| S8 | 14, 15 |
| S9 | 16, 17 |
| S10, S11 | 3, 6, 18, 28; 7 |
| A1, A2 | 12, 19, 20, 23; 19 |
| A3, A4, A5 | 20; 17, 21, 22, 61; 7, 23 |
| U1, U2, U3 | 24; 25; 26 |
| U4, U5, U6 | 27; 4, 29; 30 |
| U7, U8, U9 | 31; 29, 32, 64; 33, 42, 58, 62, 65 |
| O1, O2 | 34; 28, 34 |
| O3, O4 | 35, 28 |
| Section 7 | 36 to 40, 43, 45 to 52, 60 |
| Section 8 | 30, 31, 39, 40, 46 |
| Section 10, one test for every request | 20 |

## Lines without a case

- **W1, the library's newest version, its licence and its known faults.** cargo-deny and the pull request do that.
- **"compared in constant time" (S8).** A time can't be measured well on a busy machine. Read in the code, once.
- **A sign-in server on the web with a real certificate (A1, A2), live.** No test may change what Windows trusts. T-MCP6-19 proves the rule, the others the way on this PC; the owner's check with a real service is the first time that both come together.
- **"Nothing else of the service's details" (K3).** T-MCP6-39 sees that nothing of it comes out. What the value holds is read in the code.
- **The real key store, a real browser and a real service in one go.** No test may touch them; the owner's check does. It should also look whether Windows Credential Manager is free of that server's entries after signing out.
- **Another program of the same user takes over the port (S8).** Accepted there. T-MCP6-16 has the row with a code that isn't FA's.
- **The browser keeps the link and the code in its history.** Outside svapna; the code is used up by then.
- **Section 11 and section 9.** Nothing to do, or done by the other cases.
- **The time of a normal run before and after (section 10).** The pull request names it.

## Questions to the spec, answered

All 26 were answered on 1 Jan 2027, in the spec. The cases hold the answers.

1. The chat's line: it carries `fault?`, the kind, beside `signIn`; `signInNotReached` is `failed` without a link; after a 403 the call counts as sent.
2. Signing out during a held change: works like Delete; only an unreadable list refuses it (O1).
3. A service that connects without a sign-in and refuses the call: svapna goes on with the 401 it remembers (S2).
4. Secrets in `resource`: never the "?" part; where a hidden path would go along, `noSignIn` (S2, S2b).
5. Which `resource` names this server: its own address or a parent by whole parts of the path, same scheme, host and port, no "?" part (S2).
6. Which fault when: as the cases' tables say; no free port is `signInFailed` with its own sentence; held or unreadable at the end is `signInChanged` (S7, S10).
7. `invalid_scope`: the next press leaves out `offline_access` and the rights of S5; if none was added, `signInFailed` with the service's words (S4).
8. A place that is also another value's id: `badEntry` (K2).
9. Turning the server off stops its sign-in (S7a, S10).
10. A failed renewal: each request goes by its own reason, the clock or a 401 (U5).
11. `invalid_grant` and its kind count only with 400 or 401 (U5).
12. A new token that is over already is used once; a negative life or a text is unusable; one too far off counts until a 401 (U2).
13. Nothing is emptied while the list can't be read; a newer one in memory is used; a kept address that fails A1 is "any other answer" (K4, U5).
14. `signInChanged` goes with the change after; Cancel, a second press, Delete and Off leave no fault (section 7).
15. The list's time ends during a renewal: `signInNotReached` (U3).
16. The browser's answer: neither code nor error is `signInFailed`; a field twice is 404; over 64 KB is closed (S8).
17. Several sign-in servers: the first that publishes its details; a 404 goes on to the next, one that can't be reached is an error (S2). A slash after a bare host makes no difference, with a path the issuer must match exactly.
18. A 401 with a key in `X-Api-Key` stays `needsSignIn` (section 8).
19. Signing out with a key store that can't be read: signed out, and the service isn't told (O2).
20. A new sign-in ends the running calls of other chats: as written.
21. The reasons: `notAService`, `hasKey`, `unknownServer` and MCP1's (S1).
22. Clock, names, proxy and ports are given in code as one value, `Around` (section 10).
23. STATE and the link aren't logged; the lower limit of 8 characters holds for tokens too.
24. `needsMore` counts as needing a sign-in, `unavailable` as a problem (section 7).
25. A saved `needsBrowserLogin` is read as `needsSignIn` (section 8).
26. A cancelled attempt counts as one that didn't succeed, until the daemon ends (S3).

## New questions, from the changed spec

1. **The circle of question 3 is still there for a sign-in that exists.** S2 remembers only a 401, and only until a sign-in. At a service that connects without one, a sign-in that ended by `invalid_grant` (no 401 came), or one that a 403 asked more of, has nothing remembered: "Sign in again" connects, "that works", and nothing happens, while the page goes on asking for it. Assumed in T-MCP6-56: with the state `again` or with `needsMore` the attempt always goes on, with the 403's challenge or the well-known addresses.
2. **Only unclear: a fault beside `again` or `needsMore`.** No picture shows it. Assumed in T-MCP6-46: the fault's sentence, then `sign.againAsks` and "Sign in again".
