# ./install.sh --uninstall. The shell, its apps and files go, backups come
# back, the login screen goes (login.sh), the settings file stays.
# shellcheck shell=bash

uninstall() {
  printf '\e[H\e[J'
  banner 1
  say "$(t "удаляю NERI" "removing NERI" "removendo NERI")"
  ((DRY)) && { note "--dry-run"; return; }
  if ((!YES)); then
    printf '  %s%s%s %s[%s]%s ' "$T" "$(t "Удалить neri с этой машины? Из конфига niri уйдёт только строка neri, настройки останутся в ~/.config/neri." "Remove neri from this machine? Only neri's line leaves the niri config, the settings stay in ~/.config/neri." "Remover o neri desta máquina? Só a linha do neri sai da configuração do niri; as configurações ficam em ~/.config/neri.")" "$R" "$F" "$(t "y — да, enter — нет" "y yes, enter no" "y sim, enter não")" "$R"
    local a
    read -r a || a=n
    [[ $a =~ ^[yYдД] ]] || bye
  fi
  # первым: скрипт экрана входа лежит в том, что удаляется ниже
  uninstall_login
  # строки Neri из конфига niri (всё остальное в нём — твоё и остаётся), пока бинарь ещё есть
  [[ -x $BIN/neri-shell ]] && "$BIN/neri-shell" niri disconnect
  pgrep -x neri-shell >/dev/null && "$BIN/neri-shell" msg quit 2>/dev/null
  [[ -x $HOME/.local/lib/neri-niri/neri-niri.sh ]] && "$HOME/.local/lib/neri-niri/neri-niri.sh" off
  rm -rf "$HOME/.local/lib/neri-niri" "$HOME/.local/lib/neri"
  rm -f "$BIN/neri-shell" "$BIN/neri" "$STATE/install.json" "$STATE/no-monocraft" "$STATE/update.json" "$STATE/update-keys" "$CFG/environment.d/60-neri-path.conf" "$CFG/systemd/user/niri.service.d/60-neri-path.conf" "$CFG/fontconfig/conf.d/50-neri-pixel.conf" \
    "$CFG/systemd/user/niri.service.d/65-neri-session-watch.conf" "$CFG/systemd/user/niri.service.d/66-neri-no-restart-on-update.conf" "$CFG/systemd/user/neri-session-watch.service" "$BIN/neri-session-watch" \
    "$CFG"/niri/neri-{local,binds,fx,colors,cursor}.kdl "$CFG/niri/.neri"
  local data="${XDG_DATA_HOME:-$HOME/.local/share}"
  pkill -f "$BIN/neri-files --portal" 2>/dev/null
  pkill -x neri-agents 2>/dev/null
  rm -f "$BIN/neri-fedora-update" "$BIN/neri-setup" "$BIN/neri-shot" "$BIN/neri-monitor" "$BIN/neri-monitor-px" "$data/applications/neri-monitor.desktop" "$BIN/neri-agents" "$BIN/neri-game" "$BIN/neri-updates" "$data/xdg-desktop-portal/portals/neri-agents.portal" "$data/dbus-1/services/org.freedesktop.impl.portal.desktop.neriagents.service" "$STATE/first-run" "$STATE/source"
  # ~/.config/neri: its niri part goes, the settings (*.json), themes, templates and scripts stay
  rm -rf "$HOME/.local/share/neri/modules" "$CFG/neri/niri"
  rm -f "$BIN/neri-files" "$BIN/neri-view" "$BIN/neri-calc" "$BIN/neri-play" "$data/applications/neri-files.desktop" "$data/applications/neri-view.desktop" "$data/applications/neri-calc.desktop" "$data/applications/neri-play.desktop" "$data/xdg-desktop-portal/portals/neri.portal" \
    "$data/dbus-1/services/org.freedesktop.impl.portal.desktop.neri.service" "$data/dbus-1/services/org.freedesktop.FileManager1.service" \
    "$CFG/xdg-desktop-portal/niri-portals.conf" "$CFG/btop/themes/neri.theme"
  # the apps' own icons recolor drew in the palette
  rm -f "$data/icons/hicolor/scalable/apps/neri-files.svg" "$data/icons/hicolor/scalable/apps/neri-view.svg" "$data/icons/hicolor/scalable/apps/neri-calc.svg" "$data/icons/hicolor/scalable/apps/neri-play.svg"
  # pixel cursors: neri-<accent>, and neri-<accent>-l for the light theme
  find "$data/icons" -maxdepth 1 -type d -regextype posix-extended -regex '.*/neri-[0-9a-f]{6}(-l)?' -exec rm -rf {} + 2>/dev/null
  # the MangoHud config recolor wrote (one without its mark is the user's own)
  head -1 "$CFG/MangoHud/MangoHud.conf" 2>/dev/null | grep -qE '^# neri: written by (tools/theme.py|neri recolor)' && rm -f "$CFG/MangoHud/MangoHud.conf"
  rm -rf "$HOME/.local/share/fonts/neri" "$HOME/.local/share/neri" "$HOME/.local/share/icons/Neri" "$CFG/qt6ct/qss/neri"
  # the one file 2.7 could put outside the home folder for NVIDIA
  # (only where root is allowed: --no-sudo must never reach for a password)
  { { ((SUDO)) && [[ -n $SU ]]; } || ((EUID == 0)); } && [[ -e /etc/nvidia/nvidia-application-profiles-rc.d/50-niri-vram.json ]] && $SU rm -f /etc/nvidia/nvidia-application-profiles-rc.d/50-niri-vram.json
  rm -f "$STATE/wallpaper.png" "$STATE/counted" "$STATE/niri-off" "$CACHE/missing-packages" "$STATE/packages-needed" "$STATE/components-known" "$STATE/settings-newer.json" "$STATE/theme.py" "$STATE/restyle.json" "$STATE/templates.json"
  rm -rf -- "$STATE/built" "$STATE/snapshots"
  mime_forget neri-files.desktop
  mime_forget neri-view.desktop
  mime_forget neri-calc.desktop
  mime_forget neri-play.desktop
  # the build cache (gigabytes); neri-niri sources only without patch work in them
  rm -rf -- "$CACHE/target" "$CACHE/sddm-neri" "$CACHE/neri-cursor" "$CACHE/update.log" "$CACHE/update.lock"
  local src="${NERI_NIRI_SRC:-$CACHE/niri-src}"
  if niri_src_plain "$src"; then
    rm -rf -- "$src"
  elif [[ -d $src ]]; then
    note "$(t "в {} твоя работа над патчами — оставил" "your patch work is in {}: kept" "seus patches estão em {}: preservados" "$src")"
  fi
  rm -f "$CFG/qt6ct/qss/neri.qss" "$CFG/qt6ct/colors/neri.conf"
  # GTK: our neri.css and its import line; a gtk.css neri wrote whole before 3.0 goes too
  local g
  for g in "$CFG/gtk-3.0" "$CFG/gtk-4.0"; do
    rm -f "$g/neri.css"
    [[ -f $g/gtk.css ]] || continue
    if head -1 "$g/gtk.css" | grep -q '^/\* NERI'; then rm -f "$g/gtk.css"
    else sed -i '/^@import url("neri.css");$/d; /^\/\* neri: its colours live in neri.css/d' "$g/gtk.css"; fi
  done
  fc-cache -f >/dev/null 2>&1
  if [[ -f "$CFG/kitty/kitty.conf" ]]; then
    sed -i '/^# NERI/d; /^include neri.conf$/d' "$CFG/kitty/kitty.conf"
    rm -f "$CFG/kitty/neri.conf"
  fi
  # neri before 3.0 replaced the whole niri folder and kept the old one next to it
  local b
  b="$(ls -d "$CFG"/niri.bak-* 2>/dev/null | sort | tail -n1)"
  # (only while config.kdl is still neri's, the old one or its starting one: not a config you made since)
  if [[ -n $b ]] && grep -qE '"neri-binds.kdl"|^// niri.s config: yours. Neri adds itself' "$CFG/niri/config.kdl" 2>/dev/null; then
    mv "$CFG/niri" "$CFG/niri.neri-$STAMP" && mv "$b" "$CFG/niri"
    say "$(t "niri: вернул" "niri: restored" "niri: restaurado") $b"
  fi
  # the starting config the installer wrote when there was none (only the header comment and nothing of yours): without a backup to restore, it goes
  if [[ -z $b ]] && [[ -f $CFG/niri/config.kdl ]] && grep -q "^// niri's config: yours. neri adds itself" "$CFG/niri/config.kdl" && ! grep -qvE '^[[:space:]]*(//.*)?$' "$CFG/niri/config.kdl"; then
    rm -f "$CFG/niri/config.kdl"
  fi
  # directories that only Neri made and that are empty now (rmdir takes nothing that has a file in it)
  rmdir "$CFG/niri" "$CFG/environment.d" "$CFG/systemd/user/niri.service.d" "$HOME/.local/share/icons/hicolor/scalable/apps" "$HOME/.local/share/icons/hicolor/scalable" "$HOME/.local/share/icons/hicolor" "$HOME/.local/share/fonts" 2>/dev/null
  # the copies of the other programs' files that we kept (before the rename they ended in .bak-yami)
  while IFS= read -r b; do mv -f "$b" "${b%.bak-neri}"; done < <(find "$CFG" -maxdepth 3 -name '*.bak-neri' 2>/dev/null)
  while IFS= read -r b; do mv -f "$b" "${b%.bak-yami}"; done < <(find "$CFG" -maxdepth 3 -name '*.bak-yami' 2>/dev/null)
  say "$(t "готово. настройки шелла остались в" "done. shell settings are kept in" "concluído. as configurações do shell ficam em") $CFG/neri"
  exit 0
}
