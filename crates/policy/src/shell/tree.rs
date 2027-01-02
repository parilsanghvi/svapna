//! svapna's own shell tree (P1), so the parser behind it can be swapped; built from brush-parser's AST.

use brush_parser::ast;

/// A list of commands run in turn.
#[derive(Debug, Clone, Default)]
pub(crate) struct Script {
    pub(crate) items: Vec<Item>,
}

/// One and-or list, possibly in the background.
#[derive(Debug, Clone)]
pub(crate) struct Item {
    pub(crate) list: AndOr,
    pub(crate) background: bool,
}

/// How a pipeline joins the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Joiner {
    And,
    Or,
}

/// Pipelines joined by `&&` and `||`.
#[derive(Debug, Clone)]
pub(crate) struct AndOr {
    pub(crate) first: Pipeline,
    pub(crate) rest: Vec<(Joiner, Pipeline)>,
}

/// Whether a pipeline is timed by the `time` keyword.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Timed {
    No,
    Plain,
    Posix,
}

/// Commands joined by `|`.
#[derive(Debug, Clone)]
pub(crate) struct Pipeline {
    pub(crate) bang: bool,
    pub(crate) timed: Timed,
    pub(crate) commands: Vec<Command>,
}

/// One command of a pipeline.
#[derive(Debug, Clone)]
pub(crate) enum Command {
    Simple(Simple),
    Compound(Compound, Vec<Redirect>),
    Function(Box<Command>),
}

/// A compound command.
#[derive(Debug, Clone)]
pub(crate) enum Compound {
    Subshell(Script),
    Group(Script),
    /// `if`, `while`, `until`, `for` and `case`: header words and the bodies.
    Block {
        header: Vec<String>,
        /// The name a `for … in` loop sets.
        variable: Option<String>,
        /// The patterns of a `case`.
        patterns: Vec<String>,
        arithmetic: Vec<String>,
        bodies: Vec<Script>,
    },
    Arithmetic(String),
    Test(Vec<String>),
    Coproc(Box<Command>),
}

/// A simple command.
#[derive(Debug, Clone, Default)]
pub(crate) struct Simple {
    pub(crate) assignments: Vec<String>,
    pub(crate) words: Vec<String>,
    pub(crate) redirects: Vec<Redirect>,
    pub(crate) substitutions: Vec<Script>,
}

/// What a redirect does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RedirOp {
    Read,
    Write,
    DupInput,
    DupOutput,
    HereDoc,
    HereString,
}

/// What a redirect points at.
#[derive(Debug, Clone)]
pub(crate) enum Target {
    Word(String),
    Fd,
    Substitution(Script),
    Body {
        text: String,
        end: String,
        /// Whether bash expands the text: its end word has no quotes.
        expands: bool,
    },
}

/// One redirect.
#[derive(Debug, Clone)]
pub(crate) struct Redirect {
    pub(crate) op: RedirOp,
    pub(crate) target: Target,
}

pub(crate) fn from_program(program: &ast::Program) -> Script {
    let mut script = Script::default();
    for list in &program.complete_commands {
        script.items.extend(from_list(list).items);
    }
    script
}

fn from_list(list: &ast::CompoundList) -> Script {
    Script {
        items: list
            .0
            .iter()
            .map(|ast::CompoundListItem(and_or, sep)| Item {
                list: from_and_or(and_or),
                background: matches!(sep, ast::SeparatorOperator::Async),
            })
            .collect(),
    }
}

fn from_and_or(list: &ast::AndOrList) -> AndOr {
    AndOr {
        first: from_pipeline(&list.first),
        rest: list
            .additional
            .iter()
            .map(|a| match a {
                ast::AndOr::And(p) => (Joiner::And, from_pipeline(p)),
                ast::AndOr::Or(p) => (Joiner::Or, from_pipeline(p)),
            })
            .collect(),
    }
}

fn from_pipeline(p: &ast::Pipeline) -> Pipeline {
    Pipeline {
        bang: p.bang,
        timed: match p.timed {
            None => Timed::No,
            Some(ast::PipelineTimed::Timed(_)) => Timed::Plain,
            Some(ast::PipelineTimed::TimedWithPosixOutput(_)) => Timed::Posix,
        },
        commands: p.seq.iter().map(from_command).collect(),
    }
}

fn from_command(c: &ast::Command) -> Command {
    match c {
        ast::Command::Simple(s) => Command::Simple(from_simple(s)),
        ast::Command::Compound(cc, redirects) => {
            Command::Compound(from_compound(cc), from_redirect_list(redirects.as_ref()))
        }
        ast::Command::Function(f) => {
            let ast::FunctionBody(cc, redirects) = &f.body;
            Command::Function(Box::new(Command::Compound(
                from_compound(cc),
                from_redirect_list(redirects.as_ref()),
            )))
        }
    }
}

fn from_redirect_list(list: Option<&ast::RedirectList>) -> Vec<Redirect> {
    list.map_or_else(Vec::new, |l| l.0.iter().map(from_redirect).collect())
}

