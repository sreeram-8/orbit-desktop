#![windows_subsystem = "windows"]

// Compiled as the rf-app binary, retaining its resources and companion binaries.
// The upstream library reads its arguments directly from the operating system.
use std::{env, path::PathBuf, process::{Command, ExitCode}};

#[allow(unreachable_code)]
fn main() -> ExitCode {
    let Ok(exe) = env::current_exe() else { return ExitCode::FAILURE };
    let first = env::args_os().nth(1);
    let mode = first.as_ref().and_then(|arg| arg.to_str());
    let desktop = exe.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("orbit-desktop"));
    let files_requested = env::var_os("ORBIT_MODE").as_deref() == Some("files".as_ref());
    if mode == Some("tasks") || (first.is_none() && desktop && !files_requested) {
        return match orbit_desktop::run(mode != Some("tasks")) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    if mode == Some("files") {
        // Strip the suite subcommand before the unmodified Windows parser sees it.
        return match Command::new(exe).env("ORBIT_MODE", "files")
            .args(env::args_os().skip(2)).spawn() {
            Ok(_) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }

    let Some(local) = env::var_os("LOCALAPPDATA") else { return ExitCode::FAILURE };
    let config = PathBuf::from(local).join("Orbit Desktop").join("Files");
    if std::fs::create_dir_all(&config).is_err() { return ExitCode::FAILURE; }
    // Windows-only binary, before any GUI, media or worker threads start.
    unsafe {
        env::remove_var("ORBIT_MODE");
        env::set_var("RUSTYFILES_CONFIG_DIR", config);
        env::set_var("RUSTYFILES_INSTANCE", "orbit-desktop");
    }
    rf_app::main();
    rf_app::end_after_pdf(0);
    ExitCode::SUCCESS
}
