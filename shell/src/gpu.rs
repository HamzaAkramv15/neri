// Видеокарты: правда о том, что есть в машине (F6 плана). Сначала шина PCI («есть ли карта»), потом драйвер («привязан ли»), потом
// Vulkan («видит ли её игра»). Игры, которым нужна дискретная карта, молча идут на встроенную, если она выключена прошивкой ноутбука
// (режим Eco у ASUS: /sys/devices/platform/asus-nb-wmi/dgpu_disable = 1) или у неё нет драйвера. Здесь только читаем и объясняем;
// переключать режим без ведома человека нельзя: Eco — это батарея, и выбор его. Всё читается по корню `root`, поэтому проверяется
// на поддельных деревьях sysfs.

// the scan, the verdict, the choice and the variables of a game live in the library `neri-gpu` (the game launcher uses it too); here are the words
pub use neri_gpu::*;

/// (важность, текст) для страницы игр и `neri doctor games`; None — говорить нечего
pub fn message(v: &Verdict, asusctl: bool, chosen: bool) -> Option<(bool, String)> {
    Some(match v {
        Verdict::NoDiscrete => return None,
        Verdict::Ok(_) => return None,
        Verdict::OffByFirmware if chosen => {
            // человек выключил карту ради батареи: это его выбор, не поломка; одной тихой строкой, как вернуть
            let how = if asusctl { "asusctl armoury set dgpu_disable 0" } else { "Hybrid" };
            (false, crate::tf!("Дискретная видеокарта выключена по твоему выбору (батарея): игры идут на встроенной. Включить: {}.", "The dedicated graphics card is off by your choice (battery): games run on the integrated GPU. To turn it on: {}.", "A placa de vídeo dedicada está desligada por sua escolha (bateria): os jogos usam a integrada. Para ligar: {}.", how))
        }
        Verdict::OffByFirmware => {
            let how = if asusctl {
                crate::tf!("Включить: asusctl armoury set dgpu_disable 0 (или режим Hybrid в BIOS) и перезагрузиться; ноутбук будет брать больше энергии.", "To turn it on: asusctl armoury set dgpu_disable 0 (or Hybrid mode in the BIOS) and restart; the laptop will use more power.", "Para ligar: asusctl armoury set dgpu_disable 0 (ou o modo Hybrid na BIOS) e reiniciar; o notebook vai gastar mais energia.")
            } else {
                crate::tf!("Включить можно режимом Hybrid в BIOS или утилитой ноутбука, потом перезагрузиться; ноутбук будет брать больше энергии.", "You can turn it on with Hybrid mode in the BIOS or the laptop's own tool, then restart; the laptop will use more power.", "Você pode ligar com o modo Hybrid na BIOS ou a ferramenta do notebook e reiniciar; o notebook vai gastar mais energia.")
            };
            (true, format!("{} {}", crate::tf!("Дискретная видеокарта выключена прошивкой ноутбука (режим Eco): игры идут на встроенной.", "The dedicated graphics card is switched off by the laptop firmware (Eco mode): games run on the integrated GPU.", "A placa de vídeo dedicada está desligada pelo firmware do notebook (modo Eco): os jogos usam a integrada."), how))
        }
        Verdict::NoDriver(v) => (true, crate::tf!("Видеокарта {} найдена, но драйвер не загружен: игры идут на встроенной (проверь установку драйвера и `dmesg`).", "A {} graphics card was found but its driver is not loaded: games run on the integrated GPU (check the driver install and `dmesg`).", "Uma placa {} foi encontrada, mas o driver não está carregado: os jogos usam a integrada (verifique o driver e o `dmesg`).", v)),
        Verdict::NotInVulkan(v) => (true, crate::tf!("Видеокарта {} с драйвером есть, но в Vulkan её нет: проверь пакеты Vulkan для неё (vulkaninfo --summary).", "A {} graphics card with a driver is there, but Vulkan does not list it: check its Vulkan packages (vulkaninfo --summary).", "Uma placa {} com driver existe, mas o Vulkan não a lista: verifique os pacotes Vulkan (vulkaninfo --summary).", v)),
    })
}

