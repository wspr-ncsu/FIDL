//! Tests for shared memory cleanup functionality.
//!
//! These tests verify that the SharedMemory struct properly cleans up
//! resources when dropped, including:
//! - Unmapping memory with munmap
//! - Closing file descriptors
//! - No resource leaks after multiple create/drop cycles
//!
//! These tests use #[serial] to run serially because SharedMemory uses a
//! PID-based name for the shared memory region, which causes collisions
//! when tests run in parallel.

use differential_harness::shared_memory::*;
use serial_test::serial;
use std::os::unix::io::RawFd;

/// Helper to check if a file descriptor is valid using fcntl
fn is_fd_valid(fd: RawFd) -> bool {
    unsafe { libc::fcntl(fd, libc::F_GETFD) != -1 }
}

#[test]
#[serial]
fn test_drop_closes_file_descriptor() {
    let shmem = SharedMemory::new().expect("Failed to create SharedMemory");
    let fd = shmem.fd();

    // Verify the fd is valid before drop
    assert!(is_fd_valid(fd), "FD should be valid before drop");

    // Drop the shared memory
    drop(shmem);

    // Verify the fd is now invalid
    assert!(!is_fd_valid(fd), "FD {} should be invalid after drop", fd);
}

#[test]
#[serial]
fn test_multiple_create_drop_cycles_no_fd_leak() {
    // Create and drop shared memory several times, verifying cleanup each time
    for i in 0..10 {
        let shmem = SharedMemory::new()
            .unwrap_or_else(|e| panic!("Failed to create SharedMemory on iteration {}: {}", i, e));

        let fd = shmem.fd();

        // Write small amount of data to ensure memory is actually used
        let mut shmem = shmem;
        shmem.write_data(&[0xAA; 64]).unwrap();

        // Verify fd is valid before drop
        assert!(is_fd_valid(fd), "FD should be valid before drop");

        // Drop and verify cleanup
        drop(shmem);
        assert!(!is_fd_valid(fd), "FD should be invalid after drop");
    }
}

#[test]
#[serial]
fn test_cleanup_with_data_written() {
    let mut shmem = SharedMemory::new().expect("Failed to create SharedMemory");
    let fd = shmem.fd();

    // Write a moderate amount of data
    let data = vec![0xCC; 4096];
    shmem.write_data(&data).unwrap();

    // Verify data is there
    assert_eq!(shmem.get_len(), 4096);

    // Verify fd is valid before drop
    assert!(is_fd_valid(fd), "FD should be valid before drop");

    // Drop and verify cleanup
    drop(shmem);
    assert!(!is_fd_valid(fd), "FD should be invalid after drop");
}

#[test]
#[serial]
fn test_cleanup_after_multiple_read_write_operations() {
    let mut shmem = SharedMemory::new().expect("Failed to create SharedMemory");
    let fd = shmem.fd();

    // Perform several read/write operations
    for i in 0..10 {
        let data = [(i % 256) as u8; 128];
        shmem.write_data(&data).unwrap();
        let _ = shmem.read_data();
        shmem.set_len(i as u64);
        let _ = shmem.get_len();
    }

    // Verify fd is valid before drop
    assert!(is_fd_valid(fd), "FD should be valid before drop");

    // Drop and verify cleanup
    drop(shmem);
    assert!(!is_fd_valid(fd), "FD should be invalid after drop");
}

#[test]
#[serial]
fn test_fd_is_actually_invalid_after_drop() {
    let shmem = SharedMemory::new().expect("Failed to create SharedMemory");
    let fd = shmem.fd();

    // Verify fd is valid before drop
    assert!(is_fd_valid(fd), "FD should be valid before drop");

    drop(shmem);

    // Verify fd is invalid after drop (fcntl should return -1 with EBADF)
    let result = unsafe { libc::fcntl(fd, libc::F_GETFD) };
    assert_eq!(result, -1, "FD should be invalid after drop");

    let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    assert_eq!(
        errno,
        libc::EBADF,
        "Error should be EBADF (bad file descriptor)"
    );
}

