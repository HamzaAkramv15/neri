// systemd's notification socket, enough of it for a service of type notify with a watchdog: READY once the shell is up, WATCHDOG every
// 20 s. Without NOTIFY_SOCKET (started by niri's loop, not by systemd) nothing is sent and nothing costs anything.

use std::os::unix::net::UnixDatagram;

/// the address a notification goes to: a path, or `@name` for an abstract socket (how systemd usually names it)
fn send_to(addr: &str, msg: &str) -> std::io::Result<()> {
    let sock = UnixDatagram::unbound()?;
    if let Some(name) = addr.strip_prefix('@') {
        use std::os::linux::net::SocketAddrExt;
        let a = std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes())?;
        sock.send_to_addr(msg.as_bytes(), &a)?;
    } else {
        sock.send_to(msg.as_bytes(), addr)?;
    }
    Ok(())
}

/// true when the shell runs under a service manager that wants notifications
pub fn wanted() -> bool {
    std::env::var_os("NOTIFY_SOCKET").is_some()
}

pub fn notify(msg: &str) {
    if let Some(addr) = std::env::var("NOTIFY_SOCKET").ok().filter(|a| !a.is_empty()) {
        let _ = send_to(&addr, msg);
    }
}

pub fn ready() {
    notify("READY=1");
}

pub fn watchdog() {
    notify("WATCHDOG=1");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_reaches_a_path_socket_and_an_abstract_one() {
        let dir = std::env::temp_dir().join(format!("neri-sdnotify-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("notify.sock");
        let rx = UnixDatagram::bind(&p).unwrap();
        send_to(p.to_str().unwrap(), "READY=1").unwrap();
        let mut buf = [0u8; 64];
        let n = rx.recv(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"READY=1");
        // abstract: the receiver binds the same name
        use std::os::linux::net::SocketAddrExt;
        let name = format!("neri-test-{}", std::process::id());
        let a = std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
        let rx2 = UnixDatagram::bind_addr(&a).unwrap();
        send_to(&format!("@{name}"), "WATCHDOG=1").unwrap();
        let n = rx2.recv(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"WATCHDOG=1");
        crate::config::rm_dir(dir);
    }

    #[test]
    fn nothing_is_sent_without_a_socket() {
        // no panic, no error: the call is simply a no-op when the variable is absent or empty
        notify("READY=1");
    }
}
