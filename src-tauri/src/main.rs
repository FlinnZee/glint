// no console window behind the dock in release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // `glint.exe --guard <pid>` is the watcher copy, see shell/guard.rs
    if let Some(at) = args.iter().position(|a| a == glint_lib::GUARD_FLAG) {
        if let Some(pid) = args.get(at + 1).and_then(|p| p.parse::<u32>().ok()) {
            glint_lib::run_guard(pid);
        }
        return;
    }

    // `glint.exe --restore`: the installer runs this before it touches any files
    if args.iter().any(|a| a == glint_lib::RESTORE_FLAG) {
        glint_lib::restore();
        return;
    }

    glint_lib::run();
}
