//! The three read-only tools (P1.4 R1 to R5, N1, N2) and their schemas
//! (V1). The tools run in-process, spawn nothing, write nothing and make no
//! network call (N1).
//!
//! Each tool's JSON Schema is generated from its argument type with
//! schemars, with unknown argument names rejected. The same schema goes to
//! the model as `parametersJsonSchema` and is checked with jsonschema
//! before any call of a turn runs (layer 1, V1).

mod decode;
mod lines;
pub mod list;
pub mod paths;
pub mod read_file;
pub mod search;
pub mod text;
pub mod walk;

use std::io;
use std::path::PathBuf;
use std::sync::LazyLock;

use serde_json::{Map, Value};
use svapna_provider::ToolDeclaration;

pub use paths::{PathError, Resolved, Sandbox};
pub use walk::WalkSettings;

/// `read_file`'s name.
pub const READ_FILE: &str = "read_file";
/// `list`'s name.
pub const LIST: &str = "list";
/// `search`'s name.
pub const SEARCH: &str = "search";

/// A stop check the tools call at least once per file entry and per chunk
/// read (64 KB at most), so a Stop interrupts them at once (P1.5 S2).
pub type Stop<'a> = &'a (dyn Fn() -> bool + Sync);

/// The result text of a tool a Stop interrupted (P1.5 S2).
pub const INTERRUPTED: &str = "interrupted by the user";

/// What a tool run produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRun {
    /// Whether the tool succeeded.
    pub ok: bool,
    /// The result as given to the model (capped at 20,000 estimated tokens,
    /// R1).
    pub model_text: String,
    /// The uncapped result for the log, bounded to 1 MB (H32).
    pub full_text: String,
    /// The one-line summary for the collapsed tool line (M5).
    pub display: String,
}

impl ToolRun {
    /// A success.
    #[must_use]
    pub fn ok(model_text: String, full_text: String, display: String) -> Self {
        Self {
            ok: true,
            model_text,
            full_text,
            display,
        }
    }

    /// A failure the model sees (V4).
    #[must_use]
    pub fn error(text: String, display: String) -> Self {
        Self {
            ok: false,
            full_text: text.clone(),
            model_text: text,
            display,
        }
    }
}

/// An I/O failure as the model sees it.
#[must_use]
pub fn read_error(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => "not found: nothing exists at this path".to_owned(),
        io::ErrorKind::PermissionDenied => {
            "the file could not be opened (access denied)".to_owned()
        }
        kind => format!("the file could not be read ({kind})"),
    }
}

/// What the tools of one run share: the sandbox and the walk inputs.
#[derive(Debug, Clone)]
pub struct ToolContext {
    /// The chat folder and svapna home.
    pub sandbox: Sandbox,
    /// The global git excludes file (H22).
    pub global_excludes: Option<PathBuf>,
}

/// One tool's schema and its compiled validator.
struct ToolSpec {
    name: &'static str,
    description: String,
    schema: Value,
    validator: jsonschema::Validator,
}

/// Simplifies a schemars schema for the model and the validator: optional
/// fields are plain types rather than `[type, "null"]` (they are optional by
/// not being required), and integer `format` hints are dropped.
fn tidy(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if let Some(Value::Array(types)) = map.get("type") {
                let non_null: Vec<Value> = types
                    .iter()
                    .filter(|t| t.as_str() != Some("null"))
                    .cloned()
                    .collect();
                if non_null.len() == 1 {
                    map.insert("type".to_owned(), non_null[0].clone());
                }
            }
            if map.get("type").and_then(Value::as_str) == Some("integer") {
                map.remove("format");
            }
            for v in map.values_mut() {
                tidy(v);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(tidy),
        _ => {}
    }
}

