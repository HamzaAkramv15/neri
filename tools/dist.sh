#!/usr/bin/env bash
# Ready binaries that run on every glibc distribution: the shell and the modules linked against an old
# glibc, one archive with everything the installer and the packages need, SHA256SUMS over it.
#   tools/dist.sh                  x86_64 archive into dist/ (the sysroot below when this system is newer)
#   tools/dist.sh --deb            also one .deb per program
#   tools/dist.sh --rpm            also one .rpm per program (rpmbuild)
#   tools/dist.sh --arch           also one .pkg.tar.zst per program (Arch; built by hand, no makepkg)
#   tools/dist.sh --loose          also each module as one file: `neri-files install` from the binary alone
#   tools/dist.sh --sign KEY       also SHA256SUMS.sig, checked by the installer against keys/allowed_signers
#   tools/dist.sh --no-sysroot     link against this system's glibc (a container with an old one: CI)
#   tools/dist.sh --strict         stop when a module is not at the version of modules.lock (a release)
# A container with Debian 12 needs no sysroot; without containers the sysroot is the packages of Debian 12
# unpacked into ~/.cache/neri/sysroot and clang pointed at them. The binaries come out the same.
# Nothing is published here: tools/release.sh does that.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MODS="${NERI_MODULES_DIR:-$ROOT/../neri-modules}"
# shellcheck source=/dev/null
[[ -f $MODS/env.sh ]] && . "$MODS/env.sh"
# the newest glibc the binaries may ask for. Linked against Debian 12 they ask for 2.34 at most: Ubuntu 22.04,
# Debian 12, Fedora 35, openSUSE Leap 16 and everything newer. installer/prebuilt.sh checks the same number
GLIBC_MAX=2.34
OUT="$ROOT/dist" KEY="" DEB=0 RPM=0 ARCHPKG=0 LOOSE=0 SYSROOT=1 STRICT=0
while (($#)); do
  case $1 in
    --deb) DEB=1 ;;
    --rpm) RPM=1 ;;
    --arch) ARCHPKG=1 ;;
    --loose) LOOSE=1 ;;
    --sign) KEY="${2:?--sign KEY}"; shift ;;
    --no-sysroot) SYSROOT=0 ;;
    --strict) STRICT=1 ;;
    --out) OUT="${2:?--out DIR}"; shift ;;
    *) echo "usage: tools/dist.sh [--deb] [--rpm] [--arch] [--loose] [--sign KEY] [--strict] [--no-sysroot] [--out DIR]" >&2; exit 2 ;;
  esac
  shift
