//! A command ended from outside ends what it started. `nuclear run`, `nuclear test`, `nuclear device` keep a server,
//! a `flutter run` and its browser as their children: a SIGTERM (`kill <pid>`, a process manager, an agent's script)
//! ended only the command, and the server stayed with its port. Ctrl+C and a closed terminal need nothing: the
//! terminal signals every process of the group. On Windows a process and its children end together (`taskkill /T`).

#[cfg(unix)]
mod unix {
    use std::process::Command;
    use std::sync::Once;
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::time::Duration;

    static ENDED: AtomicI32 = AtomicI32::new(0);

    extern "C" fn on_signal(signal: libc::c_int) {
        ENDED.store(signal, Ordering::SeqCst);
    }

    /// Every process below `pid`: its children, theirs, and so on.
    pub fn descendants(pid: u32) -> Vec<u32> {
        let mut all = Vec::new();
        let mut level = vec![pid];
        while !level.is_empty() {
            let mut next: Vec<u32> = Vec::new();
            for p in level {
                if let Ok(out) = Command::new("pgrep").args(["-P", &p.to_string()]).output() {
                    next.extend(String::from_utf8_lossy(&out.stdout).split_whitespace().filter_map(|c| c.parse::<u32>().ok()));
                }
            }
            all.extend(&next);
            level = next;
        }
        all
    }

    fn alive(pid: u32) -> bool {
        // a process that ended and nobody waited for yet still answers a signal: its state says it (Linux)
        match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
            Ok(stat) => !stat.rsplit(')').next().is_some_and(|rest| rest.trim_start().starts_with('Z')),
            Err(_) => !cfg!(target_os = "linux") && unsafe { libc::kill(pid as i32, 0) == 0 },
        }
    }

    /// Asks every process below `pid` to end, and waits for them (3 seconds at most: a server frees its port).
    pub fn end(pid: u32) {
        let all = descendants(pid);
        for child in &all {
            unsafe { libc::kill(*child as i32, libc::SIGTERM) };
        }
        for _ in 0..30 {
            if !all.iter().any(|c| alive(*c)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    pub fn watch() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
            unsafe {
                libc::signal(libc::SIGTERM, handler);
                libc::signal(libc::SIGHUP, handler);
            }
            std::thread::spawn(|| {
                loop {
                    let signal = ENDED.load(Ordering::SeqCst);
                    if signal != 0 {
                        end(std::process::id());
                        std::process::exit(128 + signal);
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
        });
    }
}

/// From now on, a SIGTERM or a SIGHUP of this command ends its children first. Called before a child that may run
/// long is started; calling it again does nothing.
pub fn watch() {
    #[cfg(unix)]
    unix::watch();
}

#[cfg(all(test, unix))]
mod tests {
    use super::unix::{descendants, end};
    use std::process::Command;
    use std::time::Duration;

    #[test]
    fn a_command_ends_every_process_below_it() {
        // a shell that keeps a child of its own, as `sh -c "<server>"` does
        let mut shell = Command::new("sh").args(["-c", "sleep 30 & sleep 30; wait"]).spawn().unwrap();
        let below = (0..50)
            .find_map(|_| {
                std::thread::sleep(Duration::from_millis(40));
                Some(descendants(shell.id())).filter(|d| d.len() == 2)
            })
            .expect("the shell's two children");
        end(shell.id());
        for pid in below {
            assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists() || cfg!(not(target_os = "linux")), "{pid} still runs");
        }
        let _ = shell.kill();
        let _ = shell.wait();
    }
}
