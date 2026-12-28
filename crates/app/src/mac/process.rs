//! Which program is behind a process ID.

use std::ffi::{CStr, c_void};
use std::path::Path;

use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::NSString;
use seatbelt_core::rules::is_part_of_macos;

/// A program that simulates input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    /// What rules are kept under. For an app that's the app, whichever of its helpers is acting. For
    /// a script it includes the script, so that trusting one doesn't trust every other.
    pub id: String,
    pub name: String,
    /// The app it was started from, for tools without a window.
    pub from: Option<String>,
    pub pid: i32,
    /// Tells it apart from a later process with the same ID.
    pub started: u64,
    pub is_part_of_macos: bool,
}

/// An app that something lands in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Target {
    /// The bundle identifier, or the path if it has none.
    pub id: String,
    pub name: String,
    pub pid: i32,
}

const INTERPRETERS: &[&str] = &["python", "node", "ruby", "perl", "osascript", "bun", "deno"];

pub fn path(pid: i32) -> Option<String> {
    let mut path = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the buffer is as long as it says.
    let length =
        unsafe { libc::proc_pidpath(pid, path.as_mut_ptr().cast::<c_void>(), path.len() as u32) };
    (length > 0).then(|| String::from_utf8_lossy(&path[..length as usize]).into_owned())
}

struct Info {
    parent: i32,
    started: u64,
}

fn info(pid: i32) -> Option<Info> {
    // SAFETY: an all-zero value is fine for this plain struct.
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = size_of::<libc::proc_bsdinfo>() as i32;
    let into = (&raw mut info).cast::<c_void>();
    // SAFETY: the size is that of `info`.
    let length = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, into, size) };
    (length == size).then(|| Info {
        parent: info.pbi_ppid as i32,
        started: info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec,
    })
}

/// When the process started, in microseconds. `None` if it's gone.
pub fn started(pid: i32) -> Option<u64> {
    info(pid).map(|info| info.started)
}

pub fn parent(pid: i32) -> Option<i32> {
    info(pid).map(|info| info.parent)
}

/// The command line, without the program itself.
fn arguments(pid: i32) -> Vec<String> {
    let mut name = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut buffer = vec![0u8; 64 * 1024];
    let mut length = buffer.len();
    // SAFETY: the buffer is as long as `length` says, and nothing is set.
    let status = unsafe {
        let into = buffer.as_mut_ptr().cast::<c_void>();
        libc::sysctl(name.as_mut_ptr(), 3, into, &mut length, std::ptr::null_mut(), 0)
    };
    if status != 0 || length < 4 {
        return Vec::new();
    }
    // The number of arguments, the path, zeroes up to a boundary, then the arguments themselves.
    let count = i32::from_ne_bytes(buffer[..4].try_into().expect("four bytes")).max(0) as usize;
    let rest = &buffer[4..length];
    let after_path = rest.iter().position(|byte| *byte == 0).unwrap_or(rest.len());
    let rest = &rest[after_path..];
    let start = rest.iter().position(|byte| *byte != 0).unwrap_or(rest.len());
    rest[start..]
        .split(|byte| *byte == 0)
        .take(count)
        .skip(1)
        .map(|argument| String::from_utf8_lossy(argument).into_owned())
        .collect()
}