fn spec<T: schemars::JsonSchema>(name: &'static str) -> Option<ToolSpec> {
    let generator = schemars::generate::SchemaSettings::draft2020_12()
        .with(|s| s.meta_schema = None)
        .into_generator();
    let mut schema = generator.into_root_schema_for::<T>().to_value();
    tidy(&mut schema);
    let description = schema
        .as_object_mut()
        .and_then(|m| {
            m.remove("title");
            m.remove("description")
        })
        .and_then(|d| d.as_str().map(str::to_owned))
        .unwrap_or_default();
    let validator = jsonschema::validator_for(&schema).ok()?;
    Some(ToolSpec {
        name,
        description,
        schema,
        validator,
    })
}

static SPECS: LazyLock<Vec<ToolSpec>> = LazyLock::new(|| {
    [
        spec::<read_file::ReadFileArgs>(READ_FILE),
        spec::<list::ListArgs>(LIST),
        spec::<search::SearchArgs>(SEARCH),
    ]
    .into_iter()
    .flatten()
    .collect()
});

/// The tool declarations sent with every model call (G2), in a fixed order.
#[must_use]
pub fn declarations() -> Vec<ToolDeclaration> {
    SPECS
        .iter()
        .map(|s| ToolDeclaration {
            name: s.name.to_owned(),
            description: s.description.clone(),
            parameters: s.schema.clone(),
        })
        .collect()
}

/// The JSON Schema of a tool's arguments, as sent and checked.
#[must_use]
pub fn schema(name: &str) -> Option<&'static Value> {
    SPECS.iter().find(|s| s.name == name).map(|s| &s.schema)
}

/// Layer 1 for one call (V1): the name must be one of the tools and the
/// arguments must match its schema. The error is the exact text the model
/// gets back.
///
/// # Errors
///
/// The validation error.
pub fn validate(name: &str, args: &Map<String, Value>) -> Result<(), String> {
    let Some(spec) = SPECS.iter().find(|s| s.name == name) else {
        return Err(format!(
            "unknown tool \"{}\": the tools are {READ_FILE}, {LIST} and {SEARCH}",
            text::one_line(name, 80)
        ));
    };
    let instance = Value::Object(args.clone());
    let errors: Vec<String> = spec
        .validator
        .iter_errors(&instance)
        .map(|e| {
            let at = e.instance_path().to_string();
            if at.is_empty() {
                e.to_string()
            } else {
                format!("at {at}: {e}")
            }
        })
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "invalid arguments for {name}: {}",
            errors.join("; ")
        ))
    }
}

/// Runs one validated call. Blocking: callers run it off the async runtime.
#[must_use]
pub fn run(ctx: &ToolContext, name: &str, args: &Map<String, Value>) -> ToolRun {
    run_with_stop(ctx, name, args, &|| false)
}

/// As [`run`], checking `stop` at least once per file entry and per chunk
/// read; a stopped tool returns an error "interrupted by the user" (P1.5
/// S2).
#[must_use]
pub fn run_with_stop(
    ctx: &ToolContext,
    name: &str,
    args: &Map<String, Value>,
    stop: Stop<'_>,
) -> ToolRun {
    let value = Value::Object(args.clone());
    let settings = WalkSettings {
        include_ignored: false,
        global_excludes: ctx.global_excludes.clone(),
    };
    let bad = |e: serde_json::Error| {
        ToolRun::error(
            format!("invalid arguments for {name}: {e}"),
            format!("{name}: invalid call"),
        )
    };
    match name {
        READ_FILE => match serde_json::from_value(value) {
            Ok(args) => read_file::run(&ctx.sandbox, &args, stop),
            Err(e) => bad(e),
        },
        LIST => match serde_json::from_value(value) {
            Ok(args) => list::run(&ctx.sandbox, &settings, &args, stop),
            Err(e) => bad(e),
        },
        SEARCH => match serde_json::from_value(value) {
            Ok(args) => search::run(&ctx.sandbox, &settings, &args, stop),
            Err(e) => bad(e),
        },
        _ => ToolRun::error(
            format!("unknown tool \"{}\"", text::one_line(name, 80)),
            format!("{}: invalid call", text::one_line(name, 40)),
        ),
    }
}
