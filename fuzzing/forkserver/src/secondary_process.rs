use num_enum::TryFromPrimitive;
use std::io::{self, Read, Write};
use std::mem::ManuallyDrop;
use std::os::unix::io::{AsRawFd, IntoRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Environment variable for notification pipe
pub const NOTIFY_PIPE_ENV: &str = "IDLDIFF_NOTIFY";

/// Status codes for secondary process communication
#[derive(Debug, Clone, Copy, PartialEq, Eq, TryFromPrimitive)]
#[repr(u8)]
pub enum SecondaryStatus {
    BeginDecode = 0x00,
    DecodeReencodeSuccess = 0x01,
    DecodeFail = 0x02,
    ReencodeFail = 0x03,
    /// Harness-only status: process did not respond within the timeout window.
    /// Never sent by child processes.
    Timeout = 0x04,
}

/// Manages a single secondary process
pub struct SecondaryProcess {
    /// Unix socket for communication
    socket: UnixStream,
    /// Child process handle
    child: Child,
    /// Index of this secondary process
    index: usize,
    /// Counter for periodic stdout/stderr draining (to avoid syscalls on every execution)
    drain_counter: usize,
    /// Program arguments (stored for restart)
    program: Vec<String>,
    /// Shared memory file descriptor (stored for restart)
    shmem_fd: RawFd,
    /// AFL shared memory ID (stored for restart)
    afl_shm_id: Option<String>,
    /// AFL map size (stored for restart)
    afl_map_size: Option<String>,
    /// Number of times this process has been restarted
    restart_count: usize,
    /// Maximum allowed restart attempts
    max_restart_attempts: usize,
}

/// Write `buf` to `socket` without blocking forever.
///
/// Sets the socket to non-blocking mode, then retries on `WouldBlock` until
/// either the write succeeds or `timeout` elapses.  The socket is restored to
/// blocking mode before returning in all cases.
///
/// `process_index` is used only for the diagnostic message that is printed on
/// timeout.
///
/// This is the core primitive used by [`SecondaryProcess::send_command_with_timeout`].
/// It is a free function so that integration tests can exercise it directly
/// with a bare `UnixStream`, without needing to construct a full
/// `SecondaryProcess`.
pub fn write_with_timeout(
    socket: &mut UnixStream,
    buf: &[u8],
    timeout: Duration,
    process_index: usize,
) -> io::Result<()> {
    let start = Instant::now();

    socket.set_nonblocking(true)?;

    loop {
        match socket.write_all(buf) {
            Ok(_) => {
                socket.set_nonblocking(false)?;
                return Ok(());
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                let elapsed = start.elapsed();
                if elapsed > timeout {
                    socket.set_nonblocking(false)?;
                    eprintln!(
                        "[TIMEOUT] Process {} socket write timed out after {:.0}s \
                         (receive buffer full — process likely hung)",
                        process_index,
                        elapsed.as_secs_f64()
                    );
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        format!(
                            "Secondary process {} write timeout after {:.0} seconds",
                            process_index,
                            elapsed.as_secs_f64()
                        ),
                    ));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                socket.set_nonblocking(false)?;
                return Err(e);
            }
        }
    }
}

