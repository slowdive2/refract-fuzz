use std::{
    io::{self, Write},
    path::Path,
    process::{Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

pub struct RunReport {
    pub status: ExitStatus,
    pub elapsed: Duration,
}

pub fn run(target: &Path, input: &[u8]) -> io::Result<RunReport> {
    let mut command = Command::new(target);

    command
        .stdout(Stdio::null())
        .stdin(Stdio::piped())
        .stderr(Stdio::null());
    let started_at = Instant::now();
    let mut child = command.spawn()?;
    let mut stdin_handle = child.stdin.take().expect("stdin was configured as piped");
    let write_result = stdin_handle.write_all(input);
    drop(stdin_handle);
    let status = child.wait()?;
    write_result?;

    Ok(RunReport {
        status,
        elapsed: started_at.elapsed(),
    })
}
