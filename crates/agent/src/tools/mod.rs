//! The tools (P1.4 R1 to R5, P2.4 T1 to T7, M3 TD): the read tools in-process; edits and writes through a temporary file; shell commands through P2.3.

mod decode;
pub mod edit;
pub mod files;
pub mod finish_task;
mod ignore_rules;
pub mod input_check;
pub mod input_paths;
mod label;
mod lines;
pub mod list;
pub mod memory_applied;
pub mod memory_open;
pub mod outside;
pub mod outside_line;
pub mod outside_tools;
pub mod paths;
pub mod propose;
pub mod propose_plan;
pub mod read_file;
pub mod run_shell;
pub mod search;
pub mod text;
pub mod walk;
pub mod write;

use std::io;
use std::path::PathBuf;
use std::sync::LazyLock;

use serde_json::{Map, Value};
use svapna_provider::ToolDeclaration;

pub use label::label;
pub use paths::{PathError, Resolved, Sandbox};
pub use walk::WalkSettings;

/// `read_file`'s name.
pub const READ_FILE: &str = "read_file";
/// `list`'s name.
pub const LIST: &str = "list";
/// `search`'s name.
pub const SEARCH: &str = "search";
/// `edit_file`'s name (P2.4 T2).
pub const EDIT_FILE: &str = "edit_file";
/// `write_file`'s name (P2.4 T3).
pub const WRITE_FILE: &str = "write_file";
/// `run_shell`'s name (P2.4 T4).
pub const RUN_SHELL: &str = "run_shell";
/// `finish_task`'s name (P2.5 F1).
pub const FINISH_TASK: &str = "finish_task";
/// `propose_plan`'s name, declared in every chat and accepted only in Plan (b7 PL1).
pub const PROPOSE_PLAN: &str = "propose_plan";
/// `propose_project_config`'s name, offered only in an onboarding run (O7 T1).
pub const PROPOSE_PROJECT_CONFIG: &str = "propose_project_config";
/// `memory_open`'s name, offered only in a task whose start record says so (M3 TD1).
pub const MEMORY_OPEN: &str = "memory_open";
/// `memory_applied`'s name, offered with [`MEMORY_OPEN`] or not at all (M3 TD1).
pub const MEMORY_APPLIED: &str = "memory_applied";

/// Both memory tools' whole answer while the task's memory can't be read (M3 UH3).
pub const MEMORY_UNAVAILABLE: &str =
    "svapna's memory is not available right now. Carry on without it.";

/// Called at least once per file entry and per chunk read (64 KB at most) (P1.5 S2).
pub type Stop<'a> = &'a (dyn Fn() -> bool + Sync);

/// The result text of a tool a Stop interrupted (P1.5 S2).
pub const INTERRUPTED: &str = "interrupted by the user";

/// What a tool run produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRun {
    /// Whether the tool succeeded.
    pub ok: bool,
    /// The result as given to the model (capped at 20,000 estimated tokens, R1).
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

/// Optional fields become plain types (optional by not being required); integer `format`s go.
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
        spec::<edit::EditFileArgs>(EDIT_FILE),
        spec::<write::WriteFileArgs>(WRITE_FILE),
        spec::<run_shell::RunShellArgs>(RUN_SHELL),
        spec::<finish_task::FinishTaskArgs>(FINISH_TASK),
        spec::<propose_plan::ProposePlanArgs>(PROPOSE_PLAN),
    ]
    .into_iter()
    .flatten()
    .collect()
});

/// Kept apart from [`SPECS`], so no plain chat offers or accepts it (O7 R3).
static PROPOSE_SPEC: LazyLock<Option<ToolSpec>> =
    LazyLock::new(|| spec::<propose::ProposeArgs>(PROPOSE_PROJECT_CONFIG));

/// Kept apart from [`SPECS`], so a task without them neither offers nor accepts them (M3 TD4).
static MEMORY_SPECS: LazyLock<Vec<ToolSpec>> = LazyLock::new(|| {
    [
        spec::<memory_open::MemoryOpenArgs>(MEMORY_OPEN),
        spec::<memory_applied::MemoryAppliedArgs>(MEMORY_APPLIED),
    ]
    .into_iter()
    .flatten()
    .collect()
});

/// An onboarding run's tools, in order (O7 R3).
fn onboarding_specs() -> impl Iterator<Item = &'static ToolSpec> {
    [READ_FILE, LIST, SEARCH]
        .into_iter()
        .filter_map(|name| SPECS.iter().find(|s| s.name == name))
        .chain(PROPOSE_SPEC.as_ref())
}

/// The tool declarations of every call of an onboarding run (O7 R3).
#[must_use]
pub fn onboarding_declarations() -> Vec<ToolDeclaration> {
    onboarding_specs().map(declaration).collect()
}

/// The memory tools' declarations, sent after every other of a task that has them (M3 TD3).
#[must_use]
pub fn memory_declarations() -> Vec<ToolDeclaration> {
    MEMORY_SPECS.iter().map(declaration).collect()
}

fn declaration(spec: &ToolSpec) -> ToolDeclaration {
    ToolDeclaration {
        name: spec.name.to_owned(),
        description: spec.description.clone(),
        parameters: spec.schema.clone(),
    }
}

