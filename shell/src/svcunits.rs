// `neri session`: start the shell as a systemd user service instead of niri's loop (opt-in). What it adds: the reason of every exit in the
// journal, a restart limit and a watchdog (config/systemd/). The default stays niri's loop, which also records every exit status
// (`shell-exits.log`); this is for people who want the service manager's tools.
// i18n: tf!

use crate::cmd::Sty;
use std::path::PathBuf;

const SERVICE: &str = include_str!("../../config/systemd/neri-shell.service");
const TARGET: &str = include_str!("../../config/systemd/neri-session.target");

fn unit_dir() -> PathBuf {
    crate::config::config_dir().parent().map(|p| p.to_path_buf()).unwrap_or_else(crate::config::home).join("systemd/user")
}

fn ctl(args: &[&str]) -> bool {
    std::process::Command::new("systemctl").arg("--user").args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

fn set_flag(on: bool) -> bool {
    let mut s = crate::config::Settings::load();
    s.session_units = on;
    let ok = crate::config::write_atomic(&crate::config::settings_path(), &s.to_json()).is_ok();
    let _ = crate::ipc::send("reload");
    ok
}

pub fn cli(y: &Sty, args: &[&str]) -> i32 {
    match args.first().copied().unwrap_or("status") {
        "enable" => {
            let d = unit_dir();
            if std::fs::create_dir_all(&d).is_err() || std::fs::write(d.join("neri-shell.service"), SERVICE).is_err() || std::fs::write(d.join("neri-session.target"), TARGET).is_err() {
                eprintln!("{}", crate::tf!("Не могу записать описания служб в {}", "Cannot write the unit files in {}", "Não consigo gravar os arquivos de unidade em {}", d.display()));
                return 1;
            }
            let _ = ctl(&["daemon-reload"]);
            if !set_flag(true) {
                return 1;
            }
            println!(" {} {}", y.ok("✓"), crate::tf!("Включено: со следующего входа шелл запускает systemd (перезапуск при сбое, watchdog, причины в journalctl --user -u neri-shell).", "On: from the next login systemd starts the shell (restart on failure, watchdog, reasons in journalctl --user -u neri-shell).", "Ligado: a partir do próximo login o systemd inicia o shell (reinício em falha, watchdog, motivos em journalctl --user -u neri-shell)."));
            println!("   {}", y.dim(&crate::tf!("Вернуть цикл niri: neri session disable", "Back to niri's loop: neri session disable", "Voltar ao laço do niri: neri session disable")));
            0
        }
        "disable" => {
            let ok = set_flag(false);
            let _ = ctl(&["disable", "neri-session.target"]);
            let d = unit_dir();
            crate::config::rm_file(d.join("neri-shell.service"));
            crate::config::rm_file(d.join("neri-session.target"));
            let _ = ctl(&["daemon-reload"]);
            println!(" {} {}", y.ok("✓"), crate::tf!("Выключено: со следующего входа шелл снова запускает цикл niri.", "Off: from the next login niri's loop starts the shell again.", "Desligado: a partir do próximo login o laço do niri inicia o shell de novo."));
            if ok {
                0
            } else {
                1
            }
        }
        "status" | "" => {
            let set = crate::config::Settings::load();
            let installed = unit_dir().join("neri-shell.service").exists();
            let how = if set.session_units { crate::tf!("systemd (служба neri-shell)", "systemd (the neri-shell service)", "systemd (o serviço neri-shell)") } else { crate::tf!("цикл niri", "niri's loop", "laço do niri") };
            println!("{} {}", y.dim(&crate::tf!("запуск шелла", "shell start", "início do shell")), how);
            println!("{} {}", y.dim(&crate::tf!("описания служб", "unit files", "arquivos de unidade")), if installed { "yes" } else { "no" });
            let exits = std::fs::read_to_string(crate::crashlog::exits_path()).unwrap_or_default();
            let bad = crate::crashlog::recent_exits(&exits, u64::MAX / 2, u64::MAX / 2);
            println!("{} {}", y.dim(&crate::tf!("плохих выходов шелла за всё время", "bad shell exits so far", "saídas ruins do shell até agora")), bad);
            0
        }
        _ => {
            eprintln!("neri session [status | enable | disable]");
            2
        }
    }
}
