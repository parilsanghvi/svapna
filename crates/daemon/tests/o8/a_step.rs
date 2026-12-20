//! The first-mode step alone (F2, F3, F12, F13), and the files this package changes: T-O8-03, 04, 06, 52, 55.

use svapna_agent::ProjectConfigView;
use svapna_daemon_lib::{DefaultNotTaken as Why, FirstMode, NewChatKind as Kind, first_mode};
use svapna_protocol::{
    ChatMode, InvalidParamsReason as Refused, ProjectConfig, ProjectConfigState as State,
};

const MODES: [ChatMode; 3] = [ChatMode::Ask, ChatMode::AcceptEdits, ChatMode::Auto];

fn config(mode: ChatMode) -> ProjectConfig {
    ProjectConfig {
        default_mode: mode,
        ..ProjectConfig::default()
    }
}

/// T-O8-03, 04, 06 (F3, F12, N1, N2): every view the config book can give, by kind and by the shared check's answer.
#[test]
fn t03_every_cell() {
    let mut views = vec![
        (State::Ok, false, Some(ChatMode::Ask)),
        (State::ChangedOutside, false, Some(ChatMode::Ask)),
        (State::Unreadable, true, None),
        (State::Unreadable, false, None),
    ];
    for m in MODES {
        views.push((State::Ok, true, Some(m)));
        views.push((State::ChangedOutside, true, Some(m)));
    }
    let checks = [
        Ok(()),
        Err(Refused::AutoUnavailable),
        Err(Refused::NoticeNotAcknowledged),
    ];
    let recorded = [None, Some(MODES[0]), Some(MODES[1]), Some(MODES[2])];
    for kind in [Kind::Normal, Kind::Onboarding] {
        for (state, exists, current) in &views {
            for acknowledged in recorded {
                for check in checks {
                    let view = ProjectConfigView {
                        state: *state,
                        exists: *exists,
                        hash: None,
                        current: current.map(config),
                        acknowledged: acknowledged.map(config),
                    };
                    let (mode, not_taken) = match (kind, state, current) {
                        (Kind::Onboarding, ..) => (ChatMode::Ask, None),
                        (_, State::ChangedOutside, _) => (ChatMode::Ask, Some(Why::ConfigHeld)),
                        (_, State::Unreadable, _) => (ChatMode::Ask, Some(Why::ConfigUnreadable)),
                        (_, State::Ok, Some(ChatMode::Auto)) => match check {
                            Ok(()) => (ChatMode::Auto, None),
                            Err(Refused::AutoUnavailable) => {
                                (ChatMode::Ask, Some(Why::AutoUnavailable))
                            }
                            Err(_) => (ChatMode::Ask, Some(Why::NoticeNotAcknowledged)),
                        },
                        (_, State::Ok, mode) => (mode.expect("a mode"), None),
                    };
                    let want = FirstMode { mode, not_taken };
                    assert_eq!(first_mode(kind, &view, check), want, "{kind:?} {view:?}");
                }
            }
        }
    }
}

fn read(rel: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(rel)).expect("a repo file")
}

/// T-O8-52, 55 (E1, E5, PR split): A3 M1 and P2.4 M1 name O8 F3, and the notice was raised first.
#[test]
fn t52_amended_specs() {
    const { assert!(svapna_protocol::AUTO_NOTICE_VERSION >= 2) };
    let a3 = read("docs/specs/a3-auto-flow.md");
    assert!(!a3.contains("A new chat still starts in `ask`"));
    assert!(a3.contains("A new chat starts in its project's default mode, as O8 F3 says"));
    let p24 = read("docs/specs/p2.4-tools-permissions.md");
    assert!(p24.contains("(since V2.3, the project's default mode, O8 F3)"));
}
