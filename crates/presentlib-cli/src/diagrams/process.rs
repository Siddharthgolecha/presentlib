use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const MAX_BYTES: u64 = 32 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);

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

/// Use temporary streams so neither a full pipe nor a descendant retaining a pipe can block us.
pub(super) fn run(
    cmd: Command,
    work: &Path,
    input: Option<&[u8]>,
    output_file: Option<&Path>,
) -> Result<Vec<u8>, String> {
    run_with_timeout(cmd, work, input, output_file, TIMEOUT)
}

fn run_with_timeout(
    mut cmd: Command,
    work: &Path,
    input: Option<&[u8]>,
    output_file: Option<&Path>,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let stdout_path = work.join("stdout");
    let stderr_path = work.join("stderr");
    let io = |err: std::io::Error| err.to_string();
    if let Some(input) = input {
        let path = work.join("stdin");
        fs::write(&path, input).map_err(io)?;
        cmd.stdin(File::open(path).map_err(io)?);
    } else {
        cmd.stdin(Stdio::null());
    }
    cmd.stdout(File::create(&stdout_path).map_err(io)?)
        .stderr(File::create(&stderr_path).map_err(io)?);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.spawn().map_err(|err| {
        format!(
            "could not start {}: {err}",
            cmd.get_program().to_string_lossy()
        )
    })?;
    let start = Instant::now();
    let status = loop {
        if [&stdout_path as &Path, &stderr_path]
            .into_iter()
            .chain(output_file)
            .any(|path| fs::metadata(path).is_ok_and(|meta| meta.len() > MAX_BYTES))
        {
            stop(&mut child);
            return Err("renderer output exceeds 32 MiB".into());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < timeout => std::thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                stop(&mut child);
                return Err(format!(
                    "renderer timed out after {} seconds",
                    timeout.as_secs()
                ));
            }
            Err(err) => {
                stop(&mut child);
                return Err(format!("could not wait for renderer: {err}"));
            }
        }
    };
    if !status.success() {
        let mut stderr = Vec::new();
        let _ = File::open(stderr_path).and_then(|f| f.take(4096).read_to_end(&mut stderr));
        return Err(format!(
            "renderer exited with {status}: {}",
            String::from_utf8_lossy(&stderr).trim()
        ));
    }
    read_limited(&stdout_path)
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
        let err =
            run_with_timeout(cmd, work.path(), None, None, Duration::from_millis(100)).unwrap_err();
        assert!(err.contains("timed out"), "{err}");
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}

fn stop(child: &mut Child) {
    #[cfg(unix)]
    let _ = Command::new("/bin/kill")
        .args(["-KILL", "--", &format!("-{}", child.id())])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
    let _ = child.wait();
}