impl SecondaryProcess {
    /// Spawn a new secondary process
    pub fn spawn(
        program: &[String],
        index: usize,
        shmem_fd: RawFd,
        afl_shm_id: Option<&str>,
        afl_map_size: Option<&str>,
        max_restart_attempts: usize,
    ) -> io::Result<Self> {
        if program.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Program path cannot be empty",
            ));
        }

        // Check if the program exists
        // let program_path = &program[0];
        // if !std::path::Path::new(program_path).exists() {
        //     eprintln!("\n❌ Error: Secondary program {} not found", index);
        //     eprintln!("   Path: {}", program_path);
        //     panic!("\n   Please ensure the program exists and is executable.");
        //     // return Err(io::Error::new(
        //     //     io::ErrorKind::NotFound,
        //     //     format!("Program not found: {}", program_path),
        //     // ));
        // }

        // Create a socket pair for communication
        let (parent_socket, child_socket) = UnixStream::pair()?;

        // Make parent socket non-blocking for polling
        parent_socket.set_nonblocking(false)?;

        let child_fd = child_socket.as_raw_fd();

        // CRITICAL: Clear FD_CLOEXEC on both FDs BEFORE spawning
        // This must be done immediately, not in pre_exec
        unsafe {
            // Clear FD_CLOEXEC on child socket
            let flags = libc::fcntl(child_fd, libc::F_GETFD);
            if flags >= 0 {
                libc::fcntl(child_fd, libc::F_SETFD, flags & !libc::FD_CLOEXEC);
            }

            // Clear FD_CLOEXEC on shared memory FD
            let flags = libc::fcntl(shmem_fd, libc::F_GETFD);
            if flags >= 0 {
                libc::fcntl(shmem_fd, libc::F_SETFD, flags & !libc::FD_CLOEXEC);
            }
        }

        // Set up environment variables before fork
        let shmem_fd_str = shmem_fd.to_string();
        let notify_fd_str = child_fd.to_string();

        // Build command
        let mut cmd = Command::new(&program[0]);

        // Add arguments if any
        if program.len() > 1 {
            cmd.args(&program[1..]);
        }

        // Set environment variables
        cmd.env(super::shared_memory::SHMEM_ENV, &shmem_fd_str);
        cmd.env(NOTIFY_PIPE_ENV, &notify_fd_str);

        // Setup AFL++ coverage sharing if available
        if let Some(shm_id) = afl_shm_id {
            cmd.env("__AFL_SHM_ID", shm_id);
            eprintln!(
                "[AFL Coverage] Set __AFL_SHM_ID={} for child {}",
                shm_id, index
            );
        }

        if let Some(map_size) = afl_map_size {
            cmd.env("__AFL_MAP_SIZE", map_size);
            cmd.env("AFL_MAP_SIZE", map_size);
        } else {
            cmd.env("__AFL_MAP_SIZE", "65536");
            cmd.env("AFL_MAP_SIZE", "65536");
        }

        // Tell child not to start its own fork server
        cmd.env("AFL_NO_FORKSRV", "1");
        cmd.env("AFL_DEFER_FORKSRV", "1");

        // Redirect stdout and stderr to pipes for debugging
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        // Spawn the child process
        // Note: FD_CLOEXEC was already cleared above, before calling spawn
        let child = cmd.spawn()?;

        // Convert child socket to raw FD to keep it open for the child
        // (dropping UnixStream would close the FD)
        let _ = child_socket.into_raw_fd();

        eprintln!(
            "Started secondary process {} (PID: {:?}): {:?}",
            index,
            child.id(),
            program
        );

        Ok(SecondaryProcess {
            socket: parent_socket,
            child,
            index,
            drain_counter: 0,
            program: program.to_vec(),
            shmem_fd,
            afl_shm_id: afl_shm_id.map(String::from),
            afl_map_size: afl_map_size.map(String::from),
            restart_count: 0,
            max_restart_attempts,
        })
    }

    /// Restart a crashed secondary process with the same configuration
    /// Returns Ok(true) if restart succeeded, Ok(false) if restart limit exceeded
    pub fn restart(&mut self) -> io::Result<bool> {
        // Check if we've exceeded the restart limit
        if self.restart_count >= self.max_restart_attempts {
            eprintln!(
                "Secondary process {} has reached maximum restart attempts ({})",
                self.index, self.max_restart_attempts
            );
            return Ok(false);
        }

        // Increment restart counter
        self.restart_count += 1;

        eprintln!(
            "Restarting secondary process {} (attempt {}/{}) - program: {:?}",
            self.index, self.restart_count, self.max_restart_attempts, self.program
        );

        // Kill the old process if still alive using timeout-based wait
        self.kill_and_wait();

        // Spawn a new process with same configuration
        let new_process = SecondaryProcess::spawn(
            &self.program,
            self.index,
            self.shmem_fd,
            self.afl_shm_id.as_deref(),
            self.afl_map_size.as_deref(),
            self.max_restart_attempts,
        )?;

        // Use ManuallyDrop to prevent Drop from running on new_process,
        // then use ptr::read to safely move out the fields we need
        let new_process = ManuallyDrop::new(new_process);

        // Safety: We're taking ownership of socket and child from new_process.
        // new_process is wrapped in ManuallyDrop so its Drop won't run.
        // The old socket and child will be dropped when we overwrite them.
        self.socket = unsafe { std::ptr::read(&new_process.socket) };
        self.child = unsafe { std::ptr::read(&new_process.child) };
        self.drain_counter = 0;

        Ok(true)
    }

    /// Send a command to the secondary process.
    ///
    /// Delegates to [`send_command_with_timeout`] with the default 60-second
    /// deadline, matching the response timeout used by [`receive_response`].
    pub fn send_command(&mut self, cmd: SecondaryStatus) -> io::Result<()> {
        self.send_command_with_timeout(cmd, Duration::from_secs(60))
    }

    /// Send a command to the secondary process with a configurable timeout.
    ///
    /// Uses non-blocking I/O to avoid hanging forever when the secondary has
    /// stopped draining its socket receive buffer (e.g. because it hung).
    /// Returns `io::ErrorKind::TimedOut` if the write does not complete within
    /// `timeout`.
    pub fn send_command_with_timeout(
        &mut self,
        cmd: SecondaryStatus,
        timeout: Duration,
    ) -> io::Result<()> {
        write_with_timeout(&mut self.socket, &[cmd as u8], timeout, self.index)
    }

    /// Receive a response from the secondary process with a timeout
    pub fn receive_response(&mut self) -> io::Result<SecondaryStatus> {
        self.receive_response_with_timeout(Duration::from_secs(60))
    }

    /// Receive a response from the secondary process with a configurable timeout.
    /// After an initial 5-second wait, logs progress every 30 seconds.
    pub fn receive_response_with_timeout(
        &mut self,
        timeout: Duration,
    ) -> io::Result<SecondaryStatus> {
        let mut buf = [0u8; 1];
        let start = Instant::now();
        let log_interval = Duration::from_secs(30);
        let mut next_log = Duration::from_secs(5);

        // Set socket to non-blocking for timeout support
        self.socket.set_nonblocking(true)?;

        loop {
            match self.socket.read_exact(&mut buf) {
                Ok(_) => {
                    // Success - restore blocking mode and return
                    self.socket.set_nonblocking(false)?;
                    let elapsed = start.elapsed();
                    return SecondaryStatus::try_from(buf[0])
                        .map_err(|_| {
                            io::Error::new(
                                io::ErrorKind::InvalidData,
                                format!("Invalid status code: {}", buf[0]),
                            )
                        })
                        .map(|status| {
                            // If response took longer than 5 seconds, wrap it in a
                            // custom error kind so the caller can detect slow responses.
                            // We communicate this via a special TimedOut error that
                            // carries the actual status in its message.
                            // Actually, we return the status normally and let the caller
                            // measure elapsed time themselves if needed.
                            if elapsed > Duration::from_secs(5) {
                                eprintln!(
                                    "[SLOW] Secondary process {} responded after {:.1}s",
                                    self.index,
                                    elapsed.as_secs_f64()
                                );
                            }
                            status
                        });
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    let elapsed = start.elapsed();

                    // Log progress periodically
                    if elapsed >= next_log {
                        eprintln!(
                            "[TIMEOUT] Process {} still unresponsive after {:.0}s / {:.0}s",
                            self.index,
                            elapsed.as_secs_f64(),
                            timeout.as_secs_f64()
                        );
                        next_log = elapsed + log_interval;
                    }

                    // Check timeout
                    if elapsed > timeout {
                        eprintln!(
                            "\n[TIMEOUT] Secondary process {} did not respond within {:.0} seconds",
                            self.index,
                            timeout.as_secs_f64()
                        );
                        eprintln!(
                            "[TIMEOUT] Process {} program: {:?}",
                            self.index, self.program
                        );

                        // Read and print stdout/stderr
                        if let Ok(stdout) = self.read_stdout() {
                            if !stdout.is_empty() {
                                eprintln!("[TIMEOUT] Process {} stdout:", self.index);
                                eprintln!("{}", String::from_utf8_lossy(&stdout));
                            }
                        }

                        if let Ok(stderr) = self.read_stderr() {
                            if !stderr.is_empty() {
                                eprintln!("[TIMEOUT] Process {} stderr:", self.index);
                                eprintln!("{}", String::from_utf8_lossy(&stderr));
                            }
                        }

                        // Check if process is still alive
                        if !self.is_alive() {
                            eprintln!("[TIMEOUT] Process {} has died!", self.index);
                        } else {
                            eprintln!(
                                "[TIMEOUT] Process {} is still running but not responding",
                                self.index
                            );
                        }

                        self.socket.set_nonblocking(false)?;
                        return Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            format!(
                                "Secondary process {} timeout after {:.0} seconds",
                                self.index,
                                timeout.as_secs_f64()
                            ),
                        ));
                    }

                    // Sleep briefly to avoid busy waiting
                    //std::thread::sleep(Duration::from_millis(10));
                    continue;
                }
                Err(e) => {
                    // Other error - check if process died
                    self.socket.set_nonblocking(false)?;
                    if !self.is_alive() {
                        return Err(io::Error::new(
                            io::ErrorKind::BrokenPipe,
                            format!(
                                "Secondary process {} (PID: {:?}) crashed or exited",
                                self.index,
                                self.child.id()
                            ),
                        ));
                    }
                    return Err(e);
                }
            }
        }
    }

    /// Test the secondary process with input data.
    /// Returns the status and the elapsed time for the response.
    pub fn test(&mut self) -> io::Result<(SecondaryStatus, Duration)> {
        // Only drain stdout/stderr periodically to avoid excessive syscalls
        if self.drain_counter % 1000 == 0 {
            let _ = self.read_stderr();
            let _ = self.read_stdout();
        }
        self.drain_counter = self.drain_counter.wrapping_add(1);

        // Send BEGIN_DECODE command
        self.send_command(SecondaryStatus::BeginDecode)?;

        // Measure response time
        let start = Instant::now();
        let response = self.receive_response()?;
        let elapsed = start.elapsed();

        Ok((response, elapsed))
    }

    /// Read stdout from the child process (non-blocking)
    /// Reads whatever data is available without waiting for EOF
    pub fn read_stdout(&mut self) -> io::Result<Vec<u8>> {
        use std::os::unix::io::AsRawFd;

        if let Some(ref mut stdout) = self.child.stdout {
            // Set non-blocking mode
            let fd = stdout.as_raw_fd();
            unsafe {
                let flags = libc::fcntl(fd, libc::F_GETFL);
                libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
            }

            // Read available data without blocking
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 4096];

            loop {
                match stdout.read(&mut chunk) {
                    Ok(0) => break, // EOF
                    Ok(n) => buffer.extend_from_slice(&chunk[..n]),
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                    Err(e) => return Err(e),
                }
            }

            Ok(buffer)
        } else {
            Ok(Vec::new())
        }
    }

    /// Read stderr from the child process (non-blocking)
    /// Reads whatever data is available without waiting for EOF
    pub fn read_stderr(&mut self) -> io::Result<Vec<u8>> {
        use std::os::unix::io::AsRawFd;

        if let Some(ref mut stderr) = self.child.stderr {
            // Set non-blocking mode
            let fd = stderr.as_raw_fd();
            unsafe {
                let flags = libc::fcntl(fd, libc::F_GETFL);
                libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
            }

            // Read available data without blocking
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 4096];

            loop {
                match stderr.read(&mut chunk) {
                    Ok(0) => break, // EOF
                    Ok(n) => buffer.extend_from_slice(&chunk[..n]),
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                    Err(e) => return Err(e),
                }
            }

            Ok(buffer)
        } else {
            Ok(Vec::new())
        }
    }

    /// Check if the process is still alive
    pub fn is_alive(&mut self) -> bool {
        match self.child.try_wait() {
            Ok(Some(_)) => false,
            Ok(None) => true,
            Err(_) => false,
        }
    }

    /// Get the program path (first element of the program vector)
    pub fn program_path(&self) -> &str {
        &self.program[0]
    }

    /// Get the PID of the child process
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Helper to kill child and wait with timeout to avoid hanging
    fn kill_and_wait(&mut self) {
        let _ = self.child.kill();

        let start = Instant::now();
        let timeout = Duration::from_secs(5);

        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => return, // Process exited
                Ok(None) => {
                    if start.elapsed() > timeout {
                        eprintln!(
                            "Warning: Timed out waiting for process {} (PID: {:?}) to exit",
                            self.index,
                            self.child.id()
                        );
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(_) => return, // Error or already reaped
            }
        }
    }

    /// Send SIGKILL to the child process without waiting for it to exit.
    /// Returns the PID so the caller can defer reaping.
    pub fn kill_no_wait(&mut self) -> u32 {
        let pid = self.child.id();
        let _ = self.child.kill();
        pid
    }
}

