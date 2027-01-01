//! "Is this text long?" is the same question for every provider (T-C1-16), and Gemini's own measure is today's (T-C1-17).

use serde_json::json;
use svapna_provider::gemini::request::{function_response, request_body};
use svapna_provider::sizes::{ResultSizes, history_tokens, request_tokens, text_tokens};
use svapna_provider::{
    CallRequest, Message, Part, Provider as _, Providers, Role, ToolDeclaration, ToolOutcome,
};

use crate::p13::{H, request, user};

fn thirds(bytes: usize) -> u64 {
    u64::try_from(bytes / 3 + usize::from(!bytes.is_multiple_of(3))).expect("small")
}

#[test]
fn t16_a_text_is_its_bytes_divided_by_three() {
    for (bytes, tokens) in [(0, 0), (1, 1), (3, 1), (4, 2), (1_500, 500), (1_501, 501)] {
        assert_eq!(text_tokens(bytes), tokens, "{bytes}");
    }
}

fn long() -> CallRequest {
    let call = |id: &str, provider| Part::ToolCall {
        call_id: id.to_owned(),
        name: "read_file".to_owned(),
        args: serde_json::Map::new(),
        provider,
    };
    let result = |id: &str, output: &str| Part::ToolResult {
        call_id: id.to_owned(),
        name: "read_file".to_owned(),
        outcome: ToolOutcome::Ok {
            output: json!(output),
        },
        provider: None,
    };
    let hindi = "\u{928}\u{92e}\u{938}\u{94d}\u{924}\u{947} ".repeat(300);
    CallRequest {
        tools: vec![ToolDeclaration {
            name: "read_file".to_owned(),
            description: "Reads a file.".to_owned(),
            parameters: json!({ "type": "object" }),
        }],
        ..request(vec![
            user(&hindi),
            Message {
                role: Role::Model,
                parts: vec![
                    call("call_1", Some(json!({ "functionCall": { "id": "gfc-1" } }))),
                    call("call_2", Some(json!({ "claude": { "id": "toolu_1" } }))),
                    call("call_3", None),
                ],
            },
            Message {
                role: Role::Tool,
                parts: vec![
                    result("call_1", &"a".repeat(1_500)),
                    result("call_2", &hindi),
                    result("call_3", ""),
                ],
            },
        ])
    }
}

#[test]
fn t16_one_history_has_one_size_whichever_model_reads_it() {
    let asked = long();
    let whole = request_body(&asked);
    let history = thirds(whole["contents"].to_string().len());
    let all = thirds(whole.to_string().len());
    for model in ["gemini-helium", "claude-sonnet-5-6", "claude-opus-5-6", "x"] {
        let asked = CallRequest {
            model: model.to_owned(),
            ..asked.clone()
        };
        assert_eq!(history_tokens(&asked), history, "{model}");
        assert_eq!(request_tokens(&asked), all, "{model}");
    }
}

#[test]
fn t16_a_result_is_measured_as_it_is_sent() {
    let asked = long();
    let sizes = ResultSizes::of(&asked.messages);
    let ids = [Some(json!("gfc-1")), Some(json!("call_2")), None];
    for (part, id) in asked.messages[2].parts.iter().zip(ids) {
        let form = function_response(part, id.as_ref()).expect("a result");
        assert_eq!(sizes.bytes(part), form.to_string().len());
    }
    for part in &asked.messages[1].parts {
        assert_eq!(sizes.bytes(part), 0, "only results are measured here");
    }
}

#[tokio::test(start_paused = true)]
async fn t17_geminis_own_measure_is_todays() {
    let h = H::new(vec![]);
    let asked = long();
    let bytes = serde_json::to_vec(&request_body(&asked))
        .expect("json")
        .len();
    assert_eq!(h.provider.estimate(&asked), thirds(bytes));
    let providers = Providers::new(h.provider.clone());
    assert_eq!(providers.estimate(&asked), thirds(bytes));
    assert!(!providers.counts_judged("gemini-helium"));
    assert!(h.requests().is_empty(), "an estimate asks nobody");
}
