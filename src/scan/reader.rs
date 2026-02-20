use crate::error::{HdError, Result};
use std::os::unix::fs::FileExt;
use std::os::unix::io::AsRawFd;
use std::path::Path;

const ALIGNMENT: usize = 4096;

/// Obtém tamanho do dispositivo em bytes via ioctl BLKGETSIZE64
pub fn get_device_size(device_path: &Path) -> Result<u64> {
    let file = std::fs::File::open(device_path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            HdError::PermissionDenied(device_path.display().to_string())
        } else {
            HdError::Io(e)
        }
    })?;

    let fd = file.as_raw_fd();
    let mut size: u64 = 0;

    // BLKGETSIZE64 = _IOR(0x12, 114, size_of::<u64>()) = 0x80081272
    nix::ioctl_read!(blkgetsize64, 0x12, 114, u64);
    unsafe {
        blkgetsize64(fd, &mut size).map_err(|e| HdError::ReadError(e.to_string()))?;
    }

    Ok(size)
}

/// Abre dispositivo com O_DIRECT para bypass do page cache
pub fn open_direct(device_path: &Path) -> Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECT)
        .open(device_path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                HdError::PermissionDenied(device_path.display().to_string())
            } else {
                HdError::ReadError(format!("{device_path:?}: {e}"))
            }
        })
}

/// Buffer alinhado para O_DIRECT
pub struct AlignedBuffer {
    ptr: *mut u8,
    len: usize,
}

// SAFETY: O buffer é owned e não compartilhado entre threads sem sincronização
unsafe impl Send for AlignedBuffer {}
unsafe impl Sync for AlignedBuffer {}

impl AlignedBuffer {
    pub fn new(size: usize) -> Self {
        // Aloca com alinhamento de 4096 bytes
        let layout = std::alloc::Layout::from_size_align(size, ALIGNMENT).expect("invalid layout");
        let ptr = unsafe { std::alloc::alloc_zeroed(layout) };
        if ptr.is_null() {
            std::alloc::handle_alloc_error(layout);
        }

        AlignedBuffer { ptr, len: size }
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Drop for AlignedBuffer {
    fn drop(&mut self) {
        let layout =
            std::alloc::Layout::from_size_align(self.len, ALIGNMENT).expect("invalid layout");
        unsafe {
            std::alloc::dealloc(self.ptr, layout);
        }
    }
}

/// Lê exatamente N bytes a partir de offset via pread (1 syscall)
pub fn read_at(file: &std::fs::File, buf: &mut AlignedBuffer, offset: u64) -> Result<usize> {
    let slice = buf.as_mut_slice();
    FileExt::read_at(file, slice, offset)
        .map_err(|e| HdError::ReadError(format!("read at offset {offset}: {e}")))
}