/// The tool declarations sent with every model call (G2), in a fixed order, with `run_shell`'s default limits.
#[must_use]
pub fn declarations() -> Vec<ToolDeclaration> {
    declarations_with(
        svapna_store::DEFAULT_SHELL_TIMEOUT_SECONDS,
        svapna_store::DEFAULT_SHELL_MAX_TIMEOUT_SECONDS,
    )
}

/// As [`declarations`], with `run_shell`'s description stating the limits read from config when the daemon started (P2.4 T1, T4, Q3).
#[must_use]
pub fn declarations_with(default_seconds: u32, max_seconds: u32) -> Vec<ToolDeclaration> {
    SPECS
        .iter()
        .map(|s| ToolDeclaration {
            name: s.name.to_owned(),
            description: if s.name == RUN_SHELL {
                run_shell::description(default_seconds, max_seconds)
            } else {
                s.description.clone()
            },
            parameters: s.schema.clone(),
        })
        .collect()
}

/// The JSON Schema of a tool's arguments, as sent and checked.
#[must_use]
pub fn schema(name: &str) -> Option<&'static Value> {
    SPECS
        .iter()
        .chain(PROPOSE_SPEC.as_ref())
        .chain(MEMORY_SPECS.iter())
        .find(|s| s.name == name)
        .map(|s| &s.schema)
}

/// Layer 1 for one call (V1): a known tool name and arguments matching its schema.
/// # Errors
/// The validation error, the exact text the model gets back.
pub fn validate(name: &str, args: &Map<String, Value>) -> Result<(), String> {
    let Some(spec) = SPECS.iter().find(|s| s.name == name) else {
        return Err(format!(
            "unknown tool \"{}\": the tools are {READ_FILE}, {LIST}, {SEARCH}, {EDIT_FILE}, {WRITE_FILE}, {RUN_SHELL}, {FINISH_TASK} and {PROPOSE_PLAN}",
            text::one_line(name, 80)
        ));
    };
    check(spec, args)
}

/// Layer 1 for one call of a task that has the memory tools (M3 TD3, TD4).
/// # Errors
/// As for [`validate`].
pub fn validate_with_memory(name: &str, args: &Map<String, Value>) -> Result<(), String> {
    let Some(spec) = SPECS
        .iter()
        .chain(MEMORY_SPECS.iter())
        .find(|s| s.name == name)
    else {
        return Err(format!(
            "unknown tool \"{}\": the tools are {READ_FILE}, {LIST}, {SEARCH}, {EDIT_FILE}, {WRITE_FILE}, {RUN_SHELL}, {FINISH_TASK}, {PROPOSE_PLAN}, {MEMORY_OPEN} and {MEMORY_APPLIED}",
            text::one_line(name, 80)
        ));
    };
    check(spec, args)
}

/// The tools a task has besides those of every task.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Offered {
    /// The memory tools (M3 TD1).
    pub memory: bool,
    /// `find_tool` and `call_tool` (V2.6 MCP3 T1), which check their arguments themselves.
    pub outside: bool,
}

/// Layer 1 for one call of a task that has the `offered` tools.
/// # Errors
/// As for [`validate`].
pub fn validate_offered(
    name: &str,
    args: &Map<String, Value>,
    offered: Offered,
) -> Result<(), String> {
    if !offered.outside {
        return if offered.memory {
            validate_with_memory(name, args)
        } else {
            validate(name, args)
        };
    }
    if matches!(name, outside_tools::FIND_TOOL | outside_tools::CALL_TOOL) {
        return Ok(());
    }
    let memory = MEMORY_SPECS.iter().filter(|_| offered.memory);
    let specs: Vec<&ToolSpec> = SPECS.iter().chain(memory).collect();
    if let Some(spec) = specs.iter().find(|spec| spec.name == name) {
        return check(spec, args);
    }
    let names: Vec<&str> = specs.iter().map(|spec| spec.name).collect();
    Err(format!(
        "unknown tool \"{}\": the tools are {}, {} and {}",
        text::one_line(name, 80),
        names.join(", "),
        outside_tools::FIND_TOOL,
        outside_tools::CALL_TOOL
    ))
}

/// Layer 1 for one call of an onboarding run (O7 R4): only its four tools are known.
/// # Errors
/// As for [`validate`].
pub fn validate_onboarding(name: &str, args: &Map<String, Value>) -> Result<(), String> {
    let Some(spec) = onboarding_specs().find(|s| s.name == name) else {
        return Err(format!(
            "unknown tool \"{}\": the tools are {READ_FILE}, {LIST}, {SEARCH} and {PROPOSE_PROJECT_CONFIG}",
            text::one_line(name, 80)
        ));
    };
    check(spec, args)
}

fn check(spec: &ToolSpec, args: &Map<String, Value>) -> Result<(), String> {
    let name = spec.name;
    let finishing = name == FINISH_TASK;
    let instance = Value::Object(if finishing {
        finish_task::without_null_review(args)
    } else {
        args.clone()
    });
    let mut errors: Vec<String> = spec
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
    if finishing {
        errors.extend(finish_task::blank_reason(args).map(str::to_owned));
    }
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

/// As [`run`]; a stopped tool returns the error "interrupted by the user" (P1.5 S2).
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
