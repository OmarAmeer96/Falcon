//! Windows sign-in on the test server (`auth=negotiate`): the server side of Negotiate / NTLM
//! through SSPI, so the WinHTTP client can be tested for real on a Windows machine. On other
//! systems the server only asks for it (the client must then report that it can't sign in).

/// The sign-in state of one connection (NTLM is per connection).
#[derive(Default)]
pub struct ConnAuth {
    pub signed_in: bool,
    #[cfg(windows)]
    ctx: Option<win::Ctx>,
}

pub enum Step {
    /// Answer 401 with this WWW-Authenticate value.
    Challenge(String),
    /// Signed in.
    Done,
    Fail,
}

impl ConnAuth {
    /// One handshake step. `header` is the Authorization value ("Negotiate <base64>").
    pub fn step(&mut self, header: Option<&str>) -> Step {
        if self.signed_in {
            return Step::Done;
        }
        let Some(h) = header else { return Step::Challenge(String::new()) };
        let (scheme, token) = match h.split_once(' ') {
            Some((s, t)) if s.eq_ignore_ascii_case("negotiate") || s.eq_ignore_ascii_case("ntlm") => (s.to_string(), t.trim().to_string()),
            _ => return Step::Fail,
        };
        #[cfg(windows)]
        {
            use base64::Engine as _;
            let Ok(input) = base64::engine::general_purpose::STANDARD.decode(token) else { return Step::Fail };
            let ctx = self.ctx.get_or_insert_with(|| win::Ctx::new(&scheme));
            match ctx.accept(&input) {
                Some((out, done)) => {
                    if done {
                        self.signed_in = true;
                        return Step::Done;
                    }
                    Step::Challenge(format!("{scheme} {}", base64::engine::general_purpose::STANDARD.encode(out)))
                }
                None => Step::Fail,
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (scheme, token);
            Step::Fail
        }
    }
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{SEC_E_OK, SEC_I_CONTINUE_NEEDED};
    use windows_sys::Win32::Security::Authentication::Identity::*;
    use windows_sys::Win32::Security::Credentials::SecHandle;

    pub struct Ctx {
        cred: SecHandle,
        ctx: SecHandle,
        has_ctx: bool,
        ok: bool,
    }

    // the handles are only used from the connection's task
    unsafe impl Send for Ctx {}

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    impl Ctx {
        pub fn new(scheme: &str) -> Ctx {
            let package = wide(if scheme.eq_ignore_ascii_case("ntlm") { "NTLM" } else { "Negotiate" });
            let mut cred: SecHandle = unsafe { std::mem::zeroed() };
            let mut expiry = 0i64;
            let r = unsafe {
                AcquireCredentialsHandleW(std::ptr::null(), package.as_ptr(), SECPKG_CRED_INBOUND, std::ptr::null(), std::ptr::null(), None, std::ptr::null(), &mut cred, &mut expiry)
            };
            Ctx { cred, ctx: unsafe { std::mem::zeroed() }, has_ctx: false, ok: r == SEC_E_OK }
        }

        /// Returns the token to send back and whether sign-in finished.
        pub fn accept(&mut self, input: &[u8]) -> Option<(Vec<u8>, bool)> {
            if !self.ok {
                return None;
            }
            unsafe {
                let mut in_buf = SecBuffer { cbBuffer: input.len() as u32, BufferType: SECBUFFER_TOKEN, pvBuffer: input.as_ptr() as *mut _ };
                let in_desc = SecBufferDesc { ulVersion: SECBUFFER_VERSION, cBuffers: 1, pBuffers: &mut in_buf };
                let mut out_buf = SecBuffer { cbBuffer: 0, BufferType: SECBUFFER_TOKEN, pvBuffer: std::ptr::null_mut() };
                let mut out_desc = SecBufferDesc { ulVersion: SECBUFFER_VERSION, cBuffers: 1, pBuffers: &mut out_buf };
                let mut attrs = 0u32;
                let mut expiry = 0i64;
                let mut new_ctx: SecHandle = std::mem::zeroed();
                let prev = if self.has_ctx { &self.ctx as *const SecHandle } else { std::ptr::null() };
                let r = AcceptSecurityContext(
                    &self.cred,
                    prev,
                    &in_desc,
                    ASC_REQ_ALLOCATE_MEMORY | ASC_REQ_CONNECTION,
                    SECURITY_NATIVE_DREP,
                    if self.has_ctx { &mut self.ctx } else { &mut new_ctx },
                    &mut out_desc,
                    &mut attrs,
                    &mut expiry,
                );
                if !self.has_ctx {
                    self.ctx = new_ctx;
                    self.has_ctx = true;
                }
                let out = if out_buf.pvBuffer.is_null() {
                    Vec::new()
                } else {
                    let v = std::slice::from_raw_parts(out_buf.pvBuffer as *const u8, out_buf.cbBuffer as usize).to_vec();
                    FreeContextBuffer(out_buf.pvBuffer);
                    v
                };
                if r == SEC_E_OK {
                    Some((out, true))
                } else if r == SEC_I_CONTINUE_NEEDED {
                    Some((out, false))
                } else {
                    None
                }
            }
        }
    }

    impl Drop for Ctx {
        fn drop(&mut self) {
            unsafe {
                if self.has_ctx {
                    DeleteSecurityContext(&self.ctx);
                }
                if self.ok {
                    FreeCredentialsHandle(&self.cred);
                }
            }
        }
    }
}
