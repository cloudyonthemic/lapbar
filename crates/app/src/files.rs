//! Where rules and the timeline are kept: ~/Library/Application Support/Seatbelt, for this person
//! only.

use std::fs::{self, DirBuilder, OpenOptions, Permissions};
use std::io::{self, Read as _, Seek as _, SeekFrom, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::PathBuf;

use seatbelt_core::{Rules, Timeline};

use crate::NAME;
use crate::mac::process;

/// How much of the end of the timeline is read at the start.
const TAIL: u64 = 1024 * 1024;

#[derive(Clone)]
pub struct Files {
    folder: PathBuf,
}

impl Files {
    /// Makes the folder. `SEATBELT_DATA_DIR` puts it elsewhere, for tests.
    pub fn open() -> io::Result<Files> {
        let folder = match std::env::var_os("SEATBELT_DATA_DIR") {
            Some(folder) => folder.into(),
            None => {
                let home = process::home().ok_or(io::ErrorKind::NotFound)?;
                PathBuf::from(home).join("Library/Application Support").join(NAME)
            }
        };
        DirBuilder::new().recursive(true).mode(0o700).create(&folder)?;
        fs::set_permissions(&folder, Permissions::from_mode(0o700))?;
        Ok(Files { folder })
    }

    pub fn folder(&self) -> &PathBuf {
        &self.folder
    }

    pub fn socket(&self) -> PathBuf {
        self.folder.join("gateway.sock")
    }

    fn rules(&self) -> PathBuf {
        self.folder.join("rules.json")
    }

    fn timeline(&self) -> PathBuf {
        self.folder.join("timeline.jsonl")
    }

    /// The rules, and what is wrong with the file if it can't be read. That file is kept next to the
    /// new one.
    pub fn load_rules(&self) -> (Rules, Option<String>) {
        let path = self.rules();
        let error = match fs::read_to_string(&path) {
            Ok(text) => match Rules::parse(&text) {
                Ok(rules) => return (rules, None),
                Err(error) => error,
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return (Rules::default(), None);
            }
            Err(error) => error.to_string(),
        };
        _ = fs::copy(&path, self.folder.join("rules.broken.json"));
        (Rules { are_lost: true, ..Rules::default() }, Some(error))
    }

    /// Replaces the file in one step, so that a crash can't leave half of it.
    pub fn save_rules(&self, rules: &Rules) -> io::Result<()> {
        let new = self.folder.join("rules.json.new");
        let mut file =
            OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&new)?;
        file.write_all(rules.to_json().as_bytes())?;
        file.sync_all()?;
        fs::rename(new, self.rules())
    }

    pub fn load_timeline(&self) -> Timeline {
        let read = || -> io::Result<String> {
            let mut file = fs::File::open(self.timeline())?;
            let length = file.metadata()?.len();
            let start = length.saturating_sub(TAIL);
            file.seek(SeekFrom::Start(start))?;
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            let text = String::from_utf8_lossy(&bytes).into_owned();
            // The first line may have lost its beginning.
            let from = if start > 0 { text.find('\n').map_or(0, |end| end + 1) } else { 0 };
            Ok(text[from..].to_owned())
        };
        Timeline::parse(&read().unwrap_or_default()).0
    }

    pub fn append(&self, lines: &str) -> io::Result<()> {
        let mut file =
            OpenOptions::new().append(true).create(true).mode(0o600).open(self.timeline())?;
        file.write_all(lines.as_bytes())
    }

    pub fn clear_timeline(&self) -> io::Result<()> {
        match fs::remove_file(self.timeline()) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    fn frozen(&self) -> PathBuf {
        self.folder.join("frozen.json")
    }

    /// Remembers which processes are paused, in case this app quits before they go on.
    pub fn save_frozen(&self, frozen: &[(i32, u64)]) {
        let path = self.frozen();
        _ = match frozen.is_empty() {
            true => fs::remove_file(path),
            false => fs::write(path, serde_json::to_string(frozen).expect("plain numbers")),
        };
    }

    pub fn load_frozen(&self) -> Vec<(i32, u64)> {
        let text = fs::read_to_string(self.frozen()).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }
}
