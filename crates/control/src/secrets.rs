//! The Streamer.bot password, kept in Windows Credential Manager. Never sent to a page or a file.

use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn read(target: &str) -> Option<String> {
    let name = wide(target);
    let mut found: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe {
        if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) == 0 {
            return None;
        }
        let c = &*found;
        let bytes = if c.CredentialBlobSize == 0 {
            Vec::new()
        } else {
            std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()
        };
        CredFree(found.cast());
        String::from_utf8(bytes).ok().filter(|p| !p.is_empty())
    }
}

pub fn write(target: &str, password: &str) -> bool {
    let (mut name, mut user) = (wide(target), wide("Streamer.bot"));
    let mut blob = password.as_bytes().to_vec();
    let c = CREDENTIALW {
        Flags: 0,
        Type: CRED_TYPE_GENERIC,
        TargetName: name.as_mut_ptr(),
        Comment: std::ptr::null_mut(),
        LastWritten: FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 },
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: std::ptr::null_mut(),
        TargetAlias: std::ptr::null_mut(),
        UserName: user.as_mut_ptr(),
    };
    unsafe { CredWriteW(&c, 0) != 0 }
}

pub fn forget(target: &str) {
    let name = wide(target);
    unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) };
}
