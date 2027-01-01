//! What a window sends and is answered: T-MCP1-01, 08, 27, 46, 51 and 53, and the wire's names.

use std::path::Path;

use serde_json::{Value, json};

use crate::h::*;

/// T-MCP1-01, 08 and T-MCP5-41: the list's shape, every field and none more, and only the project's own servers.
#[tokio::test]
async fn t01_the_list_on_the_wire() {
    let (t, mut a, mut b) = T::new("t01").await;
    let empty = a.list(&t.pa).await;
    let file = empty["status"]["file"].clone();
    let path = file.as_str().expect("a path");
    assert!(crate::h24::same(
        Path::new(path).parent().expect("a folder"),
        t.d.home()
    ));
    assert!(path.ends_with("tool-servers.toml"));
    let hash = empty["status"]["hash"].clone();
    assert_eq!(hash, "missing");
    let want = json!({
        "status": { "state": "ok", "hash": hash, "file": file, "canPutBack": false, "keysLeft": 0 },
        "servers": [],
    });
    assert_eq!(empty, want);

    let one = a
        .add(
            &t.pa,
            &service("GitHub", &format!("{SITE}?team=7"), Some(KEY)),
        )
        .await;
    let args = json!([{ "text": "--token" }, { "secret": { "value": KEY2 } }]);
    let mut ticked = program("Tickets", "npx", &args, ("TOKEN", KEY));
    ticked["allProjects"] = json!(true);
    let two = a.add(&t.pa, &ticked).await;
    let listed = b.list(&t.pa).await;
    let servers = listed["servers"].as_array().expect("servers");
    assert_eq!(servers.len(), 2);
    let [first, second] = [&servers[0], &servers[1]];
    let setup = &first["setup"];
    let want = json!({
        "serverId": one, "hash": first["hash"], "name": "GitHub", "projectId": t.pa,
        "projectFolder": first["projectFolder"],
        "allProjects": false, "on": true, "createdAt": first["createdAt"],
        "setup": {
            "kind": "service", "address": SITE, "addressSecret": false, "header": "Authorization",
            "addressRest": { "valueId": setup["addressRest"]["valueId"], "state": "saved" },
            "key": { "valueId": setup["key"]["valueId"], "state": "saved" },
            "headers": [],
        },
    });
    let mut without_reading = first.clone();
    // The daemon may have tried the address by now.
    if let Some(server) = without_reading.as_object_mut() {
        server.remove("connection");
    }
    assert_eq!(without_reading, want);
    let is_in = |server: &Value, folder: &Path| {
        let shown = server["projectFolder"].as_str().expect("a folder");
        crate::h24::same(shown.as_ref(), folder)
    };
    assert!(is_in(first, &t.w.plain), "{first}");
    for text in [
        &first["hash"],
        &first["createdAt"],
        &setup["key"]["valueId"],
    ] {
        assert!(text.as_str().is_some_and(|t| t.len() >= 20), "{text}");
    }
    let shown = second["setup"]["args"].as_array().expect("args");
    assert_eq!(shown[0], json!({ "text": "--token" }));
    assert_eq!(shown[1]["kept"]["state"], "saved");
    let (name, kept) = env_shown(second);
    assert_eq!((name, &kept["state"]), (json!("TOKEN"), &json!("saved")));
    assert_eq!(listed["status"]["file"], file);

    let others = b.list(&t.pb).await;
    let ids: Vec<&Value> = others["servers"]
        .as_array()
        .expect("servers")
        .iter()
        .map(|s| &s["serverId"])
        .collect();
    assert_eq!(ids, [&json!(two)], "only the one for all projects");
    let ticked = &others["servers"][0];
    assert!(is_in(ticked, &t.w.plain), "where it was added: {ticked}");
    let entry = svapna_daemon_lib::gemini_entry(t.d.home()).expect("entry");
    let model_key = t.ks.entries();
    let model_key = model_key.iter().find(|(name, _)| *name == entry.user);
    assert_eq!(model_key.map(|(_, key)| key), Some(&t.d.key), "N3");
    t.swept(&[&a, &b], &[KEY, KEY2]);
}

