use std::{
    io::{self, Write},
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

pub struct RunReport {
    pub status: ExitStatus,
    pub elapsed: Duration,
}

fn wait_with_deadline(child: &mut Child, deadline: Instant) -> io::Result<Option<ExitStatus>> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }

        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(5));
    }
}

pub fn run(target: &Path, input: &[u8], timeout: Duration) -> io::Result<RunReport> {
    let mut command = Command::new(target);

    command
        .stdout(Stdio::null())
        .stdin(Stdio::piped())
        .stderr(Stdio::null());
    let started_at = Instant::now();

    // calculating after spawning would avoid process creation overhead being involved in duration, but InvalidInput case leaves the process hanging
    let deadline = started_at
        .checked_add(timeout)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "timeout is too large"))?;

    let mut child = command.spawn()?;
    let mut stdin_handle = child.stdin.take().expect("stdin was configured as piped");
    let write_result = stdin_handle.write_all(input);
    drop(stdin_handle);
    let outcome = wait_with_deadline(&mut child, deadline)?;
    write_result?;

    let status = match outcome {
        Some(status) => status,
        None => return Err(io::Error::new(io::ErrorKind::TimedOut, "target timed out")),
    };

    Ok(RunReport {
        status,
        elapsed: started_at.elapsed(),
    })
}