/// (важность, текст) для проблемы с драйвером: всегда тревога, потому что игра на такой карте не запустится
pub fn driver_message(i: &DriverIssue) -> (bool, String) {
    (
        true,
        match i {
            DriverIssue::NvidiaNoModule => crate::tf!(
                "Драйвер NVIDIA установлен, но для запущенного ядра нет модуля nvidia (так бывает после обновления ядра, пока модуль не собран): перезагрузись в прошлое ядро или пересобери модуль (akmods / dkms).",
                "The NVIDIA driver is installed but the running kernel has no nvidia module (this happens after a kernel update until the module is built): boot the previous kernel or rebuild the module (akmods / dkms).",
                "O driver da NVIDIA está instalado, mas o kernel em uso não tem o módulo nvidia (acontece após atualizar o kernel, até o módulo ser compilado): inicie o kernel anterior ou recompile o módulo (akmods / dkms)."
            ),
            DriverIssue::NvidiaNoModeset => crate::tf!(
                "У модуля nvidia_drm выключен modeset: Wayland и игры его требуют. Добавь в параметры ядра nvidia_drm.modeset=1 и перезагрузись.",
                "nvidia_drm is loaded without modeset, which Wayland and games need. Add nvidia_drm.modeset=1 to the kernel parameters and reboot.",
                "O módulo nvidia_drm está sem modeset, que o Wayland e os jogos exigem. Adicione nvidia_drm.modeset=1 aos parâmetros do kernel e reinicie."
            ),
            DriverIssue::NouveauWithProprietary => crate::tf!(
                "Видеокарту NVIDIA держит открытый драйвер nouveau, хотя проприетарный установлен: игры пойдут медленно. Отключи nouveau (blacklist) и перезагрузись.",
                "The NVIDIA card is held by the open nouveau driver although the proprietary one is installed: games will be slow. Blacklist nouveau and reboot.",
                "A placa NVIDIA está com o driver aberto nouveau, embora o proprietário esteja instalado: os jogos ficarão lentos. Coloque o nouveau na lista negra e reinicie."
            ),
            DriverIssue::VersionMismatch { module, userspace } => crate::tf!(
                "Версии драйвера NVIDIA не совпадают: модуль {module}, библиотеки {userspace}. Перезагрузись; если не помогло, переустанови драйвер.",
                "The NVIDIA driver versions differ: module {module}, libraries {userspace}. Reboot; if that does not help, reinstall the driver.",
                "As versões do driver da NVIDIA diferem: módulo {module}, bibliotecas {userspace}. Reinicie; se não resolver, reinstale o driver."
            ),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    /// дерево sysfs: (адрес PCI, vendor, class, драйвер)
    fn tree(devs: &[(&str, &str, &str, Option<&str>)], asus: Option<&str>) -> std::path::PathBuf {
        let d = neri_px::paths::private_tmp("neri-gpu").unwrap();
        let pci = d.join("sys/bus/pci/devices");
        std::fs::create_dir_all(&pci).unwrap();
        for (addr, vendor, class, drv) in devs {
            let p = pci.join(addr);
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join("vendor"), format!("{vendor}\n")).unwrap();
            std::fs::write(p.join("class"), format!("{class}\n")).unwrap();
            if let Some(n) = drv {
                let dr = d.join("sys/bus/pci/drivers").join(n);
                std::fs::create_dir_all(&dr).unwrap();
                symlink(&dr, p.join("driver")).unwrap();
            }
        }
        if let Some(v) = asus {
            let a = d.join("sys/devices/platform/asus-nb-wmi");
            std::fs::create_dir_all(&a).unwrap();
            std::fs::write(a.join("dgpu_disable"), format!("{v}\n")).unwrap();
        }
        d
    }

    const INTEL: (&str, &str, &str, Option<&str>) = ("0000:00:02.0", "0x8086", "0x030000", Some("i915"));

    #[test]
    fn this_laptop_in_eco_mode_is_named_as_such() {
        // как на этой машине: только Intel, прошивка выключила дискретную
        let d = tree(&[INTEL, ("0000:00:1f.3", "0x8086", "0x040300", Some("snd_hda_intel"))], Some("1"));
        let r = scan(&d);
        assert_eq!(r.gpus.len(), 1, "an audio device is not a graphics card");
        assert_eq!(r.asus_dgpu_disabled, Some(true));
        assert_eq!(verdict(&r, None), Verdict::OffByFirmware);
        let (bad, text) = message(&verdict(&r, None), true, false).unwrap();
        assert!(bad, "an off dedicated GPU is a warning");
        assert!(text.contains("dgpu_disable 0"), "the exact command is in the text: {text}");
        let (_, no_tool) = message(&Verdict::OffByFirmware, false, false).unwrap();
        assert!(!no_tool.contains("dgpu_disable"), "without asusctl the command is not offered: {no_tool}");
        // выключено ради батареи по выбору человека: не тревога, одна тихая строка
        let (bad, calm) = message(&Verdict::OffByFirmware, true, true).unwrap();
        assert!(!bad && calm.contains("dgpu_disable 0"), "{calm}");
        assert!(message(&Verdict::NoDriver("nvidia"), true, true).unwrap().0, "a missing driver stays a warning whatever was chosen");
        crate::config::rm_dir(&d);
    }

    #[test]
    fn a_working_dedicated_card_is_fine_and_a_driverless_one_is_not() {
        let nv = ("0000:01:00.0", "0x10de", "0x030200", Some("nvidia"));
        let d = tree(&[INTEL, nv], Some("0"));
        let r = scan(&d);
        assert_eq!(r.asus_dgpu_disabled, Some(false));
        assert_eq!(verdict(&r, None), Verdict::Ok("nvidia"));
        assert_eq!(verdict(&r, Some(&["Intel(R) Graphics (RPL-P)".to_string(), "NVIDIA GeForce RTX 4060".to_string()])), Verdict::Ok("nvidia"));
        assert_eq!(verdict(&r, Some(&["Intel(R) Graphics (RPL-P)".to_string(), "llvmpipe".to_string()])), Verdict::NotInVulkan("nvidia"));
        assert!(message(&verdict(&r, None), true, false).is_none(), "nothing to say when it works");
        let d2 = tree(&[INTEL, ("0000:01:00.0", "0x10de", "0x030200", None)], None);
        assert_eq!(verdict(&scan(&d2), None), Verdict::NoDriver("nvidia"));
        crate::config::rm_dir(&d);
        crate::config::rm_dir(&d2);
    }

    #[test]
    fn one_card_machines_and_odd_files_do_not_alarm() {
        let d = tree(&[INTEL], None);
        assert_eq!(verdict(&scan(&d), None), Verdict::NoDiscrete);
        assert!(message(&Verdict::NoDiscrete, false, false).is_none());
        // две карты AMD (встроенная и дискретная) — дискретная есть; пустое дерево — не падаем
        let amd = tree(&[("0000:00:08.1", "0x1002", "0x030000", Some("amdgpu")), ("0000:03:00.0", "0x1002", "0x030000", Some("amdgpu"))], None);
        assert_eq!(verdict(&scan(&amd), None), Verdict::Ok("amd"));
        let empty = neri_px::paths::private_tmp("neri-gpu-empty").unwrap();
        assert_eq!(scan(&empty), Report::default());
        assert_eq!(verdict(&Report::default(), None), Verdict::NoDiscrete);
        for p in [d, amd, empty] {
            crate::config::rm_dir(p);
        }
    }

    #[test]
    fn vulkaninfo_names_are_read() {
        let s = "Devices:\n========\nGPU0:\n\tapiVersion         = 1.4.354\n\tdeviceName         = Intel(R) Graphics (RPL-P)\nGPU1:\n\tdeviceName         = llvmpipe (LLVM 23.1.5, 256 bits)\n";
        assert_eq!(vulkan_devices(s), vec!["Intel(R) Graphics (RPL-P)", "llvmpipe (LLVM 23.1.5, 256 bits)"]);
        assert!(vulkan_devices("nothing").is_empty());
    }
}
