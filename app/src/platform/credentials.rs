//! Secrets kept in the Windows Credential Manager, under a name.

use windows::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
};
use windows::core::{HSTRING, PWSTR, Result};

/// The secret kept under a name, if any.
pub(crate) fn load(name: &str) -> Option<String> {
    let mut found: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: on success `found` points to a credential that is ours until
    // `CredFree`, and its blob is `CredentialBlobSize` bytes long; it is copied
    // before freeing it.
    let secret = unsafe {
        CredReadW(&HSTRING::from(name), CRED_TYPE_GENERIC, None, &raw mut found).ok()?;
        let credential = &*found;
        let len = credential.CredentialBlobSize as usize;
        let blob = if len == 0 { Vec::new() } else { std::slice::from_raw_parts(credential.CredentialBlob, len).to_vec() };
        CredFree(found as *const _);
        blob
    };
    String::from_utf8(secret).ok().filter(|s| !s.is_empty())
}

/// Keeps a secret under a name, in place of the one there was.
pub(crate) fn save(name: &str, secret: &str) -> Result<()> {
    let mut target: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let mut blob = secret.as_bytes().to_vec();
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: the name (null-terminated) and the blob (of the size given)
    // outlive the call, which copies them.
    unsafe { CredWriteW(&raw const credential, 0) }
}

/// Forgets the secret kept under a name.
pub(crate) fn forget(name: &str) {
    // SAFETY: the name is a null-terminated string that outlives the call.
    let _ = unsafe { CredDeleteW(&HSTRING::from(name), CRED_TYPE_GENERIC, None) };
}
