use std::io;
use std::os::unix::io::RawFd;
use std::ptr;
use std::slice;

/// Shared memory buffer size (1 MB) - must match secondary programs
pub const SHMEM_BUFLEN: usize = 1_000_000;

/// Environment variable for shared memory file descriptor
pub const SHMEM_ENV: &str = "IDLDIFF_SHMEM";

/// Shared memory structure for inter-process communication
/// Layout: [u64 length][data buffer]
pub struct SharedMemory {
    fd: RawFd,
    map: *mut u8,
    total_size: usize,
}

impl SharedMemory {
    /// Create a new shared memory region
    pub fn new() -> io::Result<Self> {
        let pid = unsafe { libc::getpid() };
        let shmem_name = format!("/IDLDiff_SharedMemory_{}", pid);

        // Create shared memory object
        let fd = unsafe {
            let name_cstr = std::ffi::CString::new(shmem_name.clone())
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Invalid shmem name"))?;

            libc::shm_open(
                name_cstr.as_ptr(),
                libc::O_RDWR | libc::O_CREAT | libc::O_EXCL,
                0o600,
            )
        };

        if fd < 0 {
            return Err(io::Error::last_os_error());
        }

        let total_size = SHMEM_BUFLEN + std::mem::size_of::<u64>();

        // Set size of shared memory
        let ret = unsafe { libc::ftruncate(fd, total_size as i64) };
        if ret != 0 {
            unsafe { libc::close(fd) };
            return Err(io::Error::last_os_error());
        }

        // Map shared memory
        let map = unsafe {
            libc::mmap(
                ptr::null_mut(),
                total_size,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd,
                0,
            )
        };

        if map == libc::MAP_FAILED {
            unsafe { libc::close(fd) };
            return Err(io::Error::last_os_error());
        }

        // Unlink the shared memory name (it will remain accessible via fd)
        unsafe {
            let name_cstr = std::ffi::CString::new(shmem_name).unwrap();
            libc::shm_unlink(name_cstr.as_ptr());
        }

        // Duplicate fd for passing to children
        let dup_fd = unsafe { libc::dup(fd) };
        if dup_fd < 0 {
            unsafe {
                libc::munmap(map, total_size);
                libc::close(fd);
            }
            return Err(io::Error::last_os_error());
        }

        // Close original fd, keep the duplicated one
        unsafe { libc::close(fd) };

        Ok(SharedMemory {
            fd: dup_fd,
            map: map as *mut u8,
            total_size,
        })
    }

    /// Get the file descriptor for passing to child processes
    pub fn fd(&self) -> RawFd {
        self.fd
    }

    /// Set the length field
    pub fn set_len(&mut self, len: u64) {
        unsafe {
            let len_ptr = self.map as *mut u64;
            *len_ptr = len;
        }
    }

    /// Get the length field
    pub fn get_len(&self) -> u64 {
        unsafe {
            let len_ptr = self.map as *const u64;
            *len_ptr
        }
    }

    /// Get a mutable reference to the data buffer
    pub fn data_mut(&mut self) -> &mut [u8] {
        unsafe {
            let data_ptr = self.map.add(std::mem::size_of::<u64>());
            slice::from_raw_parts_mut(data_ptr, SHMEM_BUFLEN)
        }
    }

    /// Get a reference to the data buffer
    pub fn data(&self) -> &[u8] {
        unsafe {
            let data_ptr = self.map.add(std::mem::size_of::<u64>());
            slice::from_raw_parts(data_ptr, SHMEM_BUFLEN)
        }
    }

    /// Write data to shared memory
    pub fn write_data(&mut self, data: &[u8]) -> io::Result<()> {
        if data.len() > SHMEM_BUFLEN {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Data exceeds buffer size",
            ));
        }

        let buf = self.data_mut();
        buf[..data.len()].copy_from_slice(data);
        self.set_len(data.len() as u64);

        Ok(())
    }

    /// Read data from shared memory
    pub fn read_data(&self) -> &[u8] {
        let len = self.get_len() as usize;
        &self.data()[..len.min(SHMEM_BUFLEN)]
    }
}

impl Drop for SharedMemory {
    fn drop(&mut self) {
        unsafe {
            libc::munmap(self.map as *mut libc::c_void, self.total_size);
            libc::close(self.fd);
        }
    }
}

unsafe impl Send for SharedMemory {}
unsafe impl Sync for SharedMemory {}
