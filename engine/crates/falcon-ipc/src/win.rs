//! Windows parts: a pipe only this user can open, and a check of who is at the other end.

use std::ffi::c_void;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::ptr::null_mut;
use tokio::net::windows::named_pipe::{NamedPipeClient, NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, HANDLE};
use windows_sys::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER};
use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};

/// 128 random bits as text.
pub fn random_hex() -> io::Result<String> {
    let mut b = [0u8; 16];
    // SAFETY: the buffer and its length match; a null algorithm is what this flag asks for.
    let r = unsafe { BCryptGenRandom(null_mut(), b.as_mut_ptr(), b.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if r != 0 {
        return Err(io::Error::other(format!("no random numbers (0x{r:x})")));
    }
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: only made from handles we opened, and closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// The user a process runs as, as text (S-1-5-21-...).
fn user_of(process: HANDLE) -> io::Result<String> {
    // SAFETY: every pointer is to a live local of the size given; the token information is read only
    // after the call says it filled the buffer, which is aligned for TOKEN_USER (u64 elements).
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let token = Handle(token);
        let mut buf = [0u64; 32]; // TOKEN_USER plus the longest SID (68 bytes)
        let mut len = 0u32;
        if GetTokenInformation(token.0, TokenUser, buf.as_mut_ptr() as *mut c_void, std::mem::size_of_val(&buf) as u32, &mut len) == 0 {
            return Err(io::Error::last_os_error());
        }
        let sid = (*(buf.as_ptr() as *const TOKEN_USER)).User.Sid;
        let mut text: *mut u16 = null_mut();
        if ConvertSidToStringSidW(sid, &mut text) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut n = 0;
        while *text.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(text, n));
        LocalFree(text as *mut c_void);
        Ok(s)
    }
}

/// Access for the current user only.
struct OnlyMe(PSECURITY_DESCRIPTOR);

// SAFETY: the descriptor is never changed after it's made.
unsafe impl Send for OnlyMe {}

impl OnlyMe {
    fn new() -> io::Result<OnlyMe> {
        // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
        let me = user_of(unsafe { GetCurrentProcess() })?;
        // D:P = these entries only, nothing inherited; all access for this user, none for anyone else
        let sddl: Vec<u16> = format!("D:P(A;;GA;;;{me})").encode_utf16().chain(std::iter::once(0)).collect();
        let mut sd: PSECURITY_DESCRIPTOR = null_mut();
        // SAFETY: the text ends with 0; `sd` receives memory that Drop frees.
        if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut sd, null_mut()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(OnlyMe(sd))
    }

    fn pipe(&self, name: &str, first: bool) -> io::Result<NamedPipeServer> {
        let mut sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: self.0, bInheritHandle: 0 };
        let mut o = ServerOptions::new();
        o.first_pipe_instance(first).reject_remote_clients(true);
        // SAFETY: `sa` and the descriptor it points to live through the call.
        unsafe { o.create_with_security_attributes_raw(name, &mut sa as *mut _ as *mut c_void) }
    }
}

impl Drop for OnlyMe {
    fn drop(&mut self) {
        // SAFETY: allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW, freed once.
        unsafe { LocalFree(self.0) };
    }
}

pub struct Listener {
    name: String,
    access: OnlyMe,
    /// The instance the next client connects to. There is always one, so the name stays ours.
    next: Option<NamedPipeServer>,
}

impl Listener {
    /// Fails when another process already has a pipe of this name.
    pub fn new(name: &str) -> io::Result<Listener> {
        let access = OnlyMe::new()?;
        let next = Some(access.pipe(name, true)?);
        Ok(Listener { name: name.to_string(), access, next })
    }

    pub async fn accept(&mut self) -> io::Result<NamedPipeServer> {
        if self.next.is_none() {
            self.next = Some(self.access.pipe(&self.name, false)?);
        }
        let server = self.next.as_ref().expect("just made");
        if let Err(e) = server.connect().await {
            // that client is gone (it may have left before we looked): start over with a new instance
            let fresh = self.access.pipe(&self.name, false)?;
            self.next = Some(fresh);
            return Err(e);
        }
        let fresh = self.access.pipe(&self.name, false).ok();
        Ok(std::mem::replace(&mut self.next, fresh).expect("just connected"))
    }
}

/// Before anything is sent: is the process at the other end ours? It must run as the same user, and
/// be the falcon.exe that sits next to this host.
pub fn check_server(pipe: &NamedPipeClient) -> Result<(), String> {
    let mut pid = 0u32;
    // SAFETY: the pipe handle is open for the whole call, `pid` is a live local.
    if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle() as HANDLE, &mut pid) } == 0 {
        return Err("unknown process".into());
    }
    // SAFETY: plain call; the result is checked before use.
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return Err(format!("process {pid} belongs to someone else"));
    }
    let h = Handle(h);
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
    let me = user_of(unsafe { GetCurrentProcess() }).map_err(|e| e.to_string())?;
    if user_of(h.0).ok().as_deref() != Some(me.as_str()) {
        return Err(format!("process {pid} runs as another user"));
    }
    if cfg!(any(debug_assertions, feature = "test-overrides")) {
        return Ok(()); // tests stand in for Falcon with programs of their own
    }
    let mut path = [0u16; 1024];
    let mut n = path.len() as u32;
    // SAFETY: `n` holds the buffer's length and receives how much was written.
    if unsafe { QueryFullProcessImageNameW(h.0, 0, path.as_mut_ptr(), &mut n) } == 0 {
        return Err(format!("process {pid} can't be checked"));
    }
    let theirs = std::path::PathBuf::from(String::from_utf16_lossy(&path[..n as usize]));
    let ours = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("falcon.exe");
    let same = match (std::fs::canonicalize(&theirs), std::fs::canonicalize(&ours)) {
        (Ok(a), Ok(b)) => a.as_os_str().eq_ignore_ascii_case(b.as_os_str()),
        _ => false,
    };
    if same {
        Ok(())
    } else {
        Err(theirs.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default())
    }
}
