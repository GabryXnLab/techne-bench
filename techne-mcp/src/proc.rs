//! I comandi degli strumenti, i server a monte e i loro discendenti: ognuno in un gruppo di processi
//! proprio, ucciso intero. Uccidere il solo figlio lascia vivi i nipoti (quelli di `npx`), che tengono aperte
//! le pipe. Fuori da Unix di un comando si uccide solo il figlio; un server a monte sta in un Job Object.

use std::process::{Child, Command};

use process_wrap::tokio::CommandWrap;

pub(crate) fn own_group(cmd: &mut Command) {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(cmd, 0);
    #[cfg(not(unix))]
    let _ = cmd;
}

/// Il figlio è uscito? Su Linux senza raccoglierlo (`WNOWAIT`): resta uno zombie e il suo pid, che è anche il
/// gruppo, non si riassegna finché [`kill_group`] non l'ha usato. Con `try_wait` il figlio verrebbe raccolto
/// subito e un `killpg` successivo potrebbe colpire un gruppo di altri.
pub(crate) fn exited(child: &mut Child) -> std::io::Result<bool> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        // SAFETY: `siginfo_t` è un tipo C valido a zero; `waitid` scrive solo lì.
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let options = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
        // SAFETY: `info` vive per tutta la chiamata.
        if unsafe { libc::waitid(libc::P_PID, libc::id_t::from(child.id()), &mut info, options) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: dopo `waitid` riuscita il campo è inizializzato (zero se nessuno è ancora uscito).
        Ok(unsafe { info.si_pid() } != 0)
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    child.try_wait().map(|s| s.is_some())
}

/// Il pid è ancora un nostro figlio non raccolto (vivo o zombie)? Se no il gruppo può essere di altri.
#[cfg(unix)]
fn unreaped_child(pid: i32) -> bool {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        // SAFETY: come in [`exited`].
        let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
        let options = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
        // SAFETY: `info` vive per tutta la chiamata.
        libc::id_t::try_from(pid).is_ok_and(|id| unsafe { libc::waitid(libc::P_PID, id, &mut info, options) } == 0)
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        let _ = pid;
        true
    }
}

/// Va chiamata su un figlio avviato con [`own_group`], prima che sia raccolto (vedi [`exited`]).
pub(crate) fn kill_group(child: &mut Child) {
    #[cfg(unix)]
    if let Ok(group) = i32::try_from(child.id()) {
        // SAFETY: `killpg` non tocca memoria del processo. Il numero è quello del gruppo creato per
        // questo figlio: finché ha membri non viene riassegnato, e senza membri la chiamata fallisce.
        unsafe { libc::killpg(group, libc::SIGKILL) };
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Il comando di un server a monte, da avviare in un gruppo (Unix) o in un Job Object che muore con
/// l'ultimo suo handle, quindi anche con questo processo (Windows).
pub(crate) fn grouped(cmd: tokio::process::Command) -> CommandWrap {
    #[allow(unused_mut)]
    let mut wrap = CommandWrap::from(cmd);
    #[cfg(unix)]
    wrap.wrap(process_wrap::tokio::ProcessGroup::leader());
    #[cfg(windows)]
    wrap.wrap(process_wrap::tokio::KillOnDrop).wrap(process_wrap::tokio::JobObject);
    wrap
}

/// Il gruppo di un server a monte, ucciso quando si lascia cadere. `rmcp` uccide il gruppo solo se il capo
/// non esce da sé: se esce alla chiusura di stdin, i nipoti resterebbero. Su Windows basta il Job Object.
#[derive(Default)]
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) struct GroupGuard(Option<u32>);

impl GroupGuard {
    /// `leader` = pid di un processo avviato con [`grouped`].
    pub(crate) fn new(leader: Option<u32>) -> Self {
        GroupGuard(leader)
    }
}

impl Drop for GroupGuard {
    fn drop(&mut self) {
        #[cfg(unix)]
        // Zero è il gruppo di chi chiama: mai. Se il capo è già stato raccolto (il server a monte è uscito e
        // `rmcp` l'ha atteso) e il gruppo non ha più membri, il numero può essere di altri: si disarma.
        if let Some(group) = self.0.and_then(|p| i32::try_from(p).ok()).filter(|g| *g > 0 && unreaped_child(*g)) {
            // SAFETY: come in `kill_group`: il capo non raccolto tiene il numero riservato.
            unsafe { libc::killpg(group, libc::SIGKILL) };
        }
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "android")))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// `exited` non raccoglie il figlio: il pid resta riservato (zombie) fino a `wait`, poi non è più nostro e
    /// la guardia non deve segnalare un gruppo che potrebbe essere di altri.
    #[test]
    fn exited_does_not_reap_and_a_reaped_leader_disarms_the_guard() {
        let mut cmd = Command::new("true");
        own_group(&mut cmd);
        let mut child = cmd.spawn().unwrap();
        let pid = i32::try_from(child.id()).unwrap();
        let t0 = Instant::now();
        while !exited(&mut child).unwrap() {
            assert!(t0.elapsed() < Duration::from_secs(5), "`true` non è uscito");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(unreaped_child(pid), "uscito ma non raccolto: il pid è ancora nostro");
        child.wait().unwrap();
        assert!(!unreaped_child(pid), "raccolto: il pid può essere di altri");
    }
}
