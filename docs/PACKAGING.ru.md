# Сборка пакетов

[English](PACKAGING.md) · Русский

Заметки для пользователей Nix и сборщиков пакетов дистрибутивов: готовые бинарники и пакеты из них, flake, где Neri ищет системные файлы и как отдать обновления пакетному менеджеру.

## Готовые бинарники

В каждом выпуске есть `neri-X.Y.Z-x86_64-linux.tar.gz`: шелл и модули, собранные под старую glibc, поэтому они запускаются на любой системе x86_64 с glibc 2.34 или новее, какой бы дистрибутив ни стоял. Рядом лежат `.deb` на каждую программу и `SHA256SUMS`, подписанный ключом выпуска (`SHA256SUMS.sig`, пространство имён `nemo-release`, ключи в `keys/allowed_signers`). Установщик берёт их сам; делает их `tools/dist.sh` (без контейнера — под пакеты Debian 12, распакованные в `~/.cache/neri/sysroot`; в контейнере Debian 12 — с `--no-sysroot`).

Внутри архива `stage.sh` раскладывает программы туда, где их ждёт пакет:

```sh
./stage.sh --prefix /usr --destdir "$pkgdir" --managed --only neri-shell
```

`--only` берёт одну программу (`neri-shell`, с ним его службы neri-agents, `neri-files` `neri-view` `neri-calc` `neri-play` `neri-shot` `neri-greet`), без него — все; `--managed` оставляет метку `share/neri/package-managed`, которая выключает обновления в этих же бинарниках. Службы `org.freedesktop.FileManager1` в пакете нет: в большинстве систем ею владеет Nautilus, а «показать в папке» для всех программ — личный выбор каждого (`neri-files install` спросит и положит её в домашнюю папку).

| Система | Файл |
|---|---|
| Arch | `packaging/arch/PKGBUILD`, по пакету на программу |
| Debian, Ubuntu | файлы `.deb` из выпуска, `tools/dist.sh --deb` |
| Fedora, openSUSE | `packaging/fedora/neri.spec` |
| Gentoo | `packaging/gentoo/neri-bin-*.ebuild`, флаг USE на модуль |

В Ubuntu 26.04 нет пакета niri: `install.sh` соберёт его сам, а для `.deb` niri нужен откуда-то ещё. Пакет ставит ещё `/etc/xdg/autostart/neri-shell.desktop`. Он запускает шелл (`neri-shell autostart`) при первом входе, когда конфиг niri его ещё не запускает; первая настройка открывается сама, и её шаг niri подключает Neri одной строкой include. После этого шелл запускает конфиг, а запись автозапуска ничего не делает. Без systemd niri записи автозапуска не выполняет: то же сделает `neri niri connect`, один раз из терминала.

## Nix

Во flake есть пакет (шелл с его службами neri-agents, neri-files, neri-view, neri-play, neri-shot и экран входа neri-greet; модули — входы flake в версиях из `modules.lock`), модуль NixOS и модуль Home Manager. Модуль NixOS — системная половина `install.sh`: niri, службы, с которыми говорит шелл, порталы с диалогом файлов и выбором показа экрана от Neri, шрифты, команды, которые запускает шелл, и экран входа. Модуль Home Manager — домашняя половина: конфиг niri, настройки шелла, kitty, fontconfig и программы по умолчанию.

```nix
{
  inputs.neri.url = "github:HamzaAkramv15/neri";
  inputs.neri.inputs.nixpkgs.follows = "nixpkgs";

  # NixOS
  imports = [ neri.nixosModules.default ];
  programs.neri.enable = true;
  programs.neri.loginScreen.user = "alice"; # чей шелл задаёт вид экрана входа

  # Home Manager
  imports = [ neri.homeManagerModules.default ];
  programs.neri.enable = true;
  programs.neri.settings = { palette = "sakura"; lang = "en"; };
}
```

Параметры NixOS:

| Параметр | По умолчанию | Что |
|---|---|---|
| `programs.neri.enable` | `false` | niri, NetworkManager, BlueZ, udisks, gvfs, polkit, профили питания, связка ключей, порталы, шрифты и команды шелла |
| `programs.neri.loginScreen.enable` | `true` | greetd запускает neri-greet внутри niri; выключенный оставляет другой менеджер входа |
| `programs.neri.loginScreen.user` | `null` | пользователь, чей шелл пишет вид экрана входа (палитра, обои, язык, экраны, раскладки) |
| `programs.neri.apps` | `true` | kitty, fastfetch, pavucontrol, btop, миниатюры видео, bsdtar |
| `programs.neri.tools` | `true` | ночной свет, текст и QR-коды со скриншотов |
| `programs.neri.appTheme` | `true` | qt6ct и adw-gtk3 для программ Qt и GTK в палитре |

