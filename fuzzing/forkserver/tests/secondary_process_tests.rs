use differential_harness::secondary_process::*;
use std::io::{self, Read};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

#[test]
fn test_secondary_status_variants() {
    // Test all status variants
    assert_eq!(SecondaryStatus::BeginDecode as u8, 0x00);
    assert_eq!(SecondaryStatus::DecodeReencodeSuccess as u8, 0x01);
    assert_eq!(SecondaryStatus::DecodeFail as u8, 0x02);
    assert_eq!(SecondaryStatus::ReencodeFail as u8, 0x03);
}

#[test]
fn test_secondary_status_from_u8() {
    // Test valid conversions
    assert_eq!(
        SecondaryStatus::try_from(0x00).unwrap(),
        SecondaryStatus::BeginDecode
    );
    assert_eq!(
        SecondaryStatus::try_from(0x01).unwrap(),
        SecondaryStatus::DecodeReencodeSuccess
    );
    assert_eq!(
        SecondaryStatus::try_from(0x02).unwrap(),
        SecondaryStatus::DecodeFail
    );
    assert_eq!(
        SecondaryStatus::try_from(0x03).unwrap(),
        SecondaryStatus::ReencodeFail
    );

    // Test invalid conversions
    assert!(SecondaryStatus::try_from(0x05).is_err());
    assert!(SecondaryStatus::try_from(0xFF).is_err());
    assert!(SecondaryStatus::try_from(0x10).is_err());
    assert!(SecondaryStatus::try_from(100).is_err());
}

#[test]
fn test_secondary_status_roundtrip() {
    // Test that converting to u8 and back preserves the value
    let statuses = [
        SecondaryStatus::BeginDecode,
        SecondaryStatus::DecodeReencodeSuccess,
        SecondaryStatus::DecodeFail,
        SecondaryStatus::ReencodeFail,
    ];

    for status in statuses.iter() {
        let byte = *status as u8;
        let restored = SecondaryStatus::try_from(byte).unwrap();
        assert_eq!(restored, *status);
    }
}

#[test]
fn test_secondary_status_debug() {
    // Test that Debug trait works
    let status = SecondaryStatus::BeginDecode;
    let debug_str = format!("{:?}", status);
    assert!(!debug_str.is_empty());
}

#[test]
fn test_secondary_status_clone() {
    let status1 = SecondaryStatus::DecodeReencodeSuccess;
    let status2 = status1.clone();
    assert_eq!(status1, status2);
}

#[test]
fn test_secondary_status_copy() {
    // Test that Copy trait works (statuses are small and should be Copy)
    let status1 = SecondaryStatus::DecodeFail;
    let status2 = status1; // This should copy, not move
    assert_eq!(status1, status2); // Both should be usable
}

#[test]
fn test_secondary_status_partial_eq() {
    // Test equality comparisons
    assert_eq!(SecondaryStatus::BeginDecode, SecondaryStatus::BeginDecode);
    assert_ne!(
        SecondaryStatus::BeginDecode,
        SecondaryStatus::DecodeReencodeSuccess
    );
    assert_eq!(SecondaryStatus::DecodeFail, SecondaryStatus::DecodeFail);
}

#[test]
fn test_spawn_empty_program() {
    // Test that spawning with empty program fails
    let result = SecondaryProcess::spawn(
        &[],
        0,
        999, // dummy FD
        None,
        None,
        0, // max_restart_attempts
    );
    assert!(result.is_err());

    if let Err(err) = result {
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        let err_msg = err.to_string();
        assert!(err_msg.contains("empty") || err_msg.contains("Program"));
    }
}

#[test]
fn test_secondary_process_manager_new_empty() {
    // Test creating manager with empty program list
    let programs: Vec<Vec<String>> = vec![];
    let result = SecondaryProcessManager::new(&programs, 999, None, None, 0);
    // This should succeed but create an empty manager
    if let Ok(manager) = result {
        assert_eq!(manager.count(), 0);
    }
}

#[test]
fn test_secondary_process_manager_count() {
    // Test count method
    let programs: Vec<Vec<String>> = vec![];
    if let Ok(manager) = SecondaryProcessManager::new(&programs, 999, None, None, 0) {
        assert_eq!(manager.count(), 0);
    }
}

#[test]
fn test_secondary_process_manager_get_mut() {
    // Test get_mut method
    let programs: Vec<Vec<String>> = vec![];
    if let Ok(mut manager) = SecondaryProcessManager::new(&programs, 999, None, None, 0) {
        // Should return None for any index when empty
        assert!(manager.get_mut(0).is_none());
        assert!(manager.get_mut(100).is_none());
    }
}

