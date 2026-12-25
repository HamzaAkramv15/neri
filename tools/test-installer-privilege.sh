#!/usr/bin/env bash
# The installer's privilege flow, checked with --dry-run and with root.sh's functions sourced on their own: no sudo is run, nothing is
# installed, and the installer is never started without --dry-run. A throwaway HOME.
#   1. the dry-run plan marks the steps that would ask for the administrator password, and only those
#   2. SUDO_ASKPASS (the setup wizard's password helper) is not handed to the programs the installer starts
#   3. a package-managed Neri is not shadowed without --force (the function, and that install.sh asks it before creating anything)
# Usage: tools/test-installer-privilege.sh   (exit 0: all passed)
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
fail=0
ok() { printf '\e[32m✓ %s\e[0m\n' "$1"; }
bad() { printf '\e[31m✗ %s\e[0m\n' "$1"; fail=1; }
H="$TMP/home"
mkdir -p "$H"
env_clean=(HOME="$H" NIRI_SOCKET='' XDG_CONFIG_HOME='' XDG_CACHE_HOME='' XDG_STATE_HOME='' XDG_DATA_HOME='')

# 1. the plan
env "${env_clean[@]}" timeout 120 "$ROOT/install.sh" --yes --dry-run --no-anim --lang en >"$TMP/plan.txt" 2>&1
line_of() { grep -E "$1" "$TMP/plan.txt"; }
pk="$(line_of 'system packages')" sh="$(line_of 'shell: build from source')" rec="$(line_of 'install record')"
if [[ $pk == *"[sudo]"* ]]; then ok "the plan marks the package step [sudo]"; else bad "the package step is not marked [sudo]"; fi
if [[ $sh == *"[sudo]"* ]]; then bad "the unprivileged shell build is marked [sudo]"; else ok "the shell build is not marked"; fi
if [[ $rec == *"[sudo]"* ]]; then bad "the install record is marked [sudo]"; else ok "the install record is not marked"; fi
# only its own log folder (.cache) may appear: no program, config or service
if [[ -z "$(find "$H" -mindepth 1 -maxdepth 1 ! -name .cache)" ]]; then ok "the dry run installed nothing in HOME"; else bad "the dry run created files in HOME: $(ls -A "$H")"; fi

# 2. the askpass stays inside the installer's own sudo call
mkdir -p "$TMP/fake"
cat >"$TMP/fake/uname" <<FAKE
#!/bin/sh
printf '%s\n' "askpass=\${SUDO_ASKPASS:-none}" >>"$TMP/children.log"
exec /usr/bin/uname "\$@"
FAKE
chmod +x "$TMP/fake/uname"
env "${env_clean[@]}" SUDO_ASKPASS=/secret/askpass PATH="$TMP/fake:$PATH" timeout 120 "$ROOT/install.sh" --yes --dry-run --no-anim --lang en >/dev/null 2>&1
if [[ ! -s $TMP/children.log ]]; then
  bad "no child program ran, the askpass check proved nothing"
elif grep -qv '^askpass=none$' "$TMP/children.log"; then
  bad "a program the installer starts received SUDO_ASKPASS"
else
  ok "programs the installer starts do not receive SUDO_ASKPASS ($(wc -l <"$TMP/children.log") checked)"
fi
# sudo itself still gets it, for that one call (a stand-in sudo that only writes down what it saw)
mkdir -p "$TMP/fakesudo"
cat >"$TMP/fakesudo/sudo" <<FAKE
#!/bin/sh
printf '%s\n' "sudo-askpass=\${SUDO_ASKPASS:-none}" >"$TMP/sudo.log"
FAKE
chmod +x "$TMP/fakesudo/sudo"
left="$(ROOT_ASKPASS=/wizard/askpass PATH="$TMP/fakesudo:$PATH" bash -c 'source "$1/installer/root.sh"; sudo -A true; env | grep -c "^SUDO_ASKPASS="' _ "$ROOT" 2>/dev/null)"
if [[ "$(cat "$TMP/sudo.log" 2>/dev/null)" == "sudo-askpass=/wizard/askpass" ]]; then ok "sudo gets the wizard's helper for its own call"; else bad "sudo did not get the helper"; fi
if [[ $left == 0 ]]; then ok "the helper is not left in the environment afterwards"; else bad "SUDO_ASKPASS stays exported after a sudo call"; fi

# 3. package-managed installs: the function, and the order in install.sh
(
  # shellcheck source=../installer/root.sh
  source "$ROOT/installer/root.sh"
  package_managed_refusal "$H/.local/bin" /nix/store/abc-neri/bin/neri-shell 2>/dev/null && exit 1
  mkdir -p "$TMP/pm/bin" "$TMP/pm/share/neri"
  : >"$TMP/pm/share/neri/package-managed"
  package_managed_refusal "$H/.local/bin" "$TMP/pm/bin/neri-shell" 2>/dev/null && exit 2
  package_managed_refusal "$H/.local/bin" "$H/.local/bin/neri-shell" || exit 3
  package_managed_refusal "$H/.local/bin" "" || exit 4
  package_managed_refusal "$H/.local/bin" /usr/bin/neri-shell || exit 5
)
r=$?
if ((r == 0)); then ok "refusal logic: a nix store and a marked package install are refused; own copy, nothing found and a plain system copy go on"; else bad "refusal logic failed at case $r"; fi
refuse_line="$(grep -n 'package_managed_refusal "\$BIN"' "$ROOT/install.sh" | head -1 | cut -d: -f1)"
mkdir_line="$(grep -n '^mkdir -p "\$CACHE"' "$ROOT/install.sh" | head -1 | cut -d: -f1)"
if [[ -n $refuse_line && -n $mkdir_line ]] && ((refuse_line < mkdir_line)); then ok "install.sh asks before it creates anything (line $refuse_line, then line $mkdir_line)"; else bad "install.sh does not refuse before creating the cache folder"; fi
grep -q -- '--force) FORCE=1' "$ROOT/install.sh" && ok "--force is a flag" || bad "--force is missing"
exit $fail