done
VER="$(cat "$ROOT/VERSION")"
# the time stamped on every file of the archives: SOURCE_DATE_EPOCH (tools/release.sh builds them before
# the release commit and gives that commit the same time), else the last commit. Same tree, same bytes
EPOCH="${SOURCE_DATE_EPOCH:-$(git -C "$ROOT" log -1 --format=%ct)}"
ARCH=x86_64
[[ "$(uname -m)" == "$ARCH" ]] || { echo "dist: only $ARCH for now" >&2; exit 1; }
NAME="neri-$VER-$ARCH-linux"
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/neri"
TARGET="$CACHE/dist-target"
# the modules, each from its own repository; the shell and its services (neri-agents) come from this tree
PROGS=(neri-files neri-view neri-calc neri-play neri-shot neri-greet)
say() { printf '\e[1m── %s\e[0m\n' "$*"; }
ver_gt() { [[ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n1)" == "$1" && $1 != "$2" ]]; }

# ── the sysroot: Debian 12's headers and libraries, each file checked against Debian's signed index ──
# What is linked from it ends up inside every released binary (crt1.o, libc_nonshared.a), so the chain is
# checked from the top: Debian's signature on the index (gpgv with Debian's archive keys, the package
# debian-archive-keyring on Arch, Fedora and Debian), the index's checksum of the package list, the list's
# checksum of each package. Without those keys the index rests on HTTPS alone: said out loud, and the
# sysroot remembers it (.done), so a release build repeats the warning until it is rebuilt checked.
DEBS=(libc6 libc6-dev linux-libc-dev libgcc-12-dev libgcc-s1 libgomp1 libitm1 libatomic1 libasan8 liblsan0 libtsan2 libubsan1 libquadmath0
  libcrypt1 libcrypt-dev libxkbcommon0 libxkbcommon-dev libpam0g libpam0g-dev libaudit1 libcap-ng0)
SYS="$CACHE/sysroot/debian-12-amd64"
debian_keyring() {
  local k
  for k in /usr/share/keyrings/debian-archive-keyring.gpg /usr/share/keyrings/debian-archive-keyring.pgp; do
    [[ -s $k ]] && { printf '%s\n' "$k"; return 0; }
  done
  return 1
}
unverified_note() {
  printf '  \e[33mwarning:\e[0m %s\n           %s\n' "the sysroot's package index is not checked against Debian's signature (HTTPS only):" \
    "install debian-archive-keyring (and gpgv), then remove $SYS to rebuild it checked" >&2
}
make_sysroot() {
  if [[ -f $SYS/.done ]]; then
    # a sysroot made before the signature was checked, or without Debian's keys
    if ((STRICT)) && [[ "$(cat "$SYS/.done")" != verified ]]; then unverified_note; fi
    return 0
  fi
  command -v clang >/dev/null && command -v ld.lld >/dev/null && command -v bsdtar >/dev/null || { echo "dist: the sysroot build needs clang, lld and bsdtar" >&2; return 1; }
  say "sysroot: Debian 12"
  local mirror=https://deb.debian.org/debian tmp idx p want f ring state=unverified
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' RETURN
  curl -fsSL --proto '=https' -o "$tmp/InRelease" "$mirror/dists/bookworm/InRelease"
  curl -fsSL --proto '=https' -o "$tmp/Packages.xz" "$mirror/dists/bookworm/main/binary-amd64/Packages.xz"
  # only the text Debian signed is read: gpgv writes it out, lines put around the signed block never count
  if ring="$(debian_keyring)" && command -v gpgv >/dev/null; then
    gpgv -q --keyring "$ring" --output "$tmp/Release" "$tmp/InRelease" 2>"$tmp/gpgv.log" ||
      { cat "$tmp/gpgv.log" >&2; echo "dist: the signature of Debian's package index does not check out" >&2; return 1; }
    state=verified
  else
    unverified_note
    cp "$tmp/InRelease" "$tmp/Release"
  fi
  want="$(awk '/^SHA256:/ { on = 1; next } /^[A-Z]/ { on = 0 } on && $3 == "main/binary-amd64/Packages.xz" { print $1 }' "$tmp/Release")"
  [[ -n $want && "$(sha256sum "$tmp/Packages.xz" | cut -d' ' -f1)" == "$want" ]] || { echo "dist: the package index does not match" >&2; return 1; }
  idx="$tmp/Packages"
  xz -dc "$tmp/Packages.xz" >"$idx"
  rm -rf -- "$SYS"
  mkdir -p "$SYS"
  for p in "${DEBS[@]}"; do
    read -r f want < <(awk -v p="$p" 'BEGIN { RS = ""; FS = "\n" } $1 == "Package: " p { for (i = 1; i <= NF; i++) { if ($i ~ /^Filename: /) f = substr($i, 11); if ($i ~ /^SHA256: /) s = substr($i, 9) } print f, s; exit }' "$idx")
    [[ -n $f && -n $want ]] || { echo "dist: $p is not in the index" >&2; return 1; }
    printf '  %s\n' "${f##*/}"
    curl -fsSL --proto '=https' -o "$tmp/p.deb" "$mirror/$f"
    [[ "$(sha256sum "$tmp/p.deb" | cut -d' ' -f1)" == "$want" ]] || { echo "dist: $p does not match the index" >&2; return 1; }
    bsdtar -xOf "$tmp/p.deb" 'data.tar.*' | bsdtar -xf - -C "$SYS"
  done
  # links with absolute targets (/lib64/ld-linux…) must stay inside the sysroot
  local l t
  while IFS= read -r -d '' l; do
    t="$(readlink "$l")"
    ln -sfn "$(realpath -m --relative-to="$(dirname "$l")" "$SYS$t")" "$l"
  done < <(find "$SYS" -type l -lname '/*' -print0)
  printf '%s\n' "$state" >"$SYS/.done"
}

# ── build ───────────────────────────────────────────────────────────────────
host_glibc="$(getconf GNU_LIBC_VERSION | awk '{print $2}')"
# the crates' sources sit in the builder's home (~/.cargo): their paths in panic messages are mapped to
# /cargo, so the binaries name no home folder and come out the same on any machine
flags=("--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo")
ENVS=()
if ((SYSROOT)) && ver_gt "$host_glibc" "$GLIBC_MAX"; then
  make_sysroot
  flags+=(-C linker=clang -C "link-arg=--target=x86_64-linux-gnu" -C "link-arg=--sysroot=$SYS" -C link-arg=-fuse-ld=lld)
  ENVS=("CC=clang" "CFLAGS=--target=x86_64-linux-gnu --sysroot=$SYS"
    "PKG_CONFIG_SYSROOT_DIR=$SYS" "PKG_CONFIG_LIBDIR=$SYS/usr/lib/x86_64-linux-gnu/pkgconfig:$SYS/usr/share/pkgconfig" "PKG_CONFIG_ALLOW_CROSS=1")
fi
# one flag per field (\x1f): a path may hold spaces. With --target they reach only what goes into the result
ENVS+=("CARGO_ENCODED_RUSTFLAGS=$(IFS=$'\x1f'; printf '%s' "${flags[*]}")")
# --target: build scripts and proc-macros stay on the host's own libraries, only the result uses the sysroot
build() { # the crate's Cargo.toml, cargo arguments
  env ${ENVS[@]+"${ENVS[@]}"} cargo build --release --locked --target x86_64-unknown-linux-gnu --target-dir "$TARGET" --manifest-path "$@"
}
BUILT="$TARGET/x86_64-unknown-linux-gnu/release"
say "neri-shell $VER"
build "$ROOT/shell/Cargo.toml" -p neri-shell -p neri-agents -p neri-game -p neri-updates
locked() { awk -v r="$1" '$1 == r { print $2 }' "$ROOT/modules.lock"; }
for m in "${PROGS[@]}"; do
  [[ -f $MODS/$m/Cargo.toml ]] || { echo "dist: no $MODS/$m" >&2; exit 1; }
  at="$(git -C "$MODS/$m" describe --tags --exact-match HEAD 2>/dev/null || echo "?")"
  if [[ $at != "$(locked "$m")" ]]; then
    printf '  warning: %s is at %s, modules.lock says %s\n' "$m" "$at" "$(locked "$m")"
    ((STRICT)) && exit 1
  fi
  say "$m"
  build "$MODS/$m/Cargo.toml"
done

# ── the tree inside the archive: what the installer and the packages take from it ─────────
say "archive"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
T="$STAGE/$NAME"
mkdir -p "$T/bin" "$T/modules"
strip_to() { install -m755 "$BUILT/$1" "$T/bin/$1"; }
strip_to neri-shell
strip_to neri-agents
strip_to neri-game
strip_to neri-updates
for m in "${PROGS[@]}"; do strip_to "$m"; done
glibc_of() { objdump -T "$1" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -n1 | cut -d_ -f2; }
for b in "$T"/bin/*; do
  g="$(glibc_of "$b")"
  printf '  %-12s %6s KiB  glibc %s\n' "${b##*/}" "$(($(stat -c %s "$b") / 1024))" "$g"
  ver_gt "$g" "$GLIBC_MAX" && { echo "dist: ${b##*/} asks for glibc $g, newer than $GLIBC_MAX" >&2; exit 1; }
done
cp -a "$ROOT/config" "$ROOT/fonts" "$T/"
install -m644 "$ROOT/LICENSE" "$ROOT/VERSION" "$ROOT/modules.lock" "$T/"
install -m755 "$ROOT/packaging/stage.sh" "$T/stage.sh"
# what each module keeps next to its binary: .desktop files, portals, D-Bus services, the login screen's scripts
for m in neri-files neri-view neri-calc neri-play; do
  mkdir -p "$T/modules/$m"
  cp -a "$MODS/$m/config" "$T/modules/$m/"
done
# the services' portal and D-Bus files, where stage.sh and the packages look for them
mkdir -p "$T/modules/neri-agents"
cp -a "$ROOT/shell/agents/config" "$T/modules/neri-agents/"
mkdir -p "$T/modules/neri-shot" "$T/modules/neri-greet"
cp -a "$MODS/neri-greet/fonts" "$MODS/neri-greet/greet-session" "$MODS/neri-greet/install-system.sh" "$T/modules/neri-greet/"
mkdir -p "$OUT"
ARCHIVE="$NAME.tar.gz"
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$EPOCH" -C "$STAGE" -cf - "$NAME" | gzip -n9 >"$OUT/$ARCHIVE"

# ── .deb: built by hand (ar + tar), so any system can make them ─────────────
make_deb() { # package, stage.sh target
  local pkg=$1 deps=$2 recommends=${3:-} dir ctl
  dir="$(mktemp -d)" ctl="$(mktemp -d)"
  chmod 755 "$dir" # mktemp makes it 0700, and the tar's «./» would carry that
  "$T/stage.sh" --prefix /usr --destdir "$dir" --managed --only "$pkg" >/dev/null
  {
    printf 'Package: %s\nVersion: %s\nArchitecture: amd64\nMaintainer: Trendorin <193045225+Trendorin@users.noreply.github.com>\n' "$pkg" "$VER"
    printf 'Installed-Size: %s\nDepends: %s\n' "$(du -sk "$dir" | cut -f1)" "$deps"
    [[ -n $recommends ]] && printf 'Recommends: %s\n' "$recommends"
    printf 'Section: x11\nPriority: optional\nHomepage: https://github.com/HamzaAkramv15/neri\nDescription: %s, part of the neri desktop for niri\n' "$pkg"
  } >"$ctl/control"
  (cd "$dir" && find . -type f -printf '%P\0' | LC_ALL=C sort -z | xargs -0 md5sum) >"$ctl/md5sums"
  local tars=(--sort=name --owner=0 --group=0 --numeric-owner --mtime="@$EPOCH")
  tar "${tars[@]}" -C "$ctl" -cJf "$ctl/control.tar.xz" control md5sums
  tar "${tars[@]}" -C "$dir" -cJf "$ctl/data.tar.xz" .
  printf '2.0\n' >"$ctl/debian-binary"
  local to="$OUT/${pkg}_${VER}_amd64.deb"
  rm -f -- "$to"
  (cd "$ctl" && ar rcD "$to" debian-binary control.tar.xz data.tar.xz)
  rm -rf -- "$dir" "$ctl"
}
if ((DEB)); then
  say ".deb"
  base="libc6 (>= $GLIBC_MAX), libgcc-s1, libxkbcommon0"
  make_deb neri-shell "$base, libpam0g, polkitd | policykit-1" "niri, neri-files, neri-view, neri-calc, neri-play, neri-shot, udisks2, gvfs-backends, gvfs-fuse, grim, wl-clipboard, cliphist, playerctl, brightnessctl, kitty"
  make_deb neri-files "$base" "ffmpegthumbnailer, libarchive-tools, udisks2, gvfs-backends, gvfs-fuse"
  make_deb neri-view "$base"
  make_deb neri-calc "$base"
  make_deb neri-play "$base, libmpv2"
  make_deb neri-shot "$base, grim" "tesseract-ocr, tesseract-ocr-eng, zbar-tools"
  make_deb neri-greet "$base, greetd"
fi

# ── .rpm: rpmbuild over the staged files (one package per program; the checksums file is signed, as for the rest) ──
make_rpm() { # package, requires, recommends
  local pkg=$1 req=$2 rec=${3:-} dir top
  dir="$(mktemp -d)" top="$(mktemp -d)"
  chmod 755 "$dir"
  "$T/stage.sh" --prefix /usr --destdir "$dir" --managed --only "$pkg" >/dev/null
  mkdir -p "$top"/{SPECS,BUILD,RPMS,SRPMS}
  {
    printf 'Name: %s\nVersion: %s\nRelease: 1\nSummary: %s, part of the neri desktop for niri\nLicense: MIT\nURL: https://github.com/HamzaAkramv15/neri\n' "$pkg" "$VER" "$pkg"
    printf 'BuildArch: x86_64\nAutoReqProv: no\n%%global debug_package %%{nil}\n%%global __brp_strip %%{nil}\n%%global _build_id_links none\n'
    [[ -n $req ]] && printf 'Requires: %s\n' "$req"
    [[ -n $rec ]] && printf 'Recommends: %s\n' "$rec"
    printf '%%description\n%s, part of the neri desktop for niri.\n\n%%install\nmkdir -p %%{buildroot}\ncp -a %s/. %%{buildroot}/\n\n%%files\n%%defattr(-,root,root,-)\n' "$pkg" "$dir"
    (cd "$dir" && find . \( -type f -o -type l \) -printf '/%P\n' | LC_ALL=C sort)
  } >"$top/SPECS/$pkg.spec"
  SOURCE_DATE_EPOCH="$EPOCH" rpmbuild -bb --quiet --define "_topdir $top" --define "use_source_date_epoch_as_buildtime 1" --define "clamp_mtime_to_source_date_epoch 1" "$top/SPECS/$pkg.spec" >/dev/null 2>&1 || { echo "dist: rpmbuild failed for $pkg" >&2; return 1; }
  cp -f "$top"/RPMS/x86_64/*.rpm "$OUT/"
  rm -rf -- "${dir:?}" "${top:?}"
}
if ((RPM)); then
  say ".rpm"
  make_rpm neri-shell "niri pam polkit libxkbcommon" "neri-files neri-view neri-calc neri-play neri-shot udisks2 gvfs grim wl-clipboard cliphist playerctl brightnessctl"
  make_rpm neri-files "libxkbcommon" "ffmpegthumbnailer bsdtar udisks2 gvfs"
  make_rpm neri-view "libxkbcommon"
  make_rpm neri-calc "libxkbcommon"
  make_rpm neri-play "mpv-libs libxkbcommon"
  make_rpm neri-shot "grim libxkbcommon" "tesseract zbar"
  make_rpm neri-greet "greetd niri libxkbcommon"
fi

# ── Arch: .pkg.tar.zst by hand (tar + .PKGINFO), so any system can make them ──
make_arch() { # package, depends (space separated), optdepends (space separated names)
  local pkg=$1 deps=$2 opt=${3:-} dir d
  dir="$(mktemp -d)"
  chmod 755 "$dir"
  "$T/stage.sh" --prefix /usr --destdir "$dir" --managed --only "$pkg" >/dev/null
  {
    printf 'pkgname = %s\npkgbase = %s\npkgver = %s-1\npkgdesc = %s, part of the neri desktop for niri\n' "$pkg" "$pkg" "$VER" "$pkg"
    printf 'url = https://github.com/HamzaAkramv15/neri\nbuilddate = %s\npackager = Trendorin <193045225+Trendorin@users.noreply.github.com>\n' "$EPOCH"
    printf 'size = %s\narch = x86_64\nlicense = MIT\n' "$(du -sb "$dir" | cut -f1)"
    for d in $deps; do printf 'depend = %s\n' "$d"; done
    for d in $opt; do printf 'optdepend = %s\n' "$d"; done
  } >"$dir/.PKGINFO"
  # entry names without «./» (pacman looks for «.PKGINFO» itself): the top-level names are listed, not «.»
  (cd "$dir" && tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$EPOCH" -cf - .PKGINFO $(ls -A | grep -vx '.PKGINFO')) | zstd -q -19 -T1 >"$OUT/$pkg-$VER-1-x86_64.pkg.tar.zst"
  rm -rf -- "${dir:?}"
}
if ((ARCHPKG)); then
  say "Arch packages"
  make_arch neri-shell "niri pam polkit libxkbcommon gcc-libs glibc" "neri-files neri-view neri-calc neri-play neri-shot udisks2 gvfs grim wl-clipboard cliphist playerctl brightnessctl"
  make_arch neri-files "libxkbcommon gcc-libs glibc" "ffmpegthumbnailer libarchive udisks2 gvfs"
  make_arch neri-view "libxkbcommon gcc-libs glibc"
  make_arch neri-calc "libxkbcommon gcc-libs glibc"
  make_arch neri-play "mpv libxkbcommon gcc-libs glibc"
  make_arch neri-shot "grim libxkbcommon gcc-libs glibc" "tesseract zbar"
  make_arch neri-greet "greetd niri libxkbcommon gcc-libs glibc"
fi

# ── checksums and the signature ─────────────────────────────────────────────
LOOSE_FILES=()
if ((LOOSE)); then
  for m in neri-files neri-view neri-calc neri-play neri-shot; do install -m755 "$T/bin/$m" "$OUT/$m"; LOOSE_FILES+=("$m"); done
fi
(cd "$OUT" && rm -f SHA256SUMS SHA256SUMS.sig && sha256sum "$ARCHIVE" $( ((DEB)) && printf '%s ' ./*_"$VER"_amd64.deb) $( ((RPM)) && printf '%s ' ./*-"$VER"-1.x86_64.rpm) $( ((ARCHPKG)) && printf '%s ' ./*-"$VER"-1-x86_64.pkg.tar.zst) ${LOOSE_FILES[@]+"${LOOSE_FILES[@]}"} >SHA256SUMS)
if [[ -n $KEY ]]; then
  ssh-keygen -q -Y sign -f "$KEY" -n nemo-release "$OUT/SHA256SUMS"
  say "signed: SHA256SUMS.sig"
fi
say "ready: $OUT"
ls -la "$OUT"
