use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const MAX_BYTES: u64 = 32 * 1024 * 1024;

pub(super) fn read_limited(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|err| format!("could not read renderer output: {err}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("renderer output exceeds 32 MiB".into());
    }
    Ok(bytes)
}

/// What a renderer process reads and writes: its scratch directory, stdin bytes, and an extra
/// output file that must stay within the size limit.
#[derive(Clone, Copy)]
pub(crate) struct Invocation<'a> {
    pub(crate) work: &'a Path,
    pub(crate) input: Option<&'a [u8]>,
    pub(crate) output_file: Option<&'a Path>,
}

/// Use temporary streams so neither a full pipe nor a descendant retaining a pipe can block us.
pub(crate) fn run(cmd: Command, invocation: Invocation<'_>) -> Result<Vec<u8>, String> {
    run_with_timeout(
        cmd,
        invocation,
        presentlib_ir::security::limits().diagram_timeout,
    )
}

/// Where a renderer's streams are redirected, and which extra file must stay within the size limit.
struct Streams<'a> {
    stdout: PathBuf,
    stderr: PathBuf,
    output_file: Option<&'a Path>,
}

impl Streams<'_> {
    fn exceeds_limit(&self) -> bool {
        [&self.stdout as &Path, &self.stderr]
            .into_iter()
            .chain(self.output_file)
            .any(|path| fs::metadata(path).is_ok_and(|meta| meta.len() > MAX_BYTES))
    }
}

pub(crate) fn run_with_timeout(
    mut cmd: Command,
    invocation: Invocation<'_>,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let streams = Streams {
        stdout: invocation.work.join("stdout"),
        stderr: invocation.work.join("stderr"),
        output_file: invocation.output_file,
    };
    redirect_streams(&mut cmd, invocation, &streams)?;
    let mut child = spawn(&mut cmd)?;
    let status = wait_within_limits(&mut child, &streams, timeout)?;
    if !status.success() {
        return Err(failure_message(status, &streams.stderr));
    }
    read_limited(&streams.stdout)
}

fn redirect_streams(
    cmd: &mut Command,
    invocation: Invocation<'_>,
    streams: &Streams<'_>,
) -> Result<(), String> {
    let io = |err: std::io::Error| err.to_string();
    if let Some(input) = invocation.input {
        let path = invocation.work.join("stdin");
        fs::write(&path, input).map_err(io)?;
        cmd.stdin(File::open(path).map_err(io)?);
    } else {
        cmd.stdin(Stdio::null());
    }
    cmd.stdout(File::create(&streams.stdout).map_err(io)?)
        .stderr(File::create(&streams.stderr).map_err(io)?);
    Ok(())
}

fn spawn(cmd: &mut Command) -> Result<Child, String> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd.spawn().map_err(|err| {
        format!(
            "could not start {}: {err}",
            cmd.get_program().to_string_lossy()
        )
    })
}

/// Wait for exit, killing the child if it writes too much or runs too long.
fn wait_within_limits(
    child: &mut Child,
    streams: &Streams<'_>,
    timeout: Duration,
) -> Result<ExitStatus, String> {
    let start = Instant::now();
    loop {
        if streams.exceeds_limit() {
            stop(child);
            return Err("renderer output exceeds 32 MiB".into());
        }
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if start.elapsed() < timeout => std::thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                stop(child);
                return Err(format!(
                    "renderer timed out after {} seconds",
                    timeout.as_secs()
                ));
            }
            Err(err) => {
                stop(child);
                return Err(format!("could not wait for renderer: {err}"));
            }
        }
    }
}

fn failure_message(status: ExitStatus, stderr_path: &Path) -> String {
    let mut stderr = Vec::new();
    let _ = File::open(stderr_path).and_then(|f| f.take(4096).read_to_end(&mut stderr));
    format!(
        "renderer exited with {status}: {}",
        String::from_utf8_lossy(&stderr).trim()
    )
}

fn stop(child: &mut Child) {
    #[cfg(unix)]
    let _ = Command::new("/bin/kill")
        .args(["-KILL", "--", &format!("-{}", child.id())])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    // Windows has no Unix process groups. taskkill is best-effort: it can
    // fail for detached or inaccessible descendants, so still kill the child.
    #[cfg(windows)]
    stop_windows_tree(child.id());
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(windows)]
fn stop_windows_tree(pid: u32) {
    let Ok(mut killer) = Command::new("taskkill.exe")
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        match killer.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => break,
        }
    }
    let _ = killer.kill();
    let _ = killer.wait();
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn terminates_a_slow_renderer_without_waiting_for_descendant_streams() {
        let work = tempfile::tempdir().unwrap();
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "sleep 20 & wait"]);
        let start = Instant::now();
        let invocation = Invocation {
            work: work.path(),
            input: None,
            output_file: None,
        };
        let err = run_with_timeout(cmd, invocation, Duration::from_millis(100)).unwrap_err();
        assert!(err.contains("timed out"), "{err}");
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}
