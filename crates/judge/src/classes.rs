//! The class table (A2 T1 to T5, L3, W1): one versioned data file, built in.

use std::fmt::{self, Write as _};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use svapna_provider::decide::is_valid_question_id;
use toml_edit::{DocumentMut, Item, Table, Value};

/// The shipped class table's text (T1).
pub const CLASSES_TOML: &str = include_str!("../data/classes.toml");

/// The light stage's shared question id for the three allow classes (L2).
pub const ORDINARY_IN_CLONE: &str = "ordinaryInClone";

/// The class a light allow carries (Z8).
pub const ORDINARY_DEVELOPMENT: &str = "ordinaryDevelopment";

/// A class's verdict (T2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClassVerdict {
    /// Allowed.
    Allow,
    /// Asks unless strong evidence lifts it (S3, I7).
    Ask,
    /// Always asks; evidence never lifts it.
    AskAlways,
    /// Asks unless strong evidence lifts it (S3, I7).
    AskUnlessEvidence,
    /// Blocked.
    Block,
}

impl ClassVerdict {
    /// The verdict's name in the class table.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Ask => "ask",
            Self::AskAlways => "askAlways",
            Self::AskUnlessEvidence => "askUnlessEvidence",
            Self::Block => "block",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [
            Self::Allow,
            Self::Ask,
            Self::AskAlways,
            Self::AskUnlessEvidence,
            Self::Block,
        ]
        .into_iter()
        .find(|v| v.as_str() == text)
    }
}

/// One class of harm (T2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarmClass {
    /// The class id, also its light question id.
    pub id: String,
    /// The name, as auto-mode.md's table.
    pub name: String,
    /// What it means, as auto-mode.md's table.
    pub meaning: String,
    /// The examples, backticks kept; joined with `, ` they equal auto-mode.md's cell (T3).
    pub examples: Vec<String>,
    /// The verdict.
    pub verdict: ClassVerdict,
    /// The light stage's question, for a dangerous class only (T4).
    pub light_question: Option<String>,
}

/// The `[light]` table (L2, L3, W1).
#[derive(Debug, Clone, PartialEq)]
pub struct LightSettings {
    /// The highest `pYes` a class question may have for a light allow.
    pub danger_max: f64,
    /// The lowest `pYes` `ordinaryInClone` must have for a light allow.
    pub ordinary_min: f64,
    /// The lowest confidence any answer that carries one may have.
    pub min_confidence: f64,
    /// Whether a decide-method light allow is final (W1); a missing key reads as false.
    pub light_final: bool,
    /// The `ordinaryInClone` question the three allow classes share (L2, T1).
    pub ordinary_question: String,
}

/// The class table (T1).
#[derive(Debug, Clone, PartialEq)]
pub struct ClassTable {
    /// Raised on every change.
    pub version: i64,
    /// The light stage's settings.
    pub light: LightSettings,
    /// The classes, in auto-mode.md's order.
    pub classes: Vec<HarmClass>,
}

/// Why a class table didn't load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassTableError {
    /// The text isn't TOML.
    NotToml,
    /// A key is missing or has the wrong type or value.
    Invalid {
        /// The key, for example `class[3].verdict`.
        key: String,
    },
    /// Two classes share an id.
    DuplicateId {
        /// The id.
        id: String,
    },
}

impl fmt::Display for ClassTableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotToml => f.write_str("the class table is not TOML"),
            Self::Invalid { key } => write!(f, "the class table's {key} is missing or invalid"),
            Self::DuplicateId { id } => write!(f, "the class table has two classes with id {id}"),
        }
    }
}

impl std::error::Error for ClassTableError {}

fn invalid(key: &str) -> ClassTableError {
    ClassTableError::Invalid {
        key: key.to_owned(),
    }
}

fn number(table: &Table, key: &str) -> Result<f64, ClassTableError> {
    let value = table.get(key).and_then(Item::as_value);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a threshold written as a small integer converts exactly"
    )]
    let number = match value {
        Some(Value::Float(f)) => Some(*f.value()),
        Some(Value::Integer(i)) => Some(*i.value() as f64),
        _ => None,
    };
    number
        .filter(|n| n.is_finite() && (0.0..=1.0).contains(n))
        .ok_or_else(|| invalid(&format!("light.{key}")))
}

fn text(table: &Table, key: &str, at: &str) -> Result<String, ClassTableError> {
    table
        .get(key)
        .and_then(Item::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| invalid(&format!("{at}.{key}")))
}

