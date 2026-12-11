use std::{
    io::{self, Write}, os::{fd::{AsRawFd, FromRawFd, OwnedFd}, unix::process::{CommandExt, ExitStatusExt}}, path::Path, process::{Child, Command, ExitStatus, Stdio}, time::{Duration, Instant},
};
 
/// How one execution ended. Backend-neutral: no process types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Exited(i32),
    Signaled(i32),
    TimedOut,
}
 
pub struct RunReport {
    pub outcome: Outcome,
    pub elapsed: Duration,
}
 
/// An fd that becomes readable when the child exits. `None`: it has already exited.
#[cfg(target_os = "linux")]
fn exit_fd(pid: libc::pid_t) -> io::Result<Option<OwnedFd>> {
    // SAFETY: plain syscall returning a new fd we own
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Some(unsafe { OwnedFd::from_raw_fd(fd as i32) }))
}
 
#[cfg(target_os = "macos")]
fn exit_fd(pid: libc::pid_t) -> io::Result<Option<OwnedFd>> {
    // a kqueue watching NOTE_EXIT; kqueue fds are pollable
    // SAFETY: plain syscalls on a kqueue fd we own
    let kq = unsafe { libc::kqueue() };
    if kq < 0 {
        return Err(io::Error::last_os_error());
    }
    let kq = unsafe { OwnedFd::from_raw_fd(kq) };
    let mut event: libc::kevent = unsafe { std::mem::zeroed() };
    event.ident = pid as libc::uintptr_t;
    event.filter = libc::EVFILT_PROC;
    event.flags = libc::EV_ADD | libc::EV_ONESHOT;
    event.fflags = libc::NOTE_EXIT;
    if unsafe { libc::kevent(kq.as_raw_fd(), &event, 1, std::ptr::null_mut(), 0, std::ptr::null()) } < 0 {
        let err = io::Error::last_os_error();
        return if err.raw_os_error() == Some(libc::ESRCH) { Ok(None) } else { Err(err) };
    }
    Ok(Some(kq))
}
 
/// feeds stdin and waits until the child exits or the deadline passes
/// poll sleeps until: the child exits (exit fd), the pipe has room (stdin), or the deadline
/// first one decides outcome
fn classify(status: ExitStatus) -> Outcome {
    match status.signal() {
        Some(signal) => Outcome::Signaled(signal),
        None => Outcome::Exited(status.code().unwrap_or(0)),
    }
}
 
fn wait_for_outcome(child: &mut Child, input: &[u8], deadline: Instant) -> io::Result<Outcome> {
    let Some(exit_fd) = exit_fd(child.id() as libc::pid_t)? else {
        return Ok(classify(child.wait()?));
    };
 
    let mut stdin = child.stdin.take().filter(|_| !input.is_empty());
    if let Some(pipe) = &stdin {
        // fcntl on a pipe we own
        unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
    }
    let mut written = 0;
 
    loop {
        let mut fds = [
            libc::pollfd { fd: exit_fd.as_raw_fd(), events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: stdin.as_ref().map_or(-1, |p| p.as_raw_fd()), events: libc::POLLOUT, revents: 0 },
        ];
        let remaining = deadline.saturating_duration_since(Instant::now());
        let timeout_ms = remaining.as_nanos().div_ceil(1_000_000).min(i32::MAX as u128) as libc::c_int;
        // valid pollfd array
        if unsafe { libc::poll(fds.as_mut_ptr(), 2, timeout_ms) } < 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted { continue; }
            return Err(err);
        }
 
        if fds[0].revents != 0 {
            return Ok(classify(child.wait()?));
        }
 
        if Instant::now() >= deadline {
            // kill the target and anything it started
            unsafe { libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL) };
            child.wait()?;
            return Ok(Outcome::TimedOut);
        }
 
        if fds[1].revents != 0 && let Some(pipe) = &stdin {
            match (&*pipe).write(&input[written..]) {
                Ok(n) => written += n,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(_) => written = input.len(), // target stopped reading
            }
            if written == input.len() {
                stdin = None; // close our end: target sees EOF
            }
        }
    }
}
 
pub fn run(target: &Path, input: &[u8], timeout: Duration) -> io::Result<RunReport> {
    let mut command = Command::new(target);
 
    command
        .stdout(Stdio::null())
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0);
    let started_at = Instant::now();
 
    let mut child = command.spawn()?;
 
    let deadline = started_at
        .checked_add(timeout)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "timeout is too large"))?;
 
    let outcome = wait_for_outcome(&mut child, input, deadline)?;
 
    Ok(RunReport {
        outcome,
        elapsed: started_at.elapsed(),
    })
}
 