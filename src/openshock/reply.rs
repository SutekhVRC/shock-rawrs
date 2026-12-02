//! What comes back from an OpenShock hub. Replies are lines starting with
//! `$SYS$|`; the hub's own log lines share the port and are skipped.

const PREFIX: &str = "$SYS$|";

/// A reply line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// `$SYS$|Success|<text>`
    Success(String),
    /// `$SYS$|Error|<text>`
    Error(String),
    /// `$SYS$|Response|<field>|<field>|...`
    Response(Vec<String>),
}

impl Reply {
    /// The reply on `line`, or `None` for anything else (a log line, an
    /// echo, a line from a newer firmware this doesn't know).
    pub fn parse(line: &str) -> Option<Self> {
        let rest = line.strip_prefix(PREFIX)?;
        let (kind, body) = rest.split_once('|').unwrap_or((rest, ""));
        match kind {
            "Success" => Some(Reply::Success(body.to_string())),
            "Error" => Some(Reply::Error(body.to_string())),
            "Response" => Some(Reply::Response(
                body.split('|').map(str::to_string).collect(),
            )),
            _ => None,
        }
    }
}

/// What `$version` prints (plain lines, not replies). A field the hub
/// didn't print is `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VersionInfo {
    pub version: Option<String>,
    pub build: Option<String>,
    pub commit: Option<String>,
    pub board: Option<String>,
    pub chip: Option<String>,
}

impl VersionInfo {
    /// Picks the `Version:`, `Build:`, `Commit:`, `Board:` and `Chip:`
    /// lines out of `lines`, skipping everything else.
    pub fn from_lines<S: AsRef<str>>(lines: &[S]) -> Self {
        let mut info = Self::default();
        for line in lines {
            let Some((key, value)) = line.as_ref().trim().split_once(':') else {
                continue;
            };
            let value = Some(value.trim().to_string());
            match key.trim() {
                "Version" => info.version = value,
                "Build" => info.build = value,
                "Commit" => info.commit = value,
                "Board" => info.board = value,
                "Chip" => info.chip = value,
                _ => {}
            }
        }
        info
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}