/// T-MCP1-27: two windows edit one server and add two at once.
#[tokio::test]
async fn t27_two_windows() {
    let (t, mut a, mut b) = T::new("t27").await;
    let id = a.add(&t.pa, &service("S1", SITE, Some(KEY))).await;
    let base = b.view(&t.pa, &id).await["hash"].clone();
    let moved = service("S1", "https://localhost:4000/mcp", Some(KEY2));
    let edit = |server: &Value| json!({ "serverId": id, "base": base, "server": server });
    assert_eq!(a.done("toolServers.edit", edit(&moved)).await, json!({}));
    let late = b
        .call("toolServers.edit", edit(&service("Mine", SITE, None)))
        .await;
    refused(&late, "outOfDate", "B's save");
    let now = b.view(&t.pa, &id).await;
    assert_eq!(now["name"], "S1");
    assert_eq!(now["setup"]["address"], "https://localhost:4000/mcp");
    let (three, four) = (service("S3", SITE, None), service("S4", SITE, None));
    let (three, four) = tokio::join!(a.add(&t.pa, &three), b.add(&t.pa, &four));
    let _ = a.view(&t.pa, &three).await;
    let _ = a.view(&t.pa, &four).await;
}

/// T-MCP1-46 and T-MCP5-41: the held change of every project, with each project's folder where svapna knows it.
#[tokio::test]
async fn t46_changes_of_all_projects() {
    let (t, mut a, mut b) = T::new("t46").await;
    let one = a.add(&t.pa, &service("S1", SITE, Some(KEY))).await;
    let two = a.add(&t.pb, &service("S2", SITE, Some(KEY2))).await;
    a.read_by_itself(&t.pa, &one).await;
    a.read_by_itself(&t.pb, &two).await;
    let text = t.text();
    let at = text.find("[[server]]").expect("an entry");
    let entry = text[at..].replacen(&one, NO_ID, 1).replace(&t.pa, NO_ID);
    let entry = entry.split("\n[[server]]").next().expect("one entry");
    let text = text
        .replace("\"S1\"", "\"Mine\"")
        .replace("\"S2\"", "\"Else\"");
    t.put(&format!("{text}\n{entry}\n"));
    let _ = (a.told().await, b.told().await);

    let listed = a.list(&t.pb).await;
    let names: Vec<&Value> = listed["servers"]
        .as_array()
        .expect("servers")
        .iter()
        .map(|s| &s["name"])
        .collect();
    assert_eq!(names, [&json!("S2")]);
    let told = b.told().await;
    assert_eq!(told, [listed["status"].clone()], "the event is the status");
    let status = &told[0];
    assert_eq!(status["state"], "changedOutside");
    assert_eq!(status["canPutBack"], true);
    let changes = status["changes"].as_array().expect("changes");
    assert_eq!(changes.len(), 3, "{status}");
    for (id, kind, folder) in [
        (one.as_str(), "changed", Some(&t.w.plain)),
        (two.as_str(), "changed", Some(&t.w.victim)),
        (NO_ID, "added", None),
    ] {
        let change = changes
            .iter()
            .find(|c| c["serverId"] == id)
            .expect("a change");
        assert_eq!(change["change"], kind, "{change}");
        assert_eq!(change["deletesKeys"], false, "{change}");
        assert_eq!(change.get("before").is_some(), kind == "changed");
        assert!(change["after"]["setup"]["key"].get("state").is_none());
        let sides = ["before", "after"].map(|side| change.get(side));
        for of in sides.into_iter().flatten().chain([change]) {
            let shown = of.get("projectFolder").and_then(Value::as_str);
            match folder {
                Some(folder) => {
                    let shown = shown.expect("a folder").as_ref();
                    assert!(crate::h24::same(shown, folder), "{of}");
                }
                None => assert_eq!(shown, None, "{of}"),
            }
        }
    }
    t.swept(&[&a, &b], &[KEY, KEY2]);
}

