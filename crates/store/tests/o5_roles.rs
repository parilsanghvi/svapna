use std::path::PathBuf;

use svapna_store::{ConfigWarning, LoadedConfig, load_config};

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let p = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("svapna-lab")
            .join("o5")
            .join(format!("{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&p).expect("lab dir");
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

fn invalid() -> ConfigWarning {
    ConfigWarning::InvalidValue {
        key: "models.completionJudge".to_owned(),
    }
}

#[test]
fn t18_completion_judge_has_no_fallback() {
    let d = Dir::new("t18");
    let c = d.config("");
    assert_eq!(c.warnings, vec![]);
    assert_eq!(c.config.role_model("completionJudge"), None);
    let c =
        d.config("[models]\nwake = \"gemini-3.5-flash-lite\"\njudgeStrong = \"gemini-4-flash\"\n");
    assert_eq!(c.config.role_model("completionJudge"), None);
    let c = d.config("[models]\ncompletionJudge = \"gemini-4-flash\"\n");
    assert_eq!(c.warnings, vec![]);
    assert_eq!(
        c.config.role_model("completionJudge"),
        Some("gemini-4-flash")
    );
    let c = d.config("[models]\ncompletionJudge = \"gemini-decision-1\"\n");
    assert_eq!(c.warnings, vec![]);
    assert_eq!(
        c.config.role_model("completionJudge"),
        Some("gemini-decision-1")
    );
}

#[test]
fn t16_t18_bad_values_dropped_with_one_warning() {
    let d = Dir::new("t16");
    for value in ["\"../bad\"", "\"\"", "5"] {
        let c = d.config(&format!(
            "[models]\nwake = \"gemini-3.5-flash-lite\"\ncompletionJudge = {value}\n"
        ));
        assert_eq!(c.warnings, vec![invalid()], "{value}");
        assert_eq!(c.config.role_model("completionJudge"), None, "{value}");
    }
}

#[test]
fn t17_store_half_read_on_reload_only() {
    let d = Dir::new("t17");
    let before = d.config("[models]\ncompletionJudge = \"gemini-4-flash\"\n");
    let after = d.config("[models]\ncompletionJudge = \"gemini-4-hydrogen\"\n");
    assert_eq!(
        before.config.role_model("completionJudge"),
        Some("gemini-4-flash")
    );
    assert_eq!(
        after.config.role_model("completionJudge"),
        Some("gemini-4-hydrogen")
    );
}

#[test]
fn t08_unknown_keys_kept_and_ignored() {
    let d = Dir::new("t08");
    let c = d.config("completionJudge = false\n[gate]\ncompletionJudge = false\n");
    assert_eq!(c.config.role_model("completionJudge"), None);
    let c = d.config("[models.completionJudge]\nenabled = false\n");
    assert_eq!(c.warnings, vec![invalid()]);
    assert_eq!(c.config.role_model("completionJudge"), None);
}
