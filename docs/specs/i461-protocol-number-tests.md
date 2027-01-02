# The protocol number in tests (issue 461): test cases

Test agent, 2 Jan 2027. Source: the issue, whose first repair was chosen. A pull request that changes `svapna-protocol` runs that crate's tests whole, but of `svapna-daemon` and `svapna-agent` only the library tests and the static scans (C24.26). So only the tests of `crates/protocol` may write the number. A test elsewhere compares with `svapna_protocol::PROTOCOL_VERSION`.

**T-461-01 No test outside `crates/protocol` compares the protocol number with a written one** [S]
- Steps: read every `.rs` file under `crates/*/tests`, `crates/*/examples` and `app/src-tauri/tests`, but those of `crates/protocol`.
- Expected: none does. Else the test fails and names each place by file and line.
- The folders are really read: `crates/daemon/tests/p1_6/info.rs`, where the fault was, is among the files.
- Mistakes it catches: the number is raised, and a test that isn't run in that pull request still expects the old one.

**T-461-02 What the check finds, and what it lets through** [U]

| Row | Text | Found |
| --- | --- | --- |
| a | `PROTOCOL_VERSION, 99` in an assertion, on one line, and over several lines with a message | yes, at the line of the name |
| b | `["protocolVersion"], json!(99)`; also with `.as_u64(), Some(99)` | yes |
| c | the field `protocol_version` `==` a number; the tests' short name `PROTO` | yes |
| d | the number first: `99, PROTOCOL_VERSION` and `json!(99), …["protocolVersion"]` in an assertion | yes |
| e | a hello, as JSON or as `HelloParams`, with an old number; the same set with `["protocolVersion"] =` | no |
| f | a comparison with `PROTOCOL_VERSION` or `PROTO`; `PROTO + 1`, `PROTO - 1` | no |
| g | a comment line | no |

- The rows don't use the current number, so raising it changes nothing here.
- Known limit: the current number written into a hello isn't found, because it looks like one that is old on purpose.

Runs: both in `crates/protocol/tests/protocol.rs`, which runs with every change of `svapna-protocol`.
