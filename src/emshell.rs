//! Emergency shell — a minimal, safe command dispatcher for rescue
//! situations where the normal userspace is broken.
//!
//! Unlike a real shell it does NOT spawn `/bin/sh`; it implements a
//! small whitelist of builtins directly, so it works even when core
//! userspace binaries are missing. Commands:
//!
//!   help            list commands
//!   pwd, cd <dir>   working directory
//!   ls [dir]        list directory (one per line)
//!   cat <file>      print file
//!   echo <text>     print text
//!   date            current time
//!   uname [-a]      kernel info from /proc
//!   uptime          from /proc/uptime
//!   ps              process list from /proc
//!   df [dir]        filesystem usage via statvfs
//!   free            memory from /proc/meminfo
//!   env             environment variables
//!   exit, quit      leave the shell
//!
//! All paths are resolved against the shell's own cwd. No globbing,
//! no pipes, no redirection — arguments are literal.

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

/// Errors executing a builtin.
#[derive(Debug)]
pub enum ShellError {
    /// Unknown command
    UnknownCommand(String),
    /// I/O failure
    Io(String),
    /// Bad usage
    Usage(String),
}

impl std::fmt::Display for ShellError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownCommand(c) => write!(f, "unknown command: {c} (try 'help')"),
            Self::Io(m) => write!(f, "i/o: {m}"),
            Self::Usage(m) => write!(f, "usage: {m}"),
        }
    }
}

impl std::error::Error for ShellError {}

/// A minimal emergency shell with its own cwd.
pub struct EmergencyShell {
    cwd: PathBuf,
    /// Set by `exit`/`quit`.
    should_exit: bool,
}

/// Command names for `help`.
pub const COMMANDS: &[&str] = &[
    "help", "pwd", "cd", "ls", "cat", "echo", "date", "uname", "uptime", "ps", "df", "free", "env",
    "exit",
];

impl Default for EmergencyShell {
    fn default() -> Self {
        Self::new()
    }
}

