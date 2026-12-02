#[cfg(target_os = "linux")]
mod desktop;

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    match desktop::run() {
        Ok(code) => std::process::ExitCode::from(code as u8),
        Err(error) => {
            eprintln!("scTerra: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() -> std::process::ExitCode {
    eprintln!("This build of the Rust desktop browser supports Linux.");
    std::process::ExitCode::FAILURE
}