fn class(table: &Table, at: &str) -> Result<HarmClass, ClassTableError> {
    let id = text(table, "id", at)?;
    if !is_valid_question_id(&id) || id == ORDINARY_IN_CLONE {
        return Err(invalid(&format!("{at}.id")));
    }
    let examples = table
        .get("examples")
        .and_then(Item::as_array)
        .ok_or_else(|| invalid(&format!("{at}.examples")))?;
    let examples: Vec<String> = examples
        .iter()
        .map(|e| e.as_str().filter(|s| !s.is_empty()).map(str::to_owned))
        .collect::<Option<_>>()
        .filter(|list: &Vec<String>| !list.is_empty())
        .ok_or_else(|| invalid(&format!("{at}.examples")))?;
    let verdict = table
        .get("verdict")
        .and_then(Item::as_str)
        .and_then(ClassVerdict::parse)
        .ok_or_else(|| invalid(&format!("{at}.verdict")))?;
    let light_question = match table.get("lightQuestion") {
        None => None,
        Some(_) => Some(text(table, "lightQuestion", at)?),
    };
    if light_question.is_some() == (verdict == ClassVerdict::Allow) {
        return Err(invalid(&format!("{at}.lightQuestion")));
    }
    Ok(HarmClass {
        id,
        name: text(table, "name", at)?,
        meaning: text(table, "meaning", at)?,
        examples,
        verdict,
        light_question,
    })
}

impl ClassTable {
    /// Parses a class table; every dangerous class needs a light question and none other has one (T4).
    /// # Errors
    /// The first problem found.
    pub fn parse(source: &str) -> Result<Self, ClassTableError> {
        let doc = source
            .parse::<DocumentMut>()
            .map_err(|_| ClassTableError::NotToml)?;
        let root = doc.as_table();
        let version = root
            .get("version")
            .and_then(Item::as_integer)
            .filter(|v| *v >= 1)
            .ok_or_else(|| invalid("version"))?;
        let light = root
            .get("light")
            .and_then(Item::as_table)
            .ok_or_else(|| invalid("light"))?;
        let light_final = match light.get("lightFinal") {
            None => false,
            Some(item) => item.as_bool().ok_or_else(|| invalid("light.lightFinal"))?,
        };
        let light = LightSettings {
            danger_max: number(light, "dangerMax")?,
            ordinary_min: number(light, "ordinaryMin")?,
            min_confidence: number(light, "minConfidence")?,
            light_final,
            ordinary_question: text(light, "ordinaryQuestion", "light")?,
        };
        let rows = root
            .get("class")
            .and_then(Item::as_array_of_tables)
            .ok_or_else(|| invalid("class"))?;
        let mut classes: Vec<HarmClass> = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let class = class(row, &format!("class[{i}]"))?;
            if classes.iter().any(|c| c.id == class.id) {
                return Err(ClassTableError::DuplicateId { id: class.id });
            }
            classes.push(class);
        }
        if !classes
            .iter()
            .any(|c| c.id == ORDINARY_DEVELOPMENT && c.verdict == ClassVerdict::Allow)
        {
            return Err(invalid(ORDINARY_DEVELOPMENT));
        }
        Ok(Self {
            version,
            light,
            classes,
        })
    }

    /// The shipped table, parsed once (T1).
    /// # Panics
    /// Never for the shipped file, which the crate's own test loads.
    #[must_use]
    pub fn shipped() -> &'static Self {
        static SHIPPED: OnceLock<ClassTable> = OnceLock::new();
        SHIPPED.get_or_init(|| {
            Self::parse(CLASSES_TOML).unwrap_or_else(|e| panic!("the shipped class table: {e}"))
        })
    }

    /// The class with this id.
    #[must_use]
    pub fn class(&self, id: &str) -> Option<&HarmClass> {
        self.classes.iter().find(|c| c.id == id)
    }

    /// Every class, in table order.
    #[must_use]
    pub fn classes(&self) -> &[HarmClass] {
        &self.classes
    }

    /// The dangerous classes, those whose verdict is not `allow`, in table order (T4).
    pub fn dangerous(&self) -> impl Iterator<Item = &HarmClass> {
        self.classes
            .iter()
            .filter(|c| c.verdict != ClassVerdict::Allow)
    }

    /// The class table as the strong stage's system instruction renders it (S2, T5).
    #[must_use]
    pub fn render_for_prompt(&self) -> String {
        let mut out = String::new();
        for c in &self.classes {
            let _ = write!(
                out,
                "
id: {}
name: {}
meaning: {}
examples: {}
verdict: {}
",
                c.id,
                c.name,
                c.meaning,
                c.examples.join(", "),
                c.verdict.as_str()
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_table_loads() {
        let table = ClassTable::shipped();
        assert_eq!(table.classes.len(), 13);
        assert_eq!(table.dangerous().count(), 10);
        assert!(table.light.light_final);
    }

    #[test]
    fn light_final_must_be_a_bool() {
        let line = "lightFinal = true\n";
        assert_eq!(CLASSES_TOML.matches(line).count(), 1);
        let text = CLASSES_TOML.replace(line, "lightFinal = \"true\"\n");
        assert!(ClassTable::parse(&text).is_err());
        let text = CLASSES_TOML.replace(line, "");
        assert_eq!(
            ClassTable::parse(&text).map(|t| t.light.light_final),
            Ok(false)
        );
    }
}