/// The outermost app that a path is in: helpers belong to the app that brings them.
fn app_in(path: &str) -> Option<(&str, &str)> {
    let end = path.find(".app/")? + 4;
    let app = &path[..end];
    Some((app, Path::new(app).file_stem()?.to_str()?))
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The app that a process was started from, by way of its parents.
fn started_from(pid: i32) -> Option<String> {
    let mut pid = pid;
    for _ in 0..12 {
        pid = parent(pid).filter(|parent| *parent > 1)?;
        if let Some((_, name)) = path(pid).as_deref().and_then(app_in) {
            return Some(name.to_owned());
        }
    }
    None
}

pub fn agent(pid: i32) -> Agent {
    let started = started(pid).unwrap_or(0);
    let Some(path) = path(pid) else {
        // It has quit already. Its rules can't be looked up, so it gets the usual ones.
        let name = "A program that has quit".to_owned();
        let id = "unknown".to_owned();
        return Agent { id, name, from: None, pid, started, is_part_of_macos: false };
    };
    let is_part_of_macos = is_part_of_macos(&path);
    let program = file_name(&path);
    let agent = Agent {
        id: path.clone(),
        name: program.to_owned(),
        from: None,
        pid,
        started,
        is_part_of_macos,
    };
    if INTERPRETERS.iter().any(|name| program.to_lowercase().starts_with(name)) {
        let script = arguments(pid).into_iter().find(|argument| !argument.starts_with('-'));
        // Code that was given on the command line isn't a name for anything.
        let script = script.filter(|script| !script.contains(char::is_whitespace));
        let (id, name) = match script {
            Some(script) => {
                (format!("{path} {script}"), format!("{} ({program})", file_name(&script)))
            }
            None => (path.clone(), program.to_owned()),
        };
        return Agent { id, name, from: started_from(pid), ..agent };
    }
    if let Some((app, name)) = app_in(&path) {
        return Agent { id: app.to_owned(), name: name.to_owned(), ..agent };
    }
    Agent { from: started_from(pid), ..agent }
}

pub fn target(pid: i32) -> Target {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid);
    let path = || path(pid).unwrap_or_default();
    let id = app.as_ref().and_then(|app| app.bundleIdentifier()).map(|id| id.to_string());
    let name = app.as_ref().and_then(|app| app.localizedName()).map(|name| name.to_string());
    Target {
        id: id.unwrap_or_else(path),
        name: name.unwrap_or_else(|| file_name(&path()).to_owned()),
        pid,
    }
}

/// The name of an app that may not be running.
pub fn app_name(id: &str) -> Option<String> {
    let id = NSString::from_str(id);
    let url = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&id)?;
    Some(Path::new(&url.path()?.to_string()).file_stem()?.to_str()?.to_owned())
}

/// Pauses a process, or lets it go on. Tells whether that worked.
pub fn freeze(pid: i32, started_then: u64, is_frozen: bool) -> bool {
    if pid <= 1 || started(pid) != Some(started_then) {
        return false;
    }
    let signal = if is_frozen { libc::SIGSTOP } else { libc::SIGCONT };
    // SAFETY: plain system call.
    unsafe { libc::kill(pid, signal) == 0 }
}

/// Whether this app was started by that process, or by one that it started.
pub fn is_ancestor_of_this(pid: i32) -> bool {
    let mut next = std::process::id() as i32;
    while let Some(up) = parent(next).filter(|up| *up > 1) {
        if up == pid {
            return true;
        }
        next = up;
    }
    false
}

/// The name of the person's home folder, to keep it out of what is shown.
pub fn home() -> Option<String> {
    std::env::var("HOME").ok().or_else(|| {
        // SAFETY: getpwuid gives null or a valid entry, which is copied at once.
        unsafe {
            let entry = libc::getpwuid(libc::getuid());
            (!entry.is_null())
                .then(|| CStr::from_ptr((*entry).pw_dir).to_string_lossy().into_owned())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_belong_to_their_app() {
        let helper = "/Applications/Chat.app/Contents/Helpers/Hands.app/Contents/MacOS/Hands";
        assert_eq!(app_in(helper), Some(("/Applications/Chat.app", "Chat")));
        assert_eq!(app_in("/usr/local/bin/cliclick"), None);
    }

    #[test]
    fn knows_its_own_process() {
        let agent = agent(std::process::id() as i32);
        assert!(agent.name.starts_with("seatbelt"), "{agent:?}");
        assert!(agent.started > 0 && !agent.is_part_of_macos);
    }

    #[test]
    fn names_scripts() {
        let mut child = std::process::Command::new("/bin/sh")
            .args(["-c", "exec /usr/bin/perl /dev/stdin some-argument"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(400));
        let agent = agent(child.id() as i32);
        _ = child.kill();
        _ = child.wait();
        assert!(agent.name.starts_with("stdin (perl"), "{agent:?}");
        assert!(agent.id.ends_with(" /dev/stdin"), "{agent:?}");
    }
}