/// T-MCP1-51, 53: a value without the tick is shown in plain and a ticked one by its id, also in a held change; neither is logged, and a wrong form is refused.
#[tokio::test]
async fn t51_values_with_and_without_the_tick() {
    let (t, mut a, mut b) = T::new("t51").await;
    let (first, second) = ("MARK-51-QaWsEdRfTg", "MARK-51-ZxCvBnMkLp");
    let level = json!({ "name": "LEVEL", "value": { "text": first } });
    let mut server = program("Tickets", "npx", &json!([]), ("TOKEN", KEY));
    let token = server["setup"]["env"][0].clone();
    server["setup"]["env"] = json!([level, token]);
    let id = a.add(&t.pa, &server).await;
    let shown = b.view(&t.pa, &id).await["setup"]["env"].clone();
    let kept = shown[1]["value"]["kept"]["valueId"].clone();
    let saved = json!({ "valueId": kept, "state": "saved" });
    let want = json!([level, { "name": "TOKEN", "value": { "kept": saved } }]);
    assert_eq!(shown, want);
    assert_eq!(t.kept().len(), 2, "KEY and its part 0");

    let before = t.disk();
    for wrong in [
        json!({ "name": "TOKEN", "value": KEY }),
        json!({ "name": "TOKEN", "value": { "text": first, "secret": { "value": KEY } } }),
        json!({ "name": "TOKEN", "value": {} }),
        json!({ "name": "TOKEN", "value": { "secret": KEY } }),
        json!({ "name": "TOKEN", "secret": { "value": KEY } }),
    ] {
        let mut server = program("New", "npx", &json!([]), ("TOKEN", KEY));
        server["setup"]["env"] = json!([wrong]);
        let params = json!({ "projectId": t.pa, "server": server });
        let r = a.call("toolServers.add", params).await;
        assert_eq!(code(&r), Some(-32602), "{r}");
        assert!(!r.to_string().contains(first), "{r}");
    }
    assert_eq!(t.disk(), before);

    let ticked = format!("{{ secret = {kept} }}");
    let text = t.text();
    assert_eq!(text.matches(&ticked).count(), 1, "{text}");
    t.put(&text.replace(&ticked, &format!("\"{second}\"")));
    let status = b.list(&t.pa).await["status"].clone();
    let change = &status["changes"][0];
    let old = json!([level, { "name": "TOKEN", "value": { "kept": { "valueId": kept } } }]);
    assert_eq!(change["before"]["setup"]["env"], old);
    let new = json!([level, { "name": "TOKEN", "value": { "text": second } }]);
    assert_eq!(change["after"]["setup"]["env"], new);
    assert_eq!(change["deletesKeys"], true, "{change}");
    let hash = json!({ "hash": status["hash"] });
    let _ = b.done("toolServers.acceptChange", hash).await;
    assert_eq!(t.kept(), Vec::<String>::new());
    assert!(!logged(&id).is_empty(), "the log is on");
    let log = log_text();
    assert!(!log.contains(first) && !log.contains(second), "logged");
    t.swept(&[&a, &b], &[KEY]);
}

/// The relay's list, the reasons and the generated types.
#[test]
fn t_bookkeeping() {
    use svapna_protocol::{InvalidParamsReason, method};
    let relay = read("app/src-tauri/src/relay.rs");
    let (_, list) = relay
        .split_once("pub const ALLOWED_METHODS")
        .expect("the relay's list");
    let list = list.split_once("];").expect("its end").0;
    for (name, wire) in [
        ("LIST", method::TOOL_SERVERS_LIST),
        ("ADD", method::TOOL_SERVERS_ADD),
        ("EDIT", method::TOOL_SERVERS_EDIT),
        ("SET_ON", method::TOOL_SERVERS_SET_ON),
        ("REMOVE", method::TOOL_SERVERS_REMOVE),
        ("ACCEPT_CHANGE", method::TOOL_SERVERS_ACCEPT_CHANGE),
        ("PUT_BACK", method::TOOL_SERVERS_PUT_BACK),
        ("REFRESH", method::TOOL_SERVERS_REFRESH),
        ("TOOLS", method::TOOL_SERVERS_TOOLS),
    ] {
        let listed = format!("method::TOOL_SERVERS_{name},");
        assert!(list.contains(&listed), "{listed}");
        assert!(wire.starts_with("toolServers."), "{wire}");
    }
    let reasons = read("app/src/generated/InvalidParamsReason.ts");
    for reason in [
        InvalidParamsReason::UnknownServer,
        InvalidParamsReason::InvalidServer,
        InvalidParamsReason::EnterKeyAgain,
        InvalidParamsReason::ToolServersHeld,
        InvalidParamsReason::ToolServersUnreadable,
        InvalidParamsReason::OutOfDate,
        InvalidParamsReason::KeyNotStored,
        InvalidParamsReason::KeyUnavailable,
    ] {
        let wire = json!(reason).to_string();
        assert!(reasons.contains(&wire), "{wire}");
    }
    for name in [
        "InvalidParamsData",
        "NewToolServer",
        "NewToolServerSetup",
        "OutsideHow",
        "OutsideLine",
        "OutsideResult",
        "OutsideStage",
        "OutsideWhy",
        "ToolServerChange",
        "ToolServerProblem",
        "ToolServerSetup",
        "ToolServerTool",
        "ToolServerView",
        "ToolServersListResult",
        "ToolServersStatus",
        "ToolServersToolsResult",
    ] {
        let generated = read(&format!("app/src/generated/{name}.ts"));
        assert!(
            generated.contains(&format!("export type {name} =")),
            "{name}"
        );
    }
}

