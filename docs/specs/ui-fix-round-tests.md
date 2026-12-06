# UI fix round: test cases

Test cases for the UI fix round in [p2.6-app.md](p2.6-app.md#ui-fix-round), written from the spec before reading the code. jsdom computes no CSS, so variants are checked by class name, order, focus and the disabled state; colours, hover and pressed looks are checked by screenshot (`scripts/tests/ui-shots.ps1`).

## U2 button variants

- **T-UI-U2-01** A live shell ask card with Always allow offered: Allow once carries the accent class; Always allow and Deny carry neither accent, primary, danger nor ghost (secondary).
- **T-UI-U2-02** A live init offer: Yes carries the accent class (it is the same choice as Allow once); No does not.
- **T-UI-U2-03** A chat with a live ask card, the composer and the sidebar: Allow once is the only button in the document with the accent class.
- **T-UI-U2-04** A replayed, already-answered ask (folded "Always allowed" line): no button in the document carries the accent class, and Undo carries the ghost class.
- **T-UI-U2-05** An open chat, connected: Send carries the primary class and not accent.
- **T-UI-U2-06** The empty state (no chat open): New chat carries the primary class and not accent.
- **T-UI-U2-07** The key card: Save key carries the primary class and not accent.
- **T-UI-U2-08** The key card after a key is saved while a task is stopped for the key: Continue carries the primary class.
- **T-UI-U2-09** The daemon-stopped card: Restart carries the primary class.
- **T-UI-U2-10** The connection error card: Try again carries the primary class.
- **T-UI-U2-11** The delete-chat card: its buttons in document order are Cancel then Delete; Cancel carries ghost, Delete carries danger, neither carries accent or primary.
- **T-UI-U2-12** The delete-chat card just opened: `document.activeElement` is Cancel.
- **T-UI-U2-13** The delete-chat card just opened, Enter pressed without moving focus: the card closes and no `chat.delete` is sent.
- **T-UI-U2-14** The delete-chat card open, Esc pressed: the card closes and no `chat.delete` is sent (T4).
- **T-UI-U2-15** The delete-chat card open, Delete clicked: exactly one `chat.delete` is sent for that chat.
- **T-UI-U2-16** The delete-chat card open, connection drops: Delete is disabled and Cancel is not; after reconnect no `chat.delete` is sent without a new click (Q22).
- **T-UI-U2-17** The Discard confirmation: Discard carries danger and Cancel carries ghost; neither carries accent.
- **T-UI-U2-18** The Discard confirmation open, connection drops: Discard is disabled and keeps the danger class (Q22).
- **T-UI-U2-19** A queued message: its Edit and Remove buttons carry the ghost class and not accent.
- **T-UI-U2-20** An open task with nothing running: Mark done, Close task and Discard carry no accent class.
- **T-UI-U2-21** `styles.css` gives buttons a hit area of at least 28 px (a min-height or height of 28 px or more on the button rule).
- **T-UI-U2-22** `styles.css` has hover, pressed (`:active`) and disabled (`:disabled`) rules for buttons.
- **T-UI-U2-23** Primary fills with the text colour, accent with the accent colour, danger with the danger colour, and the hover and pressed looks in light, dark and forced colours: checked by screenshot.