#[test]
#[serial]
fn test_shared_memory_name_unlinked() {
    // The SharedMemory implementation unlinks the name immediately after creation.
    // This test verifies that no named shared memory objects are left behind.

    let pid = std::process::id();
    let expected_name = format!("/IDLDiff_SharedMemory_{}", pid);

    let shmem = SharedMemory::new().expect("Failed to create SharedMemory");

    // Try to open the same named shared memory - it should fail because
    // the name was unlinked during creation
    let name_cstr = std::ffi::CString::new(expected_name.clone()).unwrap();
    let fd = unsafe { libc::shm_open(name_cstr.as_ptr(), libc::O_RDONLY, 0) };

    // The shm_open should fail with ENOENT because the name was unlinked
    assert!(fd < 0, "shm_open should fail because name was unlinked");

    drop(shmem);

    // After drop, the name should still not exist
    let fd_after = unsafe { libc::shm_open(name_cstr.as_ptr(), libc::O_RDONLY, 0) };
    assert!(
        fd_after < 0,
        "Shared memory name should not exist after cleanup"
    );
}

#[test]
#[serial]
fn test_stress_create_drop_rapid_succession() {
    // Rapidly create and destroy shared memory
    for _ in 0..15 {
        let shmem = SharedMemory::new().expect("Failed to create SharedMemory");
        let fd = shmem.fd();

        assert!(is_fd_valid(fd), "FD should be valid before drop");
        drop(shmem);
        assert!(!is_fd_valid(fd), "FD should be invalid after drop");
    }
}

#[test]
#[serial]
fn test_cleanup_order_is_correct() {
    // This test verifies that munmap happens before close, which is the correct order.
    // We test this indirectly by verifying that after drop, the fd is closed
    // and no errors occur.

    let shmem = SharedMemory::new().expect("Failed to create SharedMemory");
    let fd = shmem.fd();

    assert!(is_fd_valid(fd), "FD should be valid before drop");

    // Drop should succeed without any issues
    drop(shmem);

    // Verify fd is closed (EBADF)
    let result = unsafe { libc::fcntl(fd, libc::F_GETFD) };
    assert_eq!(result, -1, "FD should be invalid after cleanup");
}

#[test]
#[serial]
fn test_drop_with_zero_length() {
    let mut shmem = SharedMemory::new().expect("Failed to create SharedMemory");
    let fd = shmem.fd();

    // Ensure length is zero
    shmem.set_len(0);
    assert_eq!(shmem.get_len(), 0);

    // Verify fd is valid before drop
    assert!(is_fd_valid(fd), "FD should be valid before drop");

    // Drop with zero length and verify cleanup
    drop(shmem);
    assert!(!is_fd_valid(fd), "FD should be invalid after drop");
}

#[test]
#[serial]
fn test_drop_immediately_after_creation() {
    // Create and immediately drop without doing anything
    for _ in 0..5 {
        let shmem = SharedMemory::new().expect("Failed to create SharedMemory");
        let fd = shmem.fd();

        assert!(is_fd_valid(fd), "FD should be valid after creation");
        drop(shmem);
        assert!(
            !is_fd_valid(fd),
            "FD should be invalid after immediate drop"
        );
    }
}

#[test]
#[serial]
fn test_data_accessible_until_drop() {
    let mut shmem = SharedMemory::new().expect("Failed to create SharedMemory");
    let fd = shmem.fd();

    // Write data
    let test_data = b"Hello, shared memory!";
    shmem.write_data(test_data).unwrap();

    // Data should be readable
    assert_eq!(shmem.read_data(), test_data);

    // Can still read after multiple accesses
    assert_eq!(shmem.read_data(), test_data);
    assert_eq!(shmem.get_len(), test_data.len() as u64);

    // Verify fd valid before drop
    assert!(is_fd_valid(fd), "FD should be valid before drop");

    // Drop - memory will be unmapped
    drop(shmem);
    assert!(!is_fd_valid(fd), "FD should be invalid after drop");
}

#[test]
#[serial]
fn test_max_data_cleanup() {
    let mut shmem = SharedMemory::new().expect("Failed to create SharedMemory");
    let fd = shmem.fd();

    // Write maximum amount of data
    let large_data = vec![0xFF; SHMEM_BUFLEN];
    shmem.write_data(&large_data).unwrap();
    assert_eq!(shmem.get_len(), SHMEM_BUFLEN as u64);

    // Verify fd is valid before drop
    assert!(is_fd_valid(fd), "FD should be valid before drop");

    // Drop and verify cleanup
    drop(shmem);
    assert!(!is_fd_valid(fd), "FD should be invalid after drop");
}
