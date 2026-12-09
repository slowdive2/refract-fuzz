use std::{
    io,
    path::Path,
    process::{Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

struct RunReport {
    status: ExitStatus,
    elapsed: Duration,
}

fn run(target: &Path) -> io::Result<RunReport> {

    let mut command = Command::new(target);

    command
        .stdout(Stdio::null())
        .stdin(Stdio::null())
        .stderr(Stdio::null());


    let time1 = Instant::now();

    let status = command.status()?;

    let elapsed = time1.elapsed();

    Ok(RunReport{ status, elapsed})

}
