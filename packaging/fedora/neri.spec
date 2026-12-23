# neri from the release's ready binaries (tools/dist.sh), one subpackage per program.
# rpmbuild -bb packaging/fedora/neri.spec, the archive in ~/rpmbuild/SOURCES
%global debug_package %{nil}
%global __brp_strip %{nil}

Name:           neri
Version:        3.4.3
Release:        1%{?dist}
Summary:        Lightweight pixel-art Wayland desktop for the niri compositor
License:        MIT
URL:            https://github.com/HamzaAkramv15/neri
Source0:        https://github.com/HamzaAkramv15/neri/releases/download/v%{version}/neri-%{version}-x86_64-linux.tar.gz
ExclusiveArch:  x86_64

%description
The neri shell for niri and its modules, each its own package.

%package shell
Summary:        Bar, launcher, dock, lock screen, notifications and widgets for niri
Requires:       niri pam polkit libxkbcommon
Recommends:     neri-files neri-view neri-calc neri-play neri-shot udisks2 gvfs grim wl-clipboard cliphist playerctl brightnessctl
%description shell
The neri shell.

%package files
Summary:        File manager and the file dialog of every app
Requires:       libxkbcommon
Recommends:     ffmpegthumbnailer bsdtar udisks2 gvfs
%description files
neri-files.

%package view
Summary:        Image viewer with quick edits
Requires:       libxkbcommon
%description view
neri-view.

%package calc
Summary:        Plain calculator and unit converter
Requires:       libxkbcommon
%description calc
neri-calc.

%package play
Summary:        Video and music player
Requires:       mpv-libs libxkbcommon
%description play
neri-play.

%package shot
Summary:        Screenshots, marks, text and QR
Requires:       grim libxkbcommon
Recommends:     tesseract zbar
%description shot
neri-shot.

%package greet
Summary:        Login screen for greetd
Requires:       greetd niri libxkbcommon
%description greet
neri-greet.

%prep
%setup -q -n neri-%{version}-x86_64-linux

%install
./stage.sh --prefix %{_prefix} --destdir %{buildroot} --managed

%files shell
%{_bindir}/neri
%{_bindir}/neri-shell
%{_bindir}/neri-agents
%{_datadir}/xdg-desktop-portal/portals/neri-agents.portal
%{_datadir}/dbus-1/services/org.freedesktop.impl.portal.desktop.neriagents.service
%{_sysconfdir}/xdg/autostart/neri-shell.desktop
%{_datadir}/fonts/neri
%{_datadir}/neri
%{_datadir}/licenses/neri-shell

%files files
%{_bindir}/neri-files
%{_datadir}/applications/neri-files.desktop
%{_datadir}/xdg-desktop-portal/portals/neri.portal
%{_datadir}/dbus-1/services/org.freedesktop.impl.portal.desktop.neri.service
%{_datadir}/licenses/neri-files

%files view
%{_bindir}/neri-view
%{_datadir}/applications/neri-view.desktop
%{_datadir}/licenses/neri-view

%files calc
%{_bindir}/neri-calc
%{_datadir}/applications/neri-calc.desktop
%{_datadir}/licenses/neri-calc

%files play
%{_bindir}/neri-play
%{_datadir}/applications/neri-play.desktop
%{_datadir}/licenses/neri-play

%files shot
%{_bindir}/neri-shot
%{_datadir}/licenses/neri-shot

%files greet
%{_bindir}/neri-greet
%{_prefix}/libexec/neri/greet-session
%{_datadir}/neri-greet
%{_datadir}/licenses/neri-greet
