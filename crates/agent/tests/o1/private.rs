//! The private parser and editor, for the property cases and the edits the book can't reach.

use svapna_protocol::{ConfigProblem, ProjectConfig};

#[path = "../../src/project_config/edit.rs"]
mod edit;
#[path = "../../src/project_config/file.rs"]
mod file;

pub fn parse(text: &str) -> Result<(ProjectConfig, Vec<String>), ConfigProblem> {
    file::parse(text.as_bytes()).map(|p| (p.config, p.unknown_keys))
}

pub fn validate(config: &ProjectConfig) -> Result<(), ConfigProblem> {
    file::validate(config)
}

pub fn new_file(config: &ProjectConfig) -> String {
    file::new_file(config)
}

pub fn edit(text: &str, old: &ProjectConfig, new: &ProjectConfig) -> Option<String> {
    edit::edit(text, old, new)
}
