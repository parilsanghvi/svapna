//! A key is only in the key store, over one long run with the log on: T-MCP1-10, 11 and 12.

use serde_json::{Value, json};

use crate::h::*;

/// T-MCP1-10: after every step of a server's life its keys are in the key store and nowhere else.
#[tokio::test]
async fn t10_keys_are_only_in_the_store() {
    let (t, mut a, mut b) = T::new("t10").await;
    let one = a.add(&t.pa, &service("S1", SITE, Some(KEY))).await;
    let program = program("S2", "npx", &json!([]), ("TOKEN", KEY2));
    let two = b.add(&t.pa, &program).await;
    t.swept(&[&a, &b], &[KEY, KEY2]);
    assert_eq!(t.kept().len(), 4, "two values with their part 0");

    let view = a.view(&t.pa, &one).await;
    let mut renamed = service("Mine", SITE, None);
    renamed["setup"]["key"] = json!({ "keep": view["setup"]["key"]["valueId"] });
    let edit = json!({ "serverId": one, "base": view["hash"], "server": renamed });
    let _ = a.done("toolServers.edit", edit).await;
    let off = json!({ "serverId": two, "on": false });
    let _ = a.done("toolServers.setOn", off).await;
    let (name, _) = env_shown(&b.view(&t.pa, &two).await);
    assert_eq!(name, "TOKEN", "the name may be shown");
    t.swept(&[&a, &b], &[KEY, KEY2]);

    t.put(&t.text().replace("\"npx\"", "\"node\""));
    let status = b.list(&t.pa).await["status"].clone();
    let hash = json!({ "hash": status["hash"] });
    let _ = b.done("toolServers.acceptChange", hash).await;
    t.swept(&[&a, &b], &[KEY, KEY2]);
    drop((a, b));

    let t = t.restart().await;
    let mut a = Window::open(&t.d).await;
    for id in [&one, &two] {
        let _ = a.view(&t.pa, id).await;
    }
    assert_eq!(t.kept().len(), 4);
    let _ = a
        .done("toolServers.remove", json!({ "serverId": one }))
        .await;
    assert_eq!(t.kept().len(), 2, "KEY2 while its server exists");
    let _ = a
        .done("toolServers.remove", json!({ "serverId": two }))
        .await;
    assert_eq!(t.kept(), Vec::<String>::new());
    t.swept(&[&a], &[KEY, KEY2]);
}

/// T-MCP1-11, 12: hidden parts of an address and hidden arguments are neither shown, stored nor logged.
#[tokio::test]
async fn t11_hidden_parts() {
    let (t, mut a, mut b) = T::new("t11").await;
    let whole = format!("{SITE}?token={KEY}&team=7");
    let query = a.add(&t.pa, &service("Query", &whole, None)).await;
    let mut path = service(
        "Path",
        &format!("https://tools.example.test/s/{KEY}/mcp"),
        None,
    );
    path["setup"]["addressSecret"] = json!(true);
    let path = a.add(&t.pa, &path).await;
    let args = json!([{ "secret": { "value": format!("--api-key={KEY2}") } }]);
    let hidden = a
        .add(&t.pa, &program("Args", "npx", &args, ("A", "x")))
        .await;
    let address = |view: &Value| view["setup"]["address"].clone();
    let query = b.view(&t.pa, &query).await;
    assert_eq!(address(&query), SITE);
    assert_eq!(query["setup"]["addressRest"]["state"], "saved");
    let path = b.view(&t.pa, &path).await;
    assert_eq!(address(&path), "https://tools.example.test/");
    let hidden = b.view(&t.pa, &hidden).await;
    assert_eq!(hidden["setup"]["args"][0]["kept"]["state"], "saved");
    let bad = format!("{whole}#x");
    let r = a
        .call(
            "toolServers.add",
            json!({ "projectId": t.pa, "server": service("Bad", &bad, None) }),
        )
        .await;
    refused(&r, "invalidServer address fragmentInAddress", "Bad");
    t.swept(&[&a, &b], &[KEY, KEY2]);
}
