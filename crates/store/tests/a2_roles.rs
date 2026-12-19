//! T-A2-23, 24, 26 and 27 (store half): `models.judgeLight` and `models.judgeStrong` as the store reads them, with no `models.wake` fallback (A2 R1, R4).

use std::path::PathBuf;

use svapna_store::{ConfigWarning, LoadedConfig, load_config};

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let p =
            std::env::temp_dir().join(format!("svapna-a2-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&p).expect("temp dir");
        Self(p)
    }

    fn config(&self, text: &str) -> LoadedConfig {
        let p = self.0.join("config.toml");
        std::fs::write(&p, text).expect("write");
        load_config(&p)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn invalid(key: &str) -> ConfigWarning {
    ConfigWarning::InvalidValue {
        key: key.to_owned(),
    }
}

/// T-A2-23: unset judge roles read as unset, never as `models.wake`; set ones read as set, with no warning.
#[test]
fn t23_roles_have_no_wake_fallback() {
    let d = Dir::new("t23");
    let c = d.config("");
    assert_eq!(c.warnings, vec![]);
    assert_eq!(c.config.role_model("judgeLight"), None);
    assert_eq!(c.config.role_model("judgeStrong"), None);
    let c = d.config("[models]\nwake = \"gemini-3.5-flash-lite\"\n");
    assert_eq!(c.config.role_model("judgeLight"), None);
    assert_eq!(c.config.role_model("judgeStrong"), None);
    assert_eq!(
        c.config.model_for("judgeLight"),
        "gemini-3.5-flash-lite",
        "P1.2 S12's fallback is still there for other roles"
    );
    let c = d.config(
        "[models]\njudgeLight = \"gemini-decision-1\"\njudgeStrong = \"gemini-4-hydrogen\"\n",
    );
    assert_eq!(c.warnings, vec![]);
    assert_eq!(c.config.role_model("judgeLight"), Some("gemini-decision-1"));
    assert_eq!(
        c.config.role_model("judgeStrong"),
        Some("gemini-4-hydrogen")
    );
}

/// T-A2-24: an invalid name is dropped with one warning naming its key, and the role then reads as unset.
#[test]
fn t24_invalid_names_dropped_with_one_warning() {
    let d = Dir::new("t24");
    let c = d.config(
        "[models]\nwake = \"gemini-3.5-flash-lite\"\njudgeLight = \"../bad\"\njudgeStrong = \"\"\n",
    );
    assert_eq!(
        c.warnings,
        vec![invalid("models.judgeLight"), invalid("models.judgeStrong")]
    );
    assert_eq!(c.config.role_model("judgeLight"), None);
    assert_eq!(c.config.role_model("judgeStrong"), None);
}

/// T-A2-26: a valid decide-only name for `judgeStrong` is kept by the store with no warning; the judge raises R3's.
#[test]
fn t26_store_keeps_a_valid_strong_name() {
    let d = Dir::new("t26");
    for name in ["gemini-decision-1", "gemini-decision-2"] {
        let c = d.config(&format!("[models]\njudgeStrong = \"{name}\"\n"));
        assert_eq!(c.warnings, vec![]);
        assert_eq!(c.config.role_model("judgeStrong"), Some(name));
    }
}

/// T-A2-27: a changed file is read on the next load (the restart); nothing rereads it in between.
#[test]
fn t27_change_is_read_on_reload() {
    let d = Dir::new("t27");
    let before = d.config("");
    let after = d.config("[models]\njudgeLight = \"gemini-3.5-flash-lite\"\n");
    assert_eq!(before.config.role_model("judgeLight"), None);
    assert_eq!(
        after.config.role_model("judgeLight"),
        Some("gemini-3.5-flash-lite")
    );
}
