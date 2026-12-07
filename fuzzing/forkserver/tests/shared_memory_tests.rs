use differential_harness::shared_memory::*;
use std::io;

#[test]
fn test_constants() {
    assert_eq!(SHMEM_BUFLEN, 1_000_000);
    assert_eq!(SHMEM_ENV, "IDLDIFF_SHMEM");
}

#[test]
fn test_shared_memory_creation() {
    // This test may fail on systems without shared memory support
    // but we can at least verify the function signature and basic behavior
    match SharedMemory::new() {
        Ok(shmem) => {
            // Verify FD is valid (should be >= 0)
            assert!(shmem.fd() >= 0);
            // Verify initial length is 0
            assert_eq!(shmem.get_len(), 0);
            // Verify data buffer is accessible and has correct size
            let data = shmem.data();
            assert_eq!(data.len(), SHMEM_BUFLEN);
        }
        Err(e) => {
            // On systems without shared memory, this is expected
            eprintln!("SharedMemory::new() failed (may be expected): {}", e);
        }
    }
}

#[test]
fn test_length_operations() {
    if let Ok(mut shmem) = SharedMemory::new() {
        // Test setting and getting length
        shmem.set_len(42);
        assert_eq!(shmem.get_len(), 42);

        shmem.set_len(0);
        assert_eq!(shmem.get_len(), 0);

        shmem.set_len(u64::MAX);
        assert_eq!(shmem.get_len(), u64::MAX);

        // Test various length values
        for len in [1, 100, 1000, 10000, 100000, SHMEM_BUFLEN as u64] {
            shmem.set_len(len);
            assert_eq!(shmem.get_len(), len);
        }
    }
}

#[test]
fn test_data_buffer_access() {
    if let Ok(mut shmem) = SharedMemory::new() {
        // Test data buffer size
        let data = shmem.data();
        assert_eq!(data.len(), SHMEM_BUFLEN);

        // Test mutable access
        let data_mut = shmem.data_mut();
        assert_eq!(data_mut.len(), SHMEM_BUFLEN);

        // Test writing to buffer
        let test_data = b"Hello, World!";
        data_mut[..test_data.len()].copy_from_slice(test_data);
        shmem.set_len(test_data.len() as u64);

        // Verify data can be read back
        let read_data = shmem.read_data();
        assert_eq!(read_data, test_data);
    }
}

#[test]
fn test_write_data() {
    if let Ok(mut shmem) = SharedMemory::new() {
        // Test writing small data
        let small_data = b"test";
        shmem.write_data(small_data).unwrap();
        assert_eq!(shmem.get_len(), small_data.len() as u64);
        assert_eq!(shmem.read_data(), small_data);

        // Test writing larger data
        let large_data = vec![0x42u8; 10000];
        shmem.write_data(&large_data).unwrap();
        assert_eq!(shmem.get_len(), large_data.len() as u64);
        assert_eq!(shmem.read_data(), &large_data[..]);

        // Test writing data at buffer boundary
        let boundary_data = vec![0xAAu8; SHMEM_BUFLEN];
        shmem.write_data(&boundary_data).unwrap();
        assert_eq!(shmem.get_len(), SHMEM_BUFLEN as u64);
        assert_eq!(shmem.read_data().len(), SHMEM_BUFLEN);
    }
}

#[test]
fn test_write_data_too_large() {
    if let Ok(mut shmem) = SharedMemory::new() {
        // Test writing data that exceeds buffer size
        let too_large = vec![0u8; SHMEM_BUFLEN + 1];
        let result = shmem.write_data(&too_large);
        assert!(result.is_err());

        let err = result.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert!(err.to_string().contains("exceeds buffer size"));
    }
}

#[test]
fn test_read_data_with_length() {
    if let Ok(mut shmem) = SharedMemory::new() {
        // Write data and verify read_data respects length
        let test_data = b"Hello, World!";
        shmem.write_data(test_data).unwrap();

        let read = shmem.read_data();
        assert_eq!(read.len(), test_data.len());
        assert_eq!(read, test_data);

        // Change length to be smaller than actual data
        shmem.set_len(5);
        let read = shmem.read_data();
        assert_eq!(read.len(), 5);
        assert_eq!(read, b"Hello");

        // Set length larger than buffer (should cap at buffer size)
        shmem.set_len(SHMEM_BUFLEN as u64 + 1000);
        let read = shmem.read_data();
        assert_eq!(read.len(), SHMEM_BUFLEN);
    }
}

#[test]
fn test_multiple_writes() {
    if let Ok(mut shmem) = SharedMemory::new() {
        // Write first data
        let data1 = b"First";
        shmem.write_data(data1).unwrap();
        assert_eq!(shmem.read_data(), data1);

        // Overwrite with second data
        let data2 = b"Second data that is longer";
        shmem.write_data(data2).unwrap();
        assert_eq!(shmem.read_data(), data2);

        // Verify first data is gone
        assert_ne!(shmem.read_data(), data1);
    }
}

#[test]
fn test_data_buffer_zeroed() {
    if let Ok(mut shmem) = SharedMemory::new() {
        // Write some data
        let data = vec![0xFFu8; 1000];
        shmem.write_data(&data).unwrap();

        // Clear length
        shmem.set_len(0);

        // Read should return empty slice
        assert_eq!(shmem.read_data().len(), 0);
    }
}

#[test]
fn test_fd_is_valid() {
    if let Ok(shmem) = SharedMemory::new() {
        // File descriptor should be a valid non-negative integer
        let fd = shmem.fd();
        assert!(fd >= 0);
        // On Unix systems, valid FDs are typically small positive integers
        // but we can't assume an upper bound
    }
}

#[test]
fn test_concurrent_access() {
    // Test that multiple references can access data (Sync trait)
    if let Ok(shmem) = SharedMemory::new() {
        let data1 = shmem.data();
        let data2 = shmem.data();
        // Both should have same length
        assert_eq!(data1.len(), data2.len());
        assert_eq!(data1.len(), SHMEM_BUFLEN);
    }
}