impl EmergencyShell {
    /// New shell starting in the process cwd (or `/` if unavailable).
    pub fn new() -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        Self {
            cwd,
            should_exit: false,
        }
    }

    /// New shell rooted at a specific directory.
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self {
            cwd: dir.into(),
            should_exit: false,
        }
    }

    /// Current working directory.
    pub fn cwd(&self) -> &Path {
        &self.cwd
    }

    /// Whether `exit` was issued.
    pub fn should_exit(&self) -> bool {
        self.should_exit
    }

    /// Resolve a possibly-relative path against the shell cwd.
    fn resolve(&self, arg: Option<&str>, default: &str) -> PathBuf {
        let p = arg.unwrap_or(default);
        let pb = PathBuf::from(p);
        if pb.is_absolute() {
            pb
        } else {
            self.cwd.join(pb)
        }
    }

    /// Execute one command line (already split into tokens).
    /// Returns output text, or None for `exit`.
    pub fn exec_tokens(&mut self, tokens: &[&str]) -> Result<String, ShellError> {
        if tokens.is_empty() {
            return Ok(String::new());
        }
        let cmd = tokens[0];
        let args = &tokens[1..];
        match cmd {
            "help" => Ok(help_text()),
            "pwd" => Ok(format!("{}\n", self.cwd.display())),
            "cd" => {
                if args.len() > 1 {
                    return Err(ShellError::Usage("cd <dir>".into()));
                }
                let target = self.resolve(args.first().copied(), "~");
                let target = if target == Path::new("~") {
                    home_dir().unwrap_or_else(|| PathBuf::from("/"))
                } else {
                    target
                };
                if !target.is_dir() {
                    return Err(ShellError::Io(format!(
                        "{}: not a directory",
                        target.display()
                    )));
                }
                // canonicalize to keep cwd absolute & symlink-free-ish
                self.cwd = std::fs::canonicalize(&target).unwrap_or(target);
                Ok(String::new())
            }
            "ls" => {
                if args.len() > 1 {
                    return Err(ShellError::Usage("ls [dir]".into()));
                }
                let dir = self.resolve(args.first().copied(), ".");
                let rd = std::fs::read_dir(&dir)
                    .map_err(|e| ShellError::Io(format!("{}: {e}", dir.display())))?;
                let mut names: Vec<String> = rd
                    .flatten()
                    .map(|e| {
                        let mut n = e.file_name().to_string_lossy().to_string();
                        if e.path().is_dir() {
                            n.push('/');
                        }
                        n
                    })
                    .collect();
                names.sort();
                Ok(if names.is_empty() {
                    String::new()
                } else {
                    names.join("\n") + "\n"
                })
            }
            "cat" => {
                if args.is_empty() {
                    return Err(ShellError::Usage("cat <file>".into()));
                }
                let mut out = String::new();
                for a in args {
                    let p = self.resolve(Some(a), "");
                    let text = std::fs::read_to_string(&p)
                        .map_err(|e| ShellError::Io(format!("{}: {e}", p.display())))?;
                    out.push_str(&text);
                    if !text.ends_with('\n') {
                        out.push('\n');
                    }
                }
                Ok(out)
            }
            "echo" => Ok(args.join(" ") + "\n"),
            "date" => Ok(format!("{}\n", chrono_free_date())),
            "uname" => {
                let all = args.contains(&"-a") || args.contains(&"--all");
                let release = std::fs::read_to_string("/proc/sys/kernel/osrelease")
                    .unwrap_or_else(|_| "unknown".into())
                    .trim()
                    .to_string();
                let machine = std::fs::read_to_string("/proc/sys/kernel/ostype")
                    .map(|s| s.trim().to_lowercase())
                    .unwrap_or_else(|_| "linux".into());
                let hostname = std::fs::read_to_string("/proc/sys/kernel/hostname")
                    .unwrap_or_else(|_| "?".into())
                    .trim()
                    .to_string();
                if all {
                    Ok(format!(
                        "{machine} {hostname} {release} SigmaOS emergency\n"
                    ))
                } else {
                    Ok(format!("{release}\n"))
                }
            }
            "uptime" => {
                let up = std::fs::read_to_string("/proc/uptime")
                    .map_err(|e| ShellError::Io(format!("/proc/uptime: {e}")))?;
                let secs: f64 = up
                    .split_whitespace()
                    .next()
                    .unwrap_or("0")
                    .parse()
                    .unwrap_or(0.0);
                Ok(format!("up {} (emergency shell)\n", fmt_duration(secs)))
            }
            "ps" => {
                let mut out = String::from("PID\tCOMM\n");
                if let Ok(rd) = std::fs::read_dir("/proc") {
                    let mut rows: Vec<(u32, String)> = Vec::new();
                    for e in rd.flatten() {
                        let name = e.file_name().to_string_lossy().to_string();
                        if let Ok(pid) = name.parse::<u32>() {
                            let comm = std::fs::read_to_string(e.path().join("comm"))
                                .map(|s| s.trim().to_string())
                                .unwrap_or_else(|_| "?".into());
                            rows.push((pid, comm));
                        }
                    }
                    rows.sort();
                    for (pid, comm) in rows {
                        out.push_str(&format!("{pid}\t{comm}\n"));
                    }
                }
                Ok(out)
            }
            "df" => {
                let dir = self.resolve(args.first().copied(), ".");
                // Prefer the real `df -P <dir>` (POSIX output) when present;
                // fall back to the mount table from /proc/mounts.
                if let Ok(o) = std::process::Command::new("df")
                    .arg("-P")
                    .arg(&dir)
                    .output()
                {
                    if o.status.success() {
                        return Ok(String::from_utf8_lossy(&o.stdout).to_string());
                    }
                }
                let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
                let mut out = String::new();
                for line in mounts.lines() {
                    let f: Vec<&str> = line.split_whitespace().collect();
                    if f.len() >= 2 {
                        out.push_str(&format!("{} on {} ({})\n", f[0], f[1], f[2]));
                    }
                }
                Ok(out)
            }
            "free" => {
                let mem = std::fs::read_to_string("/proc/meminfo")
                    .map_err(|e| ShellError::Io(format!("meminfo: {e}")))?;
                let mut total = 0u64;
                let mut avail = 0u64;
                for line in mem.lines() {
                    if line.starts_with("MemTotal:") {
                        total = line
                            .split_whitespace()
                            .nth(1)
                            .unwrap_or("0")
                            .parse()
                            .unwrap_or(0);
                    } else if line.starts_with("MemAvailable:") {
                        avail = line
                            .split_whitespace()
                            .nth(1)
                            .unwrap_or("0")
                            .parse()
                            .unwrap_or(0);
                    }
                }
                Ok(format!(
                    "MemTotal: {} kB\nMemAvailable: {} kB\n",
                    total, avail
                ))
            }
            "env" => {
                let mut out = String::new();
                for (k, v) in std::env::vars() {
                    out.push_str(&format!("{k}={v}\n"));
                }
                Ok(out)
            }
            "exit" | "quit" => {
                self.should_exit = true;
                Ok(String::new())
            }
            other => Err(ShellError::UnknownCommand(other.to_string())),
        }
    }

    /// Execute a raw command line: whitespace-split (no quoting —
    /// emergency shell keeps it simple and predictable).
    pub fn exec_line(&mut self, line: &str) -> Result<String, ShellError> {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        self.exec_tokens(&tokens)
    }

    /// Interactive REPL on the given reader/writer until `exit` or EOF.
    pub fn repl<R: BufRead, W: Write>(&mut self, reader: R, mut writer: W) -> io::Result<()> {
        writeln!(
            writer,
            "SigmaOS emergency shell — 'help' for commands, 'exit' to quit"
        )?;
        writer.flush()?;
        for line in reader.lines() {
            let line = line?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            match self.exec_line(trimmed) {
                Ok(out) => {
                    if !out.is_empty() {
                        write!(writer, "{out}")?;
                    }
                }
                Err(e) => {
                    writeln!(writer, "error: {e}")?;
                }
            }
            writer.flush()?;
            if self.should_exit {
                break;
            }
        }
        Ok(())
    }
}

