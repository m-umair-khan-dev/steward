// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Running engines with no network, no home folder and no other files: only
//! the system's programs and libraries (read-only), the one input
//! (read-only, at `/tmp/in/input.<ext>`) and a fresh output folder
//! (`/tmp/out`), both inside the sandbox's own empty `/tmp`.
//!
//! They sit under `/tmp` because Ubuntu's AppArmor profiles for some
//! engines (Ghostscript's `gs` profile, Ubuntu 25.04 and later) only allow
//! files under the home folder, `/mnt`, `/media` and `/tmp`, and AppArmor
//! checks the path as the engine sees it inside the sandbox. `/in` and
//! `/out` were refused.
//!
//! Uses bubblewrap (`bwrap`). Where it is missing or cannot start (some
//! containers, strict snaps, Flatpak), engines run unsandboxed and
//! [`Sandbox::kind`] says so, so the user can be told. `PIVOT_NO_SANDBOX=1`
//! forces that fallback, so it stays tested.
//!
//! `/proc` is not mounted, except for LibreOffice, which will not start
//! without it. LibreOffice gets a fresh `/proc` of the sandbox's own
//! processes where bubblewrap can mount one (a desktop); where it cannot
//! (Docker refuses it, as Steward's ADR 0005 found), the `/proc` the
//! container already shows is bound read-only, as that ADR measured works.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Programs that need `/proc` (by file name).
const NEEDS_PROC: [&str; 3] = ["soffice", "soffice.bin", "libreoffice"];

/// How `/proc` is given to a program that needs it: a fresh mount, or the
/// one already there, read-only. Found once, by trying.
fn proc_args(bwrap: &Path) -> &'static [&'static str] {
    static FOUND: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let fresh = *FOUND.get_or_init(|| {
        Command::new(bwrap)
            .args([
                "--unshare-all",
                "--die-with-parent",
                "--ro-bind",
                "/usr",
                "/usr",
                "--proc",
                "/proc",
                "--",
                "/usr/bin/true",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    });
    if fresh {
        &["--proc", "/proc"]
    } else {
        &["--ro-bind", "/proc", "/proc"]
    }
}

/// Where the input and output folder appear inside the sandbox.
pub const IN_DIR: &str = "/tmp/in";
pub const OUT_DIR: &str = "/tmp/out";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sandbox {
    Bwrap(PathBuf),
    None,
}

impl Sandbox {
    /// Finds bubblewrap and checks it can start a process here.
    pub fn detect() -> Sandbox {
        if std::env::var_os("PIVOT_NO_SANDBOX").is_some_and(|v| v == "1") {
            return Sandbox::None;
        }
        let Some(bwrap) = crate::engine::find_program("bwrap") else {
            return Sandbox::None;
        };
        let candidate = Sandbox::Bwrap(bwrap);
        let Some(dir) = crate::engine::probe_dir("sandbox-check") else {
            return Sandbox::None;
        };
        let works = candidate
            .command(Path::new("/usr/bin/true"), &[], None, &dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        let _ = std::fs::remove_dir_all(&dir);
        if works { candidate } else { Sandbox::None }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Sandbox::Bwrap(_) => "bwrap",
            Sandbox::None => "none",
        }
    }

    pub fn is_on(&self) -> bool {
        matches!(self, Sandbox::Bwrap(_))
    }

    /// A command running `program args`. `input` is `(real path, name
    /// inside /in)`. `out_dir` is the real output folder, writable.
    pub fn command(
        &self,
        program: &Path,
        args: &[OsString],
        input: Option<(&Path, &str)>,
        out_dir: &Path,
    ) -> Command {
        self.command_with(program, args, input.as_slice(), out_dir)
    }

    /// [`Sandbox::command`] with any number of inputs, each read-only under
    /// [`IN_DIR`] by its name.
    pub fn command_with(
        &self,
        program: &Path,
        args: &[OsString],
        inputs: &[(&Path, &str)],
        out_dir: &Path,
    ) -> Command {
        let Sandbox::Bwrap(bwrap) = self else {
            let mut c = Command::new(program);
            c.args(args).current_dir(out_dir).stdin(Stdio::null());
            return c;
        };
        let mut c = Command::new(bwrap);
        c.stdin(Stdio::null());
        c.args([
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--clearenv",
            "--setenv",
            "PATH",
            "/usr/bin:/bin",
            "--setenv",
            "LANG",
            "C.UTF-8",
            "--setenv",
            "HOME",
            "/tmp",
            "--ro-bind",
            "/usr",
            "/usr",
            "--dev",
            "/dev",
            "--tmpfs",
            "/tmp",
        ]);
        // Merged /usr links, or the real folders on older layouts.
        for top in ["bin", "sbin", "lib", "lib32", "lib64"] {
            let path = Path::new("/").join(top);
            match std::fs::read_link(&path) {
                Ok(target) => {
                    c.arg("--symlink").arg(target).arg(&path);
                }
                Err(_) if path.is_dir() => {
                    c.arg("--ro-bind").arg(&path).arg(&path);
                }
                Err(_) => {}
            }
        }
        // Only what programs need from /etc: the linker cache, alternatives
        // (shared libraries are found through them on Debian and Ubuntu),
        // fonts for rendering, and LibreOffice's settings, which Debian and
        // Ubuntu keep there.
        for etc in [
            "/etc/ld.so.cache",
            "/etc/alternatives",
            "/etc/fonts",
            "/etc/libreoffice",
        ] {
            c.arg("--ro-bind-try").arg(etc).arg(etc);
        }
        // A program of Pivot's own outside /usr (its PDF to Markdown helper
        // in a build folder or ~/.local) is shown read-only where it is.
        if program.is_absolute()
            && !["/usr", "/bin", "/sbin", "/lib", "/lib32", "/lib64"]
                .iter()
                .any(|top| program.starts_with(top))
        {
            c.arg("--ro-bind").arg(program).arg(program);
        }
        for (real, name) in inputs {
            c.arg("--ro-bind")
                .arg(real)
                .arg(Path::new(IN_DIR).join(name));
        }
        if program
            .file_name()
            .is_some_and(|n| NEEDS_PROC.iter().any(|p| n == *p))
        {
            c.args(proc_args(bwrap));
        }
        c.arg("--bind").arg(out_dir).arg(OUT_DIR);
        c.arg("--chdir").arg(OUT_DIR);
        c.arg("--").arg(program).args(args);
        c
    }

    /// The path a plan should write for the input and the output folder.
    pub fn paths_for(
        &self,
        real_input: &Path,
        input_name: &str,
        real_out: &Path,
    ) -> (PathBuf, PathBuf) {
        match self {
            Sandbox::Bwrap(_) => (Path::new(IN_DIR).join(input_name), PathBuf::from(OUT_DIR)),
            Sandbox::None => (real_input.to_path_buf(), real_out.to_path_buf()),
        }
    }
}

/// True if `name` is a single, harmless path component.
pub fn safe_component(name: &OsStr) -> bool {
    let b = std::os::unix::ffi::OsStrExt::as_bytes(name);
    !b.is_empty() && b != b"." && b != b".." && !b.contains(&b'/') && !b.contains(&0)
}
