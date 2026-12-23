# Our modules, each one only when chosen (their files come from the module's own repository): neri-files (folders, the file dialog of every app through the
# portal, «show in folder»), neri-view (pictures), neri-play (video and music). Their .desktop files
# and the defaults for their MIME types; unchecked over an earlier install, an app goes again with
# its defaults (mimeapps.list keeps every other entry), neri-files with its portal and D-Bus files.
# The binaries themselves come from build.sh.
# shellcheck shell=bash

plan_apps() {
  if on shot; then :
  elif may_drop && app_here neri-shot; then add "$(t "скриншоты: убрать neri-shot (не выбран)" "screenshots: remove neri-shot (not chosen)" "capturas: remover o neri-shot (não escolhido)")" drop_app neri-shot; fi
  # the services (neri-agents) are part of the shell: their portal and D-Bus files go with it
  on core && add "$(t "службы шелла: пароли, показ экрана, флешки" "the shell's services: passwords, screen sharing, drives" "serviços do shell: senhas, compartilhar a tela, pendrives")" do_agents
  if on files; then add "$(t "файлы: neri-files и диалог выбора файлов" "files: neri-files and the file dialog" "arquivos: neri-files e diálogo de arquivos")" do_files
  elif may_drop && app_here neri-files; then add "$(t "файлы: убрать neri-files (не выбран)" "files: remove neri-files (not chosen)" "arquivos: remover o neri-files (não escolhido)")" drop_files; fi
  if on view; then add "$(t "картинки: neri-view" "images: neri-view" "imagens: neri-view")" do_view
  elif may_drop && app_here neri-view; then add "$(t "картинки: убрать neri-view (не выбран)" "images: remove neri-view (not chosen)" "imagens: remover o neri-view (não escolhido)")" drop_app neri-view; fi
  if on calc; then add "$(t "калькулятор: neri-calc" "calculator: neri-calc" "calculadora: neri-calc")" do_calc
  elif may_drop && app_here neri-calc; then add "$(t "калькулятор: убрать neri-calc (не выбран)" "calculator: remove neri-calc (not chosen)" "calculadora: remover o neri-calc (não escolhido)")" drop_app neri-calc; fi
  if on play; then add "$(t "плеер: neri-play" "player: neri-play" "player: neri-play")" do_play
  elif may_drop && app_here neri-play; then add "$(t "плеер: убрать neri-play (не выбран)" "player: remove neri-play (not chosen)" "player: remover o neri-play (não escolhido)")" drop_app neri-play; fi
  # K-33: the system monitor is a component of its own (it was never installed by the installer: nobody could find it)
  if on monitor; then add "$(t "монитор системы: neri-monitor" "system monitor: neri-monitor" "monitor do sistema: neri-monitor")" do_monitor
  elif may_drop && app_here neri-monitor; then add "$(t "монитор системы: убрать neri-monitor (не выбран)" "system monitor: remove neri-monitor (not chosen)" "monitor do sistema: remover o neri-monitor (não escolhido)")" drop_app neri-monitor; fi
  return 0
}
# the monitor's launcher entry (the program itself comes from build.sh); its launcher name is the one the module ships
do_monitor() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}" src
  src="$(m_src neri-monitor)" || return 1
  install -Dm644 "$src/packaging/neri-monitor.desktop" "$data/applications/neri-monitor.desktop" || return 1
  command -v update-desktop-database >/dev/null && update-desktop-database "$data/applications" >/dev/null 2>&1
  return 0
}
# unticked modules go only when someone chose: a base install over an old one removes nothing
may_drop() { ((UPDATE || FULL || APPLY)); }
app_here() { [[ -e $BIN/$1 || -e ${XDG_DATA_HOME:-$HOME/.local/share}/applications/$1.desktop ]]; }
# the .desktop file and the default for its MimeType list
app_desktop() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}"
  # на чистой системе ~/.config ещё нет, а xdg-mime его не создаёт
  mkdir -p "$CFG" "$data/applications"
  local src
  src="$(m_src "$1")" || return 1
  install -Dm644 "$src/config/$1.desktop" "$data/applications/$1.desktop" || return 1
  command -v xdg-mime >/dev/null || return 0
  # an app with no MimeType (the calculator) is a launcher entry only: no default to set
  local types
  types="$(sed -n 's/^MimeType=//p' "$src/config/$1.desktop" | tr ';' ' ')"
  [[ -n $types ]] || return 0
  # shellcheck disable=SC2086 # one argument per MIME type
  xdg-mime default "$1.desktop" $types
}
# pictures open in neri-view, video and music in neri-play
do_view() { app_desktop neri-view; }
do_play() { app_desktop neri-play; }
do_calc() { app_desktop neri-calc; }
# an app that is no longer chosen: its binary, .desktop and the defaults pointing at it
drop_app() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}"
  rm -f -- "$BIN/$1" "$data/applications/$1.desktop" "$data/icons/hicolor/scalable/apps/$1.svg"
  mime_forget "$1.desktop"
}
# mimeapps.list without the given .desktop (xdg-mime default wrote it); other entries stay as they are
mime_forget() {
  local f="$CFG/mimeapps.list" tmp
  [[ -f $f ]] || return 0
  tmp="$f.neri-new"
  awk -v app="$1" '
    /^\[/ || /^#/ || index($0, "=") == 0 { print; next }
    {
      eq = index($0, "=")
      n = split(substr($0, eq + 1), a, ";")
      out = ""; hit = 0
      for (i = 1; i <= n; i++) {
        if (a[i] == app) hit = 1
        else if (a[i] != "") out = out a[i] ";"
      }
      if (!hit) { print; next }
      if (out != "") print substr($0, 1, eq) out
    }
  ' "$f" >"$tmp" && { cmp -s "$tmp" "$f" && rm -f -- "$tmp" || mv -f -- "$tmp" "$f"; }
}

# niri-portals.conf follows what is installed: file dialogs from neri-files, the screen-share picker from
# neri-agents; a file of your own (no «# neri:» line; «# nemo:» and «# yami:» are ours from before the renames) stays yours. The portal frontend reads it only at
# its start, so a change restarts it
portal_sync() {
  local pc="$CFG/xdg-desktop-portal/niri-portals.conf" before=""
  [[ -f $pc ]] && before="$(cat "$pc")"
  if [[ ! -x $BIN/neri-files && ! -x $BIN/neri-agents ]]; then
    head -1 "$pc" 2>/dev/null | grep -q '^# \(neri\|nemo\|yami\):' && rm -f -- "$pc"
  else
    "$BIN/neri-shell" config portals
  fi
  [[ "$before" == "$(cat "$pc" 2>/dev/null)" ]] && return 0
  if ((SYSTEMD)) && systemctl --user is-active -q xdg-desktop-portal 2>/dev/null; then
    busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus ReloadConfig >/dev/null 2>&1
    systemctl --user restart xdg-desktop-portal
  fi
  return 0
}

# ── services: the screen-share portal backend and the agent process ─────────
do_agents() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}" src="$ROOT/shell/agents"
  install -Dm644 "$src/config/neri-agents.portal" "$data/xdg-desktop-portal/portals/neri-agents.portal" || return 1
  mkdir -p "$data/dbus-1/services"
  sed "s|@BIN@|$BIN/neri-agents|" "$src/config/org.freedesktop.impl.portal.desktop.neriagents.service" \
    >"$data/dbus-1/services/org.freedesktop.impl.portal.desktop.neriagents.service"
  # работающая служба переходит на новый бинарь, как только свободна, остановленная запускается
  ((RUNNING_NIRI)) && "$BIN/neri-agents" --reload </dev/null >/dev/null 2>&1
  portal_sync
}
# ── files: neri-files as the folder handler, the portal file dialog ─────────
do_files() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}" src
  src="$(m_src neri-files)" || return 1
  app_desktop neri-files || return 1
  # xdg-desktop-portal: FileChooser → neri-files (browsers, Telegram, GTK/KDE apps)
  install -Dm644 "$src/config/neri.portal" "$data/xdg-desktop-portal/portals/neri.portal"
  mkdir -p "$data/dbus-1/services"
  sed "s|@BIN@|$BIN/neri-files|" "$src/config/org.freedesktop.impl.portal.desktop.neri.service" \
    >"$data/dbus-1/services/org.freedesktop.impl.portal.desktop.neri.service"
  # «показать в папке» из браузеров и прочих: org.freedesktop.FileManager1
  sed "s|@BIN@|$BIN/neri-files|" "$src/config/org.freedesktop.FileManager1.service" \
    >"$data/dbus-1/services/org.freedesktop.FileManager1.service"
  # Firefox and its forks pick the portal dialog only with this pref
  # profiles from profiles.ini too (they may live outside the browser folder)
  local prof
  while IFS= read -r prof; do
    [[ -f $prof/prefs.js ]] || continue
    grep -qs 'use-xdg-desktop-portal.file-picker' "$prof/user.js" ||
      printf '// neri: file dialogs through the portal (neri-files)\nuser_pref("widget.use-xdg-desktop-portal.file-picker", 1);\n' >>"$prof/user.js"
  done < <("$BIN/neri-shell" recolor --profiles 2>/dev/null)
  # the backend left from the previous build moves to the new binary as soon as no screencast or
  # file dialog is open (a running stream is not cut), and is started when it is not running:
  # xdg-desktop-portal takes ScreenCast's source types from the live backend, without it OBS and
  # browsers see nothing to capture. Only in a niri session or over a running backend: installed
  # from another desktop, it would take «show in folder» (FileManager1) there until logout
  if ((RUNNING_NIRI)) || pgrep -f '^[^ ]*neri-files --portal$' >/dev/null; then
    "$BIN/neri-files" --portal-reload </dev/null >/dev/null 2>&1
  fi
  portal_sync
}
# neri-files unchecked: the backend stops, the portal and D-Bus files go (dialogs fall back to GTK)
drop_files() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}"
  pkill -f "^$BIN/neri-files --portal" 2>/dev/null
  drop_app neri-files
  rm -f -- "$data/xdg-desktop-portal/portals/neri.portal" "$data/dbus-1/services/org.freedesktop.impl.portal.desktop.neri.service" \
    "$data/dbus-1/services/org.freedesktop.FileManager1.service"
  portal_sync
}
