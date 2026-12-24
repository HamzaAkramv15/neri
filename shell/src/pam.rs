// Проверка пароля через PAM напрямую (libpam), без лишних crate'ов и bindgen. Свой файл
// сервиса лежит в ~/.local/state/neri/pam: только pam_unix, без журналов входа (faillock не
// запрёт учётку за опечатки). Пользователя не из /etc/passwd (LDAP, SSSD, systemd-homed)
// pam_unix не знает: ему — системный сервис входа, как у swaylock.

use std::ffi::{c_char, c_int, c_void, CString};

#[repr(C)]
struct PamMessage {
    msg_style: c_int,
    msg: *const c_char,
}

#[repr(C)]
struct PamResponse {
    resp: *mut c_char,
    resp_retcode: c_int,
}

#[repr(C)]
struct PamConv {
    conv: extern "C" fn(c_int, *mut *const PamMessage, *mut *mut PamResponse, *mut c_void) -> c_int,
    appdata_ptr: *mut c_void,
}

#[link(name = "pam")]
extern "C" {
    fn pam_start(service: *const c_char, user: *const c_char, conv: *const PamConv, pamh: *mut *mut c_void) -> c_int;
    fn pam_start_confdir(service: *const c_char, user: *const c_char, conv: *const PamConv, confdir: *const c_char, pamh: *mut *mut c_void) -> c_int;
    fn pam_authenticate(pamh: *mut c_void, flags: c_int) -> c_int;
    fn pam_end(pamh: *mut c_void, status: c_int) -> c_int;
}

const PAM_SUCCESS: c_int = 0;
const PAM_BUF_ERR: c_int = 5;
const PAM_PROMPT_ECHO_OFF: c_int = 1;
const PAM_PROMPT_ECHO_ON: c_int = 2;

extern "C" fn conv(n: c_int, msgs: *mut *const PamMessage, resp: *mut *mut PamResponse, data: *mut c_void) -> c_int {
    // SAFETY: PAM calls this with `n` messages in `msgs` and a place for the responses in `resp`; `data` is the NUL-terminated password our caller passed in `PamConv.appdata_ptr` and keeps alive for the whole authenticate call. The response array is calloc'ed here and freed by PAM, as the protocol says.
    unsafe {
        let arr = libc::calloc(n as usize, std::mem::size_of::<PamResponse>()) as *mut PamResponse;
        if arr.is_null() {
            return PAM_BUF_ERR;
        }
        let pass = data as *const c_char;
        for i in 0..n as isize {
            let m = *msgs.offset(i);
            let style = (*m).msg_style;
            if style == PAM_PROMPT_ECHO_OFF || style == PAM_PROMPT_ECHO_ON {
                (*arr.offset(i)).resp = libc::strdup(pass);
            }
        }
        *resp = arr;
    }
    PAM_SUCCESS
}

const SERVICE: &str = "# neri lock: password check only\nauth required pam_unix.so\n";

/// пользователь записан в /etc/passwd: его пароль у pam_unix
fn local_user(name: &[u8]) -> bool {
    let Ok(t) = std::fs::read("/etc/passwd") else { return true };
    t.split(|b| *b == b'\n').any(|l| l.len() > name.len() && l.starts_with(name) && l[name.len()] == b':')
}

/// системный сервис входа для не-локальных пользователей: первый, что есть в системе
fn system_service() -> Option<&'static str> {
    ["system-local-login", "login"].into_iter().find(|s| ["/etc/pam.d", "/usr/lib/pam.d", "/usr/etc/pam.d"].iter().any(|d| std::path::Path::new(d).join(s).exists()))
}

/// the answer of the password check (K-18: "the check could not run" is not "the password is wrong")
#[derive(Debug, PartialEq, Clone)]
pub enum Verdict {
    Ok,
    /// PAM ran and said no
    Wrong,
    /// the check itself could not run (no user, no service file, PAM failed inside): the screen stays locked, says why, and does not count it as a
    /// wrong password
    Broken(String),
}

// PAM return codes that mean "the machinery failed", not "the password is wrong" (PAM_SERVICE_ERR, PAM_SYSTEM_ERR, PAM_BUF_ERR, PAM_CONV_ERR, PAM_ABORT)
const BROKEN: [c_int; 5] = [3, 4, 5, 19, 26];

/// what an `pam_authenticate` return code means
fn verdict_of(rc: c_int) -> Verdict {
    if rc == PAM_SUCCESS {
        Verdict::Ok
    } else if BROKEN.contains(&rc) {
        Verdict::Broken(crate::tf!("PAM ответил ошибкой {}", "PAM failed with error {}", "o PAM falhou com o erro {}", rc))
    } else {
        Verdict::Wrong
    }
}

