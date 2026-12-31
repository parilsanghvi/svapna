//! Ticked environment values: the one place that knows their form as sent, as shown and in the list.

use svapna_protocol::{
    NewToolServerArg, NewToolServerEnv, Secret, ToolServerArg, ToolServerKept, ToolServerSecret,
    ToolServerSetup, ToolServerView,
};

pub fn entered(name: &str, value: &str) -> NewToolServerEnv {
    NewToolServerEnv {
        name: name.to_owned(),
        value: NewToolServerArg::Secret(ToolServerSecret::Value(Secret::new(value.to_owned()))),
    }
}

pub fn kept(name: &str, id: &str) -> NewToolServerEnv {
    NewToolServerEnv {
        name: name.to_owned(),
        value: NewToolServerArg::Secret(ToolServerSecret::Keep(id.to_owned())),
    }
}

/// Every ticked environment value as shown, by name.
pub fn shown(server: &ToolServerView) -> Vec<(String, ToolServerKept)> {
    match &server.setup {
        ToolServerSetup::Program { env, .. } => env
            .iter()
            .filter_map(|value| match &value.value {
                ToolServerArg::Kept(kept) => Some((value.name.clone(), kept.clone())),
                ToolServerArg::Text(_) => None,
            })
            .collect(),
        ToolServerSetup::Service { .. } => Vec::new(),
    }
}

/// The line of the list that names these kept values.
pub fn line(values: &[(&str, &str)]) -> String {
    let values: Vec<String> = values
        .iter()
        .map(|(name, id)| format!("{name} = {{ secret = \"{id}\" }}"))
        .collect();
    format!("env = {{ {} }}", values.join(", "))
}
