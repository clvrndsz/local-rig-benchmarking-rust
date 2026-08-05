//! Subprocess execution with a hard wall-clock timeout.
//!
//! A generated `execute`/worker-loop can deadlock, and `cargo test` will then
//! sit forever. The gate must always terminate, so every command runs in its
//! own process group and gets SIGKILLed as a group on timeout — killing just
//! the cargo pid leaves the hung test binary running.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
    pub timed_out: bool,
    pub duration: Duration,
}

pub fn run(mut cmd: Command, timeout: Duration) -> Result<Output> {
    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null());

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Detach into a new process group so the whole tree can be killed.
        cmd.process_group(0);
    }

    let start = Instant::now();
    let mut child = cmd.spawn().context("failed to spawn command")?;
    let pid = child.id();

    let mut stdout_pipe = child.stdout.take().expect("stdout piped");
    let mut stderr_pipe = child.stderr.take().expect("stderr piped");

    // Drain both pipes on their own threads. Cargo can produce far more than a
    // pipe buffer's worth of JSON, and not draining deadlocks the child.
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut buf);
        buf
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr_pipe.read_to_end(&mut buf);
        buf
    });

    let mut timed_out = false;
    let status = loop {
        match child.try_wait()? {
            Some(status) => break Some(status),
            None => {
                if start.elapsed() >= timeout {
                    timed_out = true;
                    kill_group(pid);
                    // Reap so the pipes close and the reader threads finish.
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    };

    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();

    Ok(Output {
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        success: status.map(|s| s.success()).unwrap_or(false),
        timed_out,
        duration: start.elapsed(),
    })
}

#[cfg(unix)]
fn kill_group(pid: u32) {
    // Negative pid targets the process group. Spawning `kill` avoids a libc
    // dependency for the one syscall we need.
    let _ = Command::new("kill")
        .args(["-KILL", &format!("-{pid}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(unix))]
fn kill_group(_pid: u32) {}