Параметры Home Manager: `settings` (ключи `~/.config/neri/shell.json`, сливаются при каждой активации: эти главнее, остальное из панели настроек остаётся), `niriConfig` (подключает neri к `config.kdl` niri одной строкой include, `neri niri connect`; конфиг-ссылку в Nix store не трогает, в него строку `include optional=true "~/.config/neri/niri/neri.kdl"` добавляешь сам), `kitty`, `defaultApplications`, `extraPackages`.

Шелл сам пишет свои файлы во время работы (настройки, клавиши, экраны, порталы), поэтому модули кладут их один раз и оставляют доступными для записи. neri-niri, исправленный niri в своём репозитории, пакетом не собирается: пакетный niri — тот же стол без разрывов в играх, главного потока реального времени и правил слоёв для шторки трансляций. `nix flake check` собирает пакет и вычисляет модуль NixOS; CI запускает его при каждом пуше. Модули начинались с работы TheCodedKid в #1.

## Пакеты для дистрибутивов и те же байты из того же дерева

`tools/dist.sh --deb --rpm --arch` собирает рядом с архивом по пакету на программу в каждом формате: `.deb` (руками, `ar` + `tar`), `.rpm` (`rpmbuild` по разложенным файлам) и Arch `.pkg.tar.zst` (`tar` + `.PKGINFO`, `makepkg` не нужен). `SHA256SUMS` перечисляет их все, а `SHA256SUMS.sig` подписывает этот список (ssh-подпись, пространство `nemo-release`, проверяется по `keys/allowed_signers`); установщик отказывается от архива, который не совпал (проверено: один испорченный байт → «ничего не установлено»). Проверено здесь: `.rpm` ставится, проходит `rpm -V` и чисто удаляется на Fedora 45; пакет Arch ставится и проходит `pacman -Qk` в контейнере Arch.

**Куда что уходит** (нужен аккаунт владельца, поэтому подготовлено, но не отправлено): рецепт Arch `packaging/arch/PKGBUILD` (суммы обновляет `tools/release.sh`) уходит в репозитории AUR `neri-shell-bin`, … (`ssh://aur@aur.archlinux.org/ИМЯ.git`); `packaging/fedora/neri.spec` собирается на COPR из архива выпуска (`copr-cli build ИМЯ neri.spec`); `packaging/gentoo/` — ebuild для оверлея с `Manifest`.

**Воспроизводимая сборка.** Бинарники выпуска делает `tools/dist.sh` против старого glibc, со временем всех файлов архивов по коммиту выпуска (`SOURCE_DATE_EPOCH`). Проверено 2026-12-09: один и тот же коммит, собранный дважды из двух разных папок, даёт побайтно одинаковые `neri-shell`, `neri-agents` и `neri-updates`. Повторить может любой: `git archive main | tar -x -C A`, то же в `B`, в каждой `cargo build --release --locked` со своим `CARGO_TARGET_DIR`, `sha256sum` обоих.

## Системные файлы

Шелл находит помощника polkit и бэкенд MTP из gvfs без жёстких путей FHS. На NixOS помощник polkit — setuid-обёртка `/run/wrappers/bin/polkit-agent-helper-1`, она идёт первой: копия помощника из `PATH` без бита setuid пароль не проверит. gvfs находится через `XDG_DATA_DIRS`. Старые пути в `/usr` остаются запасными.

Экран входа: greetd запускает `libexec/neri/greet-session` от своего пользователя greeter (установщик кладёт его в `/usr/local/lib/neri`). Он находит `bin/neri-greet` от своей папки (`NERI_GREET` задаёт другой), niri — в `PATH`, сеансы — в папках `wayland-sessions` из `XDG_DATA_DIRS`, а neri-greet находит свои шрифты в `share/neri-greet/fonts` рядом со своим бинарником (`NERI_GREET_FONTS`). Нужны три папки: `/var/lib/neri-greet/look` пользователя, чей шелл выкладывает вид, `/var/lib/neri-greet/state` (0700) и `/var/lib/neri-greet/log` пользователя greeter.

## Обновления через пакетный менеджер

Готовые бинарники: `--managed` у `stage.sh` (см. выше). Из исходников: соберите с признаком Cargo `package-managed` (flake так и делает):

```sh
cargo build --release --locked --workspace --features neri-shell/package-managed --manifest-path shell/Cargo.toml
```

Такая сборка не проверяет обновления по расписанию, вкладка обновлений показывает заметку вместо кнопок, а `neri update` (с любой подкомандой) пишет «Обновлениями управляет пакетный менеджер.» и выходит с 1. Обновление, переход на выпуск и откат отказываются раньше, чем тронут клон исходников или установленные бинари. Обновляйте и откатывайте пакетным менеджером. Сборка без признака сохраняет обновления.

Страница модулей в первой настройке тогда только показывает, что стоит. Не запускайте `install.sh` поверх установки, которой владеет пакетный менеджер.