impl Drop for SecondaryProcess {
    fn drop(&mut self) {
        // Try to kill the child process gracefully
        self.kill_and_wait();
    }
}

/// Manages multiple secondary processes
pub struct SecondaryProcessManager {
    processes: Vec<SecondaryProcess>,
}

impl SecondaryProcessManager {
    /// Create a new manager and spawn all secondary processes
    pub fn new(
        programs: &[Vec<String>],
        shmem_fd: RawFd,
        afl_shm_id: Option<&str>,
        afl_map_size: Option<&str>,
        max_restart_attempts: usize,
    ) -> io::Result<Self> {
        let mut processes = Vec::new();

        for (i, program) in programs.iter().enumerate() {
            let process = SecondaryProcess::spawn(
                program,
                i,
                shmem_fd,
                afl_shm_id,
                afl_map_size,
                max_restart_attempts,
            )?;
            processes.push(process);
        }

        eprintln!(
            "Successfully spawned {} secondary processes",
            processes.len()
        );

        Ok(SecondaryProcessManager { processes })
    }

    /// Get a mutable reference to a secondary process
    pub fn get_mut(&mut self, index: usize) -> Option<&mut SecondaryProcess> {
        self.processes.get_mut(index)
    }

    /// Get the number of secondary processes
    pub fn count(&self) -> usize {
        self.processes.len()
    }

    /// Get the program path for a specific process index
    pub fn get_program_path(&self, index: usize) -> Option<&str> {
        self.processes.get(index).map(|p| p.program_path())
    }

    /// Kill all secondary processes and reap zombies. Called at final shutdown.
    pub fn cleanup(&mut self) {
        eprintln!(
            "Cleaning up {} secondary process(es)...",
            self.processes.len()
        );
        for process in &mut self.processes {
            process.kill_and_wait();
        }
    }
}
