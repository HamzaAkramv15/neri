#!/usr/bin/env bash
# K-31: put the Ctrl+C-proof login session on this machine. Run it yourself: it asks for your sudo password.
#
# Why: a Ctrl+C that reaches the login terminal (tty1) ends `niri-session`'s waiting `systemctl --wait`, the session closes and you are
# logged out. Neri has a wrapper for that (neri-session: ignores SIGINT/SIGQUIT, stops niri cleanly on HUP/TERM; tested with stubs) and a
# greeter that starts the session through it, but the system half of the installer needs root, so on this machine the old greeter (3.4.2,
# no wrapper) and no wrapper file were still installed after every update.
#
# What it does (the smallest change, nothing else of the login screen is touched):
#   1. copies the installed greeter binary and greet-session to /var/lib/neri-greet/backup-DATE/
#   2. installs the new greeter binary (3.4.3 build that the update made) to /usr/local/bin/neri-greet, atomically, with its SELinux label
#   3. installs the wrapper to /usr/local/lib/neri/neri-session
# Put it back:  sudo install -m755 /var/lib/neri-greet/backup-DATE/neri-greet.old /usr/local/bin/neri-greet && sudo restorecon /usr/local/bin/neri-greet
# (the wrapper alone does nothing without the new greeter; the greeter falls back to the text login by itself if it cannot start).
# Takes effect at the next login (log out and in, or reboot); the running session is not touched.
set -euo pipefail
NEW="${1:-$HOME/.cache/neri/target/release/neri-greet}"
WRAP="${2:-$HOME/.local/share/neri/modules/neri-greet/neri-session}"
[[ -x $NEW ]] || { echo "no built greeter at $NEW (run ./install.sh --update first)" >&2; exit 1; }
[[ -f $WRAP ]] || { echo "no wrapper at $WRAP" >&2; exit 1; }
sh -n "$WRAP" || { echo "the wrapper does not parse" >&2; exit 1; }
"$NEW" --version >/dev/null || { echo "the new greeter does not run" >&2; exit 1; }
(($(strings "$NEW" | grep -c neri-session) > 0)) || { echo "the new greeter does not know the wrapper" >&2; exit 1; }
B="/var/lib/neri-greet/backup-$(date +%Y%m%d-%H%M%S)"
sudo mkdir -p "$B"
sudo cp -p /usr/local/bin/neri-greet "$B/neri-greet.old"
sudo cp -p /usr/local/lib/neri/greet-session "$B/greet-session"
echo "backup: $B"
sudo install -Dm755 "$NEW" /usr/local/bin/.neri-greet.new
sudo mv -f /usr/local/bin/.neri-greet.new /usr/local/bin/neri-greet
sudo install -Dm755 "$WRAP" /usr/local/lib/neri/neri-session
command -v restorecon >/dev/null && sudo restorecon /usr/local/bin/neri-greet /usr/local/lib/neri/neri-session || true
echo "installed: $(/usr/local/bin/neri-greet --version); wrapper: $(ls -l /usr/local/lib/neri/neri-session | awk '{print $1, $5}')"
echo "log out and in once to use it; to undo: sudo install -m755 $B/neri-greet.old /usr/local/bin/neri-greet && sudo restorecon /usr/local/bin/neri-greet"
