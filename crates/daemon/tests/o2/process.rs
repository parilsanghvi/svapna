//! One process, told from a later one that Windows gave the same id (#327).

use std::process::Command;
use std::time::{Duration, Instant};

/// A process as it was seen running.
#[derive(Debug, PartialEq, Eq)]
pub struct Process {
    id: u32,
    /// Its start time and name, or that they couldn't be read.
    seen: String,
}

impl Process {
    /// The process that has this id now, if any.
    pub fn with(id: u32) -> Option<Self> {
        let script = format!(
            "try {{ $p = [Diagnostics.Process]::GetProcessById({id}) }} catch [ArgumentException] {{ 'gone'; exit }}
            try {{ \"$($p.StartTime.ToFileTimeUtc()) $($p.ProcessName)\" }} catch {{ 'unread' }}"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
            .expect("powershell");
        let seen = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        assert!(!seen.is_empty(), "{out:?}");
        (seen != "gone").then_some(Self { id, seen })
    }

    /// Whether it still runs; one that can't be read counts as this one.
    pub fn runs(&self) -> bool {
        Self::with(self.id).is_some_and(|now| now == *self || now.seen == "unread")
    }

    pub async fn gone(&self) {
        let end = Instant::now() + Duration::from_secs(10);
        while self.runs() {
            assert!(Instant::now() < end, "still runs: {self:?}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}