pub fn console_hint() -> String {
    crate::tf!("исправьте на консоли: Ctrl+Alt+F3", "fix it on a text console: Ctrl+Alt+F3", "corrija no console: Ctrl+Alt+F3")
}

/// our service file, written if it is missing or different; an error says what could not be done
fn ensure_service(dir: &std::path::Path) -> Result<(), String> {
    let f = dir.join("neri-lock");
    if std::fs::read_to_string(&f).map(|t| t == SERVICE).unwrap_or(false) {
        return Ok(());
    }
    std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&f, SERVICE)).map_err(|e| format!("{}: {e}", f.display()))
}

pub fn check(password: &str) -> Verdict {
    let dir = crate::config::state_dir().join("pam");
    // SAFETY: getuid has no arguments and cannot fail
    let Some(user) = neri_px::paths::user_name_of(unsafe { libc::getuid() }) else {
        return Verdict::Broken(format!("{}\n{}", crate::tf!("не найден пользователь сеанса", "the session's user was not found", "o usuário da sessão não foi encontrado"), console_hint()));
    };
    let sys = if local_user(user.to_bytes()) { None } else { system_service() };
    if sys.is_none() {
        if let Err(e) = ensure_service(&dir) {
            eprintln!("neri: the lock's PAM service file could not be written: {e}");
            return Verdict::Broken(format!("{}\n{}", crate::tf!("не удалось записать файл службы PAM", "the PAM service file could not be written", "não foi possível gravar o arquivo de serviço do PAM"), console_hint()));
        }
    }
    // a password with a NUL byte cannot be one (PAM takes C strings): it is simply wrong
    let Ok(pass) = CString::new(password) else { return Verdict::Wrong };
    let (Ok(svc), Ok(cdir)) = (CString::new(sys.unwrap_or("neri-lock")), CString::new(dir.to_string_lossy().as_bytes())) else {
        return Verdict::Broken(console_hint());
    };
    let c = PamConv { conv, appdata_ptr: pass.as_ptr() as *mut c_void };
    let mut h: *mut c_void = std::ptr::null_mut();
    // SAFETY: `svc`, `user`, `cdir` and the password behind `c.appdata_ptr` are CStrings that live to the end of this block; `h` is the handle PAM fills in and `pam_end` is called on it exactly once on every path after a successful start.
    unsafe {
        let started = if sys.is_some() { pam_start(svc.as_ptr(), user.as_ptr(), &c, &mut h) } else { pam_start_confdir(svc.as_ptr(), user.as_ptr(), &c, cdir.as_ptr(), &mut h) };
        if started != PAM_SUCCESS {
            eprintln!("neri: pam_start failed with {started}");
            // the password copy is wiped on this way out too
            neri_px::ui::wipe_bytes(&mut pass.into_bytes());
            return Verdict::Broken(format!("{}\n{}", crate::tf!("PAM не запустился", "PAM could not start", "o PAM não pôde iniciar"), console_hint()));
        }
        let r = pam_authenticate(h, 0);
        pam_end(h, r);
        // копия пароля для PAM — затереть
        let mut b = pass.into_bytes();
        neri_px::ui::wipe_bytes(&mut b);
        match verdict_of(r) {
            Verdict::Broken(m) => Verdict::Broken(format!("{m}\n{}", console_hint())),
            v => v,
        }
    }
}

#[cfg(test)]
mod verdict_tests {
    use super::*;

    #[test]
    fn a_failing_machinery_is_not_a_wrong_password() {
        assert_eq!(verdict_of(0), Verdict::Ok);
        // PAM_AUTH_ERR (7), PAM_USER_UNKNOWN (10), PAM_MAXTRIES (11): the password is wrong
        for rc in [7, 10, 11, 9] {
            assert_eq!(verdict_of(rc), Verdict::Wrong, "code {rc}");
        }
        // PAM_SERVICE_ERR (3), PAM_SYSTEM_ERR (4), PAM_BUF_ERR (5), PAM_CONV_ERR (19), PAM_ABORT (26): the check broke
        for rc in [3, 4, 5, 19, 26] {
            assert!(matches!(verdict_of(rc), Verdict::Broken(_)), "code {rc}");
        }
    }

    #[test]
    fn an_unwritable_service_folder_is_reported_with_its_path() {
        let d = neri_px::paths::private_tmp("pam-service").unwrap();
        // a FILE where the folder should be: creating the folder fails
        let blocker = d.join("pam");
        std::fs::write(&blocker, "x").unwrap();
        let e = ensure_service(&blocker).unwrap_err();
        assert!(e.contains("neri-lock"), "{e}");
        assert!(ensure_service(&d.join("ok")).is_ok());
        assert!(ensure_service(&d.join("ok")).is_ok(), "the second time it is already right");
        crate::config::rm_dir(&d);
    }
}