fn from_redirect(r: &ast::IoRedirect) -> Redirect {
    match r {
        ast::IoRedirect::File(_, kind, target) => {
            let op = match kind {
                ast::IoFileRedirectKind::Read => RedirOp::Read,
                ast::IoFileRedirectKind::DuplicateInput => RedirOp::DupInput,
                ast::IoFileRedirectKind::DuplicateOutput => RedirOp::DupOutput,
                ast::IoFileRedirectKind::Write
                | ast::IoFileRedirectKind::Append
                | ast::IoFileRedirectKind::ReadAndWrite
                | ast::IoFileRedirectKind::Clobber => RedirOp::Write,
            };
            let target = match target {
                ast::IoFileRedirectTarget::Filename(w)
                | ast::IoFileRedirectTarget::Duplicate(w) => Target::Word(w.value.clone()),
                ast::IoFileRedirectTarget::Fd(_) => Target::Fd,
                ast::IoFileRedirectTarget::ProcessSubstitution(_, sub) => {
                    Target::Substitution(from_list(&sub.list))
                }
            };
            Redirect { op, target }
        }
        ast::IoRedirect::HereDocument(_, doc) => Redirect {
            op: RedirOp::HereDoc,
            target: Target::Body {
                text: doc.doc.value.clone(),
                end: doc.here_end.value.clone(),
                expands: doc.requires_expansion,
            },
        },
        ast::IoRedirect::HereString(_, w) => Redirect {
            op: RedirOp::HereString,
            target: Target::Word(w.value.clone()),
        },
        ast::IoRedirect::OutputAndError(w, _) => Redirect {
            op: RedirOp::Write,
            target: Target::Word(w.value.clone()),
        },
    }
}

fn add_item(simple: &mut Simple, item: &ast::CommandPrefixOrSuffixItem, prefix: bool) {
    match item {
        ast::CommandPrefixOrSuffixItem::IoRedirect(r) => simple.redirects.push(from_redirect(r)),
        ast::CommandPrefixOrSuffixItem::Word(w) => simple.words.push(w.value.clone()),
        ast::CommandPrefixOrSuffixItem::AssignmentWord(_, w) => {
            if prefix {
                simple.assignments.push(w.value.clone());
            } else {
                simple.words.push(w.value.clone());
            }
        }
        ast::CommandPrefixOrSuffixItem::ProcessSubstitution(_, sub) => {
            simple.substitutions.push(from_list(&sub.list));
        }
    }
}

fn from_simple(s: &ast::SimpleCommand) -> Simple {
    let mut simple = Simple::default();
    if let Some(prefix) = &s.prefix {
        for item in &prefix.0 {
            add_item(&mut simple, item, true);
        }
    }
    if let Some(w) = &s.word_or_name {
        simple.words.push(w.value.clone());
    }
    if let Some(suffix) = &s.suffix {
        for item in &suffix.0 {
            add_item(&mut simple, item, false);
        }
    }
    simple
}

fn test_words(e: &ast::ExtendedTestExpr, out: &mut Vec<String>) {
    match e {
        ast::ExtendedTestExpr::And(a, b) | ast::ExtendedTestExpr::Or(a, b) => {
            test_words(a, out);
            test_words(b, out);
        }
        ast::ExtendedTestExpr::Not(a) | ast::ExtendedTestExpr::Parenthesized(a) => {
            test_words(a, out);
        }
        ast::ExtendedTestExpr::UnaryTest(_, w) => out.push(w.value.clone()),
        ast::ExtendedTestExpr::BinaryTest(_, a, b) => {
            out.push(a.value.clone());
            out.push(b.value.clone());
        }
    }
}

fn from_compound(cc: &ast::CompoundCommand) -> Compound {
    match cc {
        ast::CompoundCommand::Arithmetic(a) => Compound::Arithmetic(a.expr.value.clone()),
        ast::CompoundCommand::ArithmeticForClause(f) => Compound::Block {
            header: Vec::new(),
            variable: None,
            patterns: Vec::new(),
            arithmetic: [&f.initializer, &f.condition, &f.updater]
                .into_iter()
                .flatten()
                .map(|e| e.value.clone())
                .collect(),
            bodies: vec![from_list(&f.body.list)],
        },
        ast::CompoundCommand::BraceGroup(g) => Compound::Group(from_list(&g.list)),
        ast::CompoundCommand::Subshell(s) => Compound::Subshell(from_list(&s.list)),
        ast::CompoundCommand::ForClause(f) => Compound::Block {
            header: f.values.iter().flatten().map(|w| w.value.clone()).collect(),
            variable: Some(f.variable_name.clone()),
            patterns: Vec::new(),
            arithmetic: Vec::new(),
            bodies: vec![from_list(&f.body.list)],
        },
        ast::CompoundCommand::CaseClause(c) => Compound::Block {
            header: vec![c.value.value.clone()],
            variable: None,
            patterns: c
                .cases
                .iter()
                .flat_map(|item| &item.patterns)
                .map(|p| p.value.clone())
                .collect(),
            arithmetic: Vec::new(),
            bodies: c
                .cases
                .iter()
                .filter_map(|item| item.cmd.as_ref().map(from_list))
                .collect(),
        },
        ast::CompoundCommand::IfClause(i) => {
            let mut bodies = vec![from_list(&i.condition), from_list(&i.then)];
            for e in i.elses.iter().flatten() {
                if let Some(cond) = &e.condition {
                    bodies.push(from_list(cond));
                }
                bodies.push(from_list(&e.body));
            }
            Compound::Block {
                header: Vec::new(),
                variable: None,
                patterns: Vec::new(),
                arithmetic: Vec::new(),
                bodies,
            }
        }
        ast::CompoundCommand::WhileClause(ast::WhileOrUntilClauseCommand(cond, body, _))
        | ast::CompoundCommand::UntilClause(ast::WhileOrUntilClauseCommand(cond, body, _)) => {
            Compound::Block {
                header: Vec::new(),
                variable: None,
                patterns: Vec::new(),
                arithmetic: Vec::new(),
                bodies: vec![from_list(cond), from_list(&body.list)],
            }
        }
        ast::CompoundCommand::Coprocess(c) => Compound::Coproc(Box::new(from_command(&c.body))),
        ast::CompoundCommand::ExtendedTest(t) => {
            let mut words = Vec::new();
            test_words(&t.expr, &mut words);
            Compound::Test(words)
        }
    }
}
