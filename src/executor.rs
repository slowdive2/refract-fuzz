use std::{
    io::{self, Write}, path::Path, process::{Child, ChildStdin, Command, ExitStatus, Stdio}, thread, time::{Duration, Instant},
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

fn wait_for_write(child: &mut Child, mut stdin_handle: ChildStdin, input: &[u8], deadline: Instant) -> io::Result<()> {
    thread::scope(|scope| {
        let write_thread = scope.spawn(|| -> io::Result<()> {
            let write_result = stdin_handle.write_all(&input);
            drop(stdin_handle);
            write_result
        });

        loop {
            if write_thread.is_finished() {
                break;
            }

            if Instant::now() >= deadline {
                child.kill()?;
                child.wait()?;
                // The pipe may have been passed to another process so calling join would block this thread.
                if write_thread.is_finished() {
                    if let Ok(Err(err)) = write_thread.join() && err.kind() == io::ErrorKind::BrokenPipe { 
                        return Ok(());
                    }
                }
                return Err(io::Error::new(io::ErrorKind::TimedOut, "target did not read in time"));
            }
            thread::yield_now();
        }

        match write_thread.join() {
            Ok(Ok(())) => Ok(()),
            Ok(err) => err,
            Err(_) => Err(io::Error::other("thread error"))
        }
    })
}

pub fn run(target: &Path, input: &[u8], timeout: Duration) -> io::Result<RunReport> {
    let mut command = Command::new(target);

    command
        .stdout(Stdio::null())
        .stdin(Stdio::piped())
        .stderr(Stdio::null());
    let started_at = Instant::now();

    let mut child = command.spawn()?;
    let stdin_handle = child.stdin.take().expect("stdin was configured as piped");

    let deadline = started_at
        .checked_add(timeout)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "timeout is too large"))?;

    let write_result = wait_for_write(&mut child,stdin_handle, input, deadline);
    write_result?;
    let outcome = wait_with_deadline(&mut child, deadline)?;
    
    let status = match outcome {
        Some(status) => status,
        None => return Err(io::Error::new(io::ErrorKind::TimedOut, "target timed out")),
    };

    Ok(RunReport {
        status,
        elapsed: started_at.elapsed(),
    })
}