fn help_text() -> String {
    let mut s = String::from("commands:\n");
    for c in COMMANDS {
        s.push_str(&format!("  {c}\n"));
    }
    s.push_str("no pipes/globs/redirects — arguments are literal\n");
    s
}

fn home_dir() -> Option<PathBuf> {
    std::env::var("HOME").ok().map(PathBuf::from)
}

/// Date without chrono: read /proc/driver/rtc or use `date` fallback —
/// simplest correct-enough source is the `date` binary; fall back to
/// /proc/uptime-based note if missing.
fn chrono_free_date() -> String {
    // Try `date` binary first (present on virtually all systems even in
    // rescue); fall back to a manual civil-from-days computation.
    match std::process::Command::new("date")
        .arg("+%Y-%m-%d %H:%M:%S %Z")
        .output()
    {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => {
            // days since epoch -> civil date (Howard Hinnant algorithm)
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let days = secs.div_euclid(86400);
            let (y, m, d) = civil_from_days(days);
            let sod = secs.rem_euclid(86400);
            format!(
                "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC",
                sod / 3600,
                (sod % 3600) / 60,
                sod % 60
            )
        }
    }
}

/// Days since 1970-01-01 -> (year, month, day). Hinnant's algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn fmt_duration(secs: f64) -> String {
    let s = secs as u64;
    let (d, h, m) = (s / 86400, (s % 86400) / 3600, (s % 3600) / 60);
    if d > 0 {
        format!("{d} day(s), {h:02}:{m:02}")
    } else {
        format!("{h:02}:{m:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_commands() {
        let mut sh = EmergencyShell::at("/tmp");
        assert!(sh.exec_line("pwd").unwrap().contains("/tmp"));
        assert!(sh.exec_line("echo hello world").unwrap() == "hello world\n");
        assert!(sh.exec_line("ls").is_ok());
        assert!(sh.exec_line("uname -a").is_ok());
        assert!(sh.exec_line("free").unwrap().contains("MemTotal"));
        assert!(sh.exec_line("cat /etc/hostname").is_ok());
        assert!(sh.exec_line("date").is_ok());
        assert!(sh.exec_line("uptime").is_ok());
        assert!(sh.exec_line("ps").unwrap().contains("PID"));
        assert!(sh.exec_line("df").unwrap().contains("on"));
        assert!(sh.exec_line("env").unwrap().contains('='));
        assert!(sh.exec_line("help").unwrap().contains("commands"));
    }

    #[test]
    fn cd_and_exit() {
        let mut sh = EmergencyShell::new();
        sh.exec_line("cd /tmp").unwrap();
        assert_eq!(sh.cwd(), Path::new("/tmp"));
        sh.exec_line("exit").unwrap();
        assert!(sh.should_exit());
    }

    #[test]
    fn unknown_and_usage() {
        let mut sh = EmergencyShell::new();
        assert!(matches!(
            sh.exec_line("bogus"),
            Err(ShellError::UnknownCommand(_))
        ));
        assert!(matches!(sh.exec_line("cd a b"), Err(ShellError::Usage(_))));
        assert!(matches!(sh.exec_line("cat"), Err(ShellError::Usage(_))));
    }

    #[test]
    fn civil_date_known() {
        // 1970-01-01
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        // 2000-02-29 (leap)
        assert_eq!(civil_from_days(11016), (2000, 2, 29));
    }
}
