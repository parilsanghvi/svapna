//! Ids and dates as JSON text, checked by their own types when read.

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use serde::de::{Error as _, MapAccess, Visitor};
use serde::{Deserialize as _, Deserializer, Serializer};
use svapna_memory::{CommitId, Date, Hash, Kind, NodeId, Scope};
use svapna_store::{ChatId, ProjectId, RunId};

/// A value with one text form.
pub(crate) trait Text: Sized {
    fn read(text: &str) -> Option<Self>;
    fn text(&self) -> String;
}

macro_rules! text {
    ($($name:ty, $read:expr;)+) => {
        $(impl Text for $name {
            fn read(text: &str) -> Option<Self> {
                $read(text)
            }

            fn text(&self) -> String {
                self.to_string()
            }
        })+
    };
}

text! {
    ChatId, |text| Self::parse(text).ok();
    RunId, |text| Self::parse(text).ok();
    ProjectId, |text| Self::parse(text).ok();
    CommitId, Self::parse;
    Hash, Self::parse;
    NodeId, |text| Self::parse(text).filter(|id| !id.is_root());
}

impl Text for u32 {
    fn read(text: &str) -> Option<Self> {
        let number: Self = text.parse().ok()?;
        (number.to_string() == text).then_some(number)
    }

    fn text(&self) -> String {
        self.to_string()
    }
}

impl Text for Kind {
    fn read(text: &str) -> Option<Self> {
        Self::parse(text)
    }

    fn text(&self) -> String {
        self.as_str().to_owned()
    }
}

impl Text for Date {
    fn read(text: &str) -> Option<Self> {
        Self::parse(text)
    }

    fn text(&self) -> String {
        self.as_str().to_owned()
    }
}

/// The scope whose items have no project (F1).
const USER: &str = "user";

impl Text for Scope {
    fn read(text: &str) -> Option<Self> {
        if text == USER {
            return Some(Self::User);
        }
        ProjectId::parse(text).ok().map(Self::Project)
    }

    fn text(&self) -> String {
        match self {
            Self::User => USER.to_owned(),
            Self::Project(id) => id.to_string(),
        }
    }
}

pub(crate) fn serialize<T: Text, S: Serializer>(value: &T, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_str(&value.text())
}

pub(crate) fn deserialize<'de, T: Text, D: Deserializer<'de>>(from: D) -> Result<T, D::Error> {
    let text = String::deserialize(from)?;
    T::read(&text).ok_or_else(|| D::Error::custom("not in its one form"))
}

/// A value that may be null, but not missing.
pub(crate) mod or_null {
    use super::{Deserializer, Serializer, Text};
    use serde::Deserialize as _;
    use serde::de::Error as _;

    #[expect(clippy::ref_option, reason = "serde gives the field itself")]
    pub(crate) fn serialize<T: Text, S: Serializer>(
        value: &Option<T>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(value) => to.serialize_str(&value.text()),
            None => to.serialize_none(),
        }
    }

    pub(crate) fn deserialize<'de, T: Text, D: Deserializer<'de>>(
        from: D,
    ) -> Result<Option<T>, D::Error> {
        Option::<String>::deserialize(from)?
            .map(|text| T::read(&text).ok_or_else(|| D::Error::custom("not in its one form")))
            .transpose()
    }
}

/// A set of such values, in byte order.
pub(crate) mod set {
    use std::collections::BTreeSet;

    use super::{Deserializer, Serializer, Text};
    use serde::Deserialize as _;
    use serde::de::Error as _;

    pub(crate) fn serialize<T: Text, S: Serializer>(
        set: &BTreeSet<T>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        let texts: BTreeSet<String> = set.iter().map(Text::text).collect();
        to.collect_seq(texts)
    }

    pub(crate) fn deserialize<'de, T: Text + Ord, D: Deserializer<'de>>(
        from: D,
    ) -> Result<BTreeSet<T>, D::Error> {
        Vec::<String>::deserialize(from)?
            .iter()
            .map(|text| T::read(text).ok_or_else(|| D::Error::custom("not in its one form")))
            .collect()
    }
}

/// A list of such values, in its own order.
pub(crate) mod list {
    use super::{Deserializer, Serializer, Text};
    use serde::Deserialize as _;
    use serde::de::Error as _;

    pub(crate) fn serialize<T: Text, S: Serializer>(list: &[T], to: S) -> Result<S::Ok, S::Error> {
        to.collect_seq(list.iter().map(Text::text))
    }

    pub(crate) fn deserialize<'de, T: Text, D: Deserializer<'de>>(
        from: D,
    ) -> Result<Vec<T>, D::Error> {
        Vec::<String>::deserialize(from)?
            .iter()
            .map(|text| T::read(text).ok_or_else(|| D::Error::custom("not in its one form")))
            .collect()
    }
}

/// A map whose keys are such values.
pub(crate) mod keys {
    use super::{BTreeMap, Deserializer, MapAccess, PhantomData, Serializer, Text, Visitor, fmt};
    use serde::de::Error as _;
    use serde::{Deserialize, Serialize};

    pub(crate) fn serialize<K: Text, V: Serialize, S: Serializer>(
        map: &BTreeMap<K, V>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        to.collect_map(map.iter().map(|(key, value)| (key.text(), value)))
    }

    pub(crate) fn deserialize<'de, K, V, D>(from: D) -> Result<BTreeMap<K, V>, D::Error>
    where
        K: Text + Ord,
        V: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        struct Entries<K, V>(PhantomData<(K, V)>);

        impl<'de, K: Text + Ord, V: Deserialize<'de>> Visitor<'de> for Entries<K, V> {
            type Value = BTreeMap<K, V>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a map")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut from: A) -> Result<Self::Value, A::Error> {
                let mut map = BTreeMap::new();
                while let Some((key, value)) = from.next_entry::<String, V>()? {
                    let key =
                        K::read(&key).ok_or_else(|| A::Error::custom("not in its one form"))?;
                    map.insert(key, value);
                }
                Ok(map)
            }
        }

        from.deserialize_map(Entries(PhantomData))
    }
}

/// Such a map in the byte order of its keys' text.
pub(crate) mod keys_by_text {
    use serde::Serialize;

    pub(crate) use super::keys::deserialize;
    use super::{BTreeMap, Serializer, Text};

    pub(crate) fn serialize<K: Text, V: Serialize, S: Serializer>(
        map: &BTreeMap<K, V>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        let texts: BTreeMap<String, &V> =
            map.iter().map(|(key, value)| (key.text(), value)).collect();
        to.collect_map(texts)
    }
}
