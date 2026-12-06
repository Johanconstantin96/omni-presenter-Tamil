//! Thuthi: externe Programme (ffmpeg, ffprobe, …) unter Windows ohne Konsolenfenster starten.
use std::process::Command;

/// Wie `Command::new`, aber unter Windows mit `CREATE_NO_WINDOW`, damit die App keine
/// schwarzen Konsolenfenster aufpoppen lässt.
pub fn hidden(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}
