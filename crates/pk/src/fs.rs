//! Small whole files: settings, theme files. Reading refuses anything over 256 KB.
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::ptr::{null, null_mut};
use crate::wide::to_wide;
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CREATE_ALWAYS, CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FindClose, FindFirstFileW,
    FindNextFileW, GetFileSize, OPEN_EXISTING, ReadFile, WIN32_FIND_DATAW, WriteFile,
};

/// The names (without `ext`) of the files in `dir` ending in `ext`.
pub fn list_files(dir: &str, ext: &str) -> Vec<String> {
    let mut out = Vec::new();
    let pattern = to_wide(&format!("{dir}\\*{ext}"));
    let mut fd: WIN32_FIND_DATAW = unsafe { core::mem::zeroed() };
    let h = unsafe { FindFirstFileW(pattern.as_ptr(), &mut fd) };
    if h == INVALID_HANDLE_VALUE {
        return out;
    }
    loop {
        if fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY == 0 {
            let name = crate::wide::from_buf(&fd.cFileName);
            if let Some(stem) = name.strip_suffix(ext)
                && !stem.is_empty()
            {
                out.push(String::from(stem));
            }
        }
        if unsafe { FindNextFileW(h, &mut fd) } == 0 {
            break;
        }
    }
    unsafe { FindClose(h) };
    out
}

pub fn read_file(path: &str) -> Option<Vec<u8>> {
    let w = to_wide(path);
    let h = unsafe { CreateFileW(w.as_ptr(), GENERIC_READ, FILE_SHARE_READ, null(), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, null_mut()) };
    if h == INVALID_HANDLE_VALUE {
        return None;
    }
    let size = unsafe { GetFileSize(h, null_mut()) };
    if size == u32::MAX || size > 256 * 1024 {
        unsafe { CloseHandle(h) };
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    let mut read = 0u32;
    let ok = unsafe { ReadFile(h, buf.as_mut_ptr(), size, &mut read, null_mut()) } != 0;
    unsafe { CloseHandle(h) };
    ok.then(|| {
        buf.truncate(read as usize);
        buf
    })
}

pub fn write_file(path: &str, bytes: &[u8]) -> Result<(), String> {
    let w = to_wide(path);
    let h = unsafe { CreateFileW(w.as_ptr(), GENERIC_WRITE, 0, null(), CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, null_mut()) };
    if h == INVALID_HANDLE_VALUE {
        return Err(format!("Could not write {path}."));
    }
    let mut written = 0u32;
    let ok = unsafe { WriteFile(h, bytes.as_ptr(), bytes.len() as u32, &mut written, null_mut()) } != 0;
    unsafe { CloseHandle(h) };
    if ok && written as usize == bytes.len() { Ok(()) } else { Err(format!("Could not write {path}.")) }
}