/// T-MCP1-56, 57, 60: further headers on the wire: the plain one's text, the ticked one's id, what is refused, and a held change; neither is logged.
#[tokio::test]
async fn t56_further_headers() {
    let (t, mut a, mut b) = T::new("t56").await;
    let (first, second) = ("MARK-56-QaWsEdRfTg", "MARK-56-ZxCvBnMkLp");
    let header = |name: &str, value: Value| json!({ "name": name, "value": value });
    let team = header("X-Team", json!({ "text": first }));
    let mut server = service("GitHub", SITE, Some(KEY));
    let token = json!({ "secret": { "value": KEY2 } });
    server["setup"]["headers"] = json!([team, header("X-Project-Token", token)]);
    let id = a.add(&t.pa, &server).await;
    a.read_by_itself(&t.pa, &id).await;
    let shown = b.view(&t.pa, &id).await["setup"]["headers"].clone();
    let kept = shown[1]["value"]["kept"]["valueId"].clone();
    let saved = json!({ "kept": { "valueId": kept, "state": "saved" } });
    assert_eq!(shown, json!([team, header("X-Project-Token", saved)]));
    assert_eq!(t.kept().len(), 4, "two values with their part 0");

    let before = t.disk();
    for (headers, want) in [
        (
            json!([header("Cookie", json!({ "text": KEY2 }))]),
            "invalidServer headers reservedHeader",
        ),
        (
            json!([header("X-Team", json!({ "text": format!("{KEY2}\nX: 1") }))]),
            "invalidServer headers.X-Team badCharacter",
        ),
        (
            json!([team, header("x-team", json!({ "text": KEY2 }))]),
            "invalidServer headers.x-team twice",
        ),
        (
            json!([header("X-Team", json!({ "secret": { "keep": kept } }))]),
            "enterKeyAgain headers.X-Team",
        ),
    ] {
        let mut server = service("New", SITE, None);
        server["setup"]["headers"] = headers;
        let params = json!({ "projectId": t.pa, "server": server });
        let r = a.call("toolServers.add", params).await;
        refused(&r, want, want);
    }
    assert_eq!(t.disk(), before);

    let ticked = format!("{{ secret = {kept} }}");
    let text = t.text();
    assert_eq!(text.matches(&ticked).count(), 1, "{text}");
    t.put(&text.replace(&ticked, &format!("\"{second}\"")));
    let status = b.list(&t.pa).await["status"].clone();
    let change = &status["changes"][0];
    let old = json!({ "kept": { "valueId": kept } });
    let old = json!([team, header("X-Project-Token", old)]);
    assert_eq!(change["before"]["setup"]["headers"], old);
    let new = header("X-Project-Token", json!({ "text": second }));
    assert_eq!(change["after"]["setup"]["headers"], json!([team, new]));
    assert_eq!(change["deletesKeys"], true, "{change}");
    let hash = json!({ "hash": status["hash"] });
    let _ = b.done("toolServers.acceptChange", hash).await;
    assert_eq!(t.kept().len(), 2, "KEY and its part 0");
    assert!(!logged(&id).is_empty(), "the log is on");
    let log = log_text();
    assert!(!log.contains(first) && !log.contains(second), "logged");
    t.swept(&[&a, &b], &[KEY, KEY2]);
}
