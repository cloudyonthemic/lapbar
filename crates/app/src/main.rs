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
    let (hub, changes) = hub::Hub::new(files);
    let guard = guard::start(hub.clone());
    if let Err(error) = gateway::start(hub.clone()) {
        hub.state().trouble = Some(format!("Agents can't connect to the gateway: {error}"));
    }
    ui::run(hub, changes, guard);
}
