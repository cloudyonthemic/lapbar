//! Holds an AI agent's risky clicks until the person says yes. What is allowed is decided in
//! `seatbelt-core`; this is what connects that to macOS, and the windows.

mod files;
mod gateway;
mod guard;
mod hub;
mod mac;
mod mcp;
mod ui;

/// A working name.
pub const NAME: &str = "Seatbelt";

fn main() {
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        if let Err(error) = mcp::run() {
            eprintln!("{NAME}: {error}");
            std::process::exit(1);
        }
        return;
    }
    let files = match files::Files::open() {
        Ok(files) => files,
        Err(error) => {
            eprintln!("{NAME} can't open its folder: {error}");
            std::process::exit(1);
        }
    };
    if gateway::is_running(&files.socket()) {
        eprintln!("{NAME} is running already.");
        return;
    }
    let signals = block_signals();
    let (hub, changes) = hub::Hub::new(files);
    quit_on_signals(signals, hub.clone());
    let guard = guard::start(hub.clone());
    if let Err(error) = gateway::start(hub.clone()) {
        hub.state().trouble = Some(format!("Agents can't connect to the gateway: {error}"));
    }
    ui::run(hub, changes, guard);
}

/// Keeps signals to quit from ending the app halfway. Threads take this over from the one that
/// starts them, so it has to come first.
fn block_signals() -> libc::sigset_t {
    // SAFETY: `sigemptyset` fills in the set before anything reads it.
    unsafe {
        let mut signals = std::mem::zeroed();
        libc::sigemptyset(&mut signals);
        for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::sigaddset(&mut signals, signal);
        }
        libc::pthread_sigmask(libc::SIG_BLOCK, &signals, std::ptr::null_mut());
        signals
    }
}

/// Lets paused agents go on when this app is told to quit from outside.
fn quit_on_signals(signals: libc::sigset_t, hub: std::sync::Arc<hub::Hub>) {
    std::thread::spawn(move || {
        let mut signal = 0;
        // SAFETY: both are valid, and the signals are blocked in every thread.
        unsafe { libc::sigwait(&signals, &mut signal) };
        hub.quit();
        std::process::exit(128 + signal);
    });
}