#[test]
fn test_constants() {
    assert_eq!(NOTIFY_PIPE_ENV, "IDLDIFF_NOTIFY");
}

#[test]
fn test_secondary_status_all_variants_covered() {
    // Ensure we test all possible u8 values that should map to statuses
    for byte in 0u8..=4u8 {
        assert!(SecondaryStatus::try_from(byte).is_ok());
    }

    // Ensure values outside range return None
    for byte in 5u8..=255u8 {
        assert!(SecondaryStatus::try_from(byte).is_err());
    }
}

#[test]
fn test_secondary_status_ordering() {
    // Test that status codes are in expected order
    assert!((SecondaryStatus::BeginDecode as u8) < (SecondaryStatus::DecodeReencodeSuccess as u8));
    assert!((SecondaryStatus::DecodeReencodeSuccess as u8) < (SecondaryStatus::DecodeFail as u8));
    assert!((SecondaryStatus::DecodeFail as u8) < (SecondaryStatus::ReencodeFail as u8));
}

// ---------------------------------------------------------------------------
// write_with_timeout tests
//
// These tests reproduce Bug 1: `send_command` used to call `write_all` on a
// blocking socket, meaning it could hang forever if the secondary's receive
// buffer was full.  The fix extracts the non-blocking write loop into
// `write_with_timeout`, which is tested here directly against a bare
// `UnixStream` pair — no `SecondaryProcess`, no child process needed.
//
// The hung-secondary condition is simulated by creating a socket pair and
// deliberately not reading from the peer end.  Once the kernel send buffer
// fills up, every subsequent write attempt returns `WouldBlock`, which is
// exactly what happens when a real secondary stops draining its socket.
// ---------------------------------------------------------------------------

/// Fill the send buffer of `writer` until writes return `WouldBlock`.
/// Returns the total number of bytes written.
fn fill_socket_buffer(writer: &mut UnixStream) -> usize {
    writer
        .set_nonblocking(true)
        .expect("set_nonblocking failed");
    let chunk = vec![0u8; 4096];
    let mut total = 0usize;
    loop {
        match std::io::Write::write(writer, &chunk) {
            Ok(n) => total += n,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
            Err(e) => panic!("unexpected write error while filling buffer: {e}"),
        }
    }
    // Restore blocking mode so write_with_timeout starts from a clean state.
    writer
        .set_nonblocking(false)
        .expect("set_nonblocking(false) failed");
    total
}

/// Bug 1 regression: when the secondary is hung and its receive buffer is
/// full, `write_with_timeout` must return `TimedOut` rather than block forever.
#[test]
fn test_write_with_timeout_times_out_when_buffer_full() {
    let (mut writer, _peer) = UnixStream::pair().unwrap();

    // _peer is held without reading — simulates a hung secondary.
    // Fill the kernel buffer so the very next write will block immediately.
    fill_socket_buffer(&mut writer);

    let timeout = Duration::from_millis(200);
    let wall_start = Instant::now();

    let result = write_with_timeout(&mut writer, &[0x00], timeout, 0);

    let wall_elapsed = wall_start.elapsed();

    assert!(
        result.is_err(),
        "expected write_with_timeout to fail when buffer is full, got Ok"
    );
    assert_eq!(
        result.unwrap_err().kind(),
        io::ErrorKind::TimedOut,
        "expected TimedOut error kind"
    );

    // Must return close to the requested timeout — not hang for seconds.
    // Allow 10× headroom to tolerate slow CI machines.
    assert!(
        wall_elapsed < timeout * 10,
        "write_with_timeout took {wall_elapsed:?}, expected ~{:?}",
        timeout * 10,
    );
}

/// When the peer actively reads (healthy secondary), `write_with_timeout`
/// must succeed.
#[test]
fn test_write_with_timeout_succeeds_when_peer_reads() {
    let (mut writer, peer) = UnixStream::pair().unwrap();

    // Reader thread drains the peer end, simulating a live secondary.
    let reader = std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        let mut sock = peer;
        sock.set_nonblocking(false).unwrap();
        loop {
            match sock.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
        }
    });

    let result = write_with_timeout(&mut writer, &[0x00], Duration::from_secs(5), 0);

    assert!(
        result.is_ok(),
        "expected write_with_timeout to succeed when peer is reading, got {result:?}"
    );

    // Close writer so the reader thread sees EOF and exits.
    drop(writer);
    let _ = reader.join();
}
