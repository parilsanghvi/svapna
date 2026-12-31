//! Environment values, all kept: the one place that knows their form as sent, as shown and in the list.

use svapna_protocol::{
    NewToolServerEnv, Secret, ToolServerKept, ToolServerSecret, ToolServerSetup, ToolServerView,
};

pub fn entered(name: &str, value: &str) -> NewToolServerEnv {
    NewToolServerEnv {
        name: name.to_owned(),
        secret: ToolServerSecret::Value(Secret::new(value.to_owned())),
    }
}

pub fn kept(name: &str, id: &str) -> NewToolServerEnv {
    NewToolServerEnv {
        name: name.to_owned(),
        secret: ToolServerSecret::Keep(id.to_owned()),
    }
}

/// Every environment value as shown, by name.
pub fn shown(server: &ToolServerView) -> Vec<(String, ToolServerKept)> {
    match &server.setup {
        ToolServerSetup::Program { env, .. } => env
            .iter()
            .map(|value| (value.name.clone(), value.kept.clone()))
            .collect(),
        ToolServerSetup::Service { .. } => Vec::new(),
    }
}

/// The line of the list that names these kept values.
pub fn line(values: &[(&str, &str)]) -> String {
    let values: Vec<String> = values
        .iter()
        .map(|(name, id)| format!("{name} = \"{id}\""))
        .collect();
    format!("env = {{ {} }}", values.join(", "))
}
