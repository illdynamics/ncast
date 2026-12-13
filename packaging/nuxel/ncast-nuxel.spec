%global appname ncast
%define debug_package %{nil}
Name:           ncast
Version:        0.2.7
Release:        1%{?dist}
Summary:        Independent, local-first casting for ordinary IP networks (Nuxel)
License:        Proprietary
URL:            https://github.com/illdynamics/ncast
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc-c++
BuildRequires:  glib2-devel
BuildRequires:  gstreamer1-devel >= 1.26
BuildRequires:  gstreamer1-plugins-base-devel >= 1.26
BuildRequires:  gstreamer1-plugins-bad-free-devel >= 1.26
BuildRequires:  pkgconf-pkg-config
BuildRequires:  make
BuildRequires:  libX11-devel
BuildRequires:  libXcursor-devel
BuildRequires:  libXrandr-devel
BuildRequires:  libXinerama-devel
BuildRequires:  libXi-devel
BuildRequires:  libxkbcommon-devel
BuildRequires:  wayland-devel
BuildRequires:  mesa-libGL-devel
BuildRequires:  mesa-libEGL-devel

Requires:       libxkbcommon
Requires:       mesa-libGL
Requires:       mesa-libEGL
Requires:       libwayland-client
Requires:       libX11
Requires:       gstreamer1 >= 1.26
Requires:       gstreamer1-plugins-base >= 1.26
Requires:       gstreamer1-plugins-good >= 1.26
Requires:       gstreamer1-plugins-bad-free >= 1.26
Requires:       gstreamer1-plugin-openh264
Requires:       libnice-gstreamer1
Requires:       pipewire-gstreamer
Requires:       pulseaudio-utils
Requires:       python3
Requires:       util-linux

%description
Ncast is an independent, local-first casting system that runs over ordinary
IP networks (Ethernet, Wi-Fi, routed private networks and ZeroTier) without a
mandatory proprietary casting ecosystem or Ncast cloud.

This package is the dedicated Nuxel ARM64 build. It follows the Nuxel application
launcher conventions and does not contain or require any Android userspace components.

This package contains the Ncast desktop application plus the native daemon
(ncastd), control client (ncastctl) and receiver self-test (ncast-recv). The
shared protocol is ncast.control.v1. Screen and microphone capture are
permission-gated and use the platform's native capture facilities; see the
documentation for the capabilities currently enabled for this build.

%prep
%setup -q

%build
cargo build --release --locked -p ncast-app -p ncast-daemon -p ncast-cli -p ncast-recv -p ncast-send

%install
install -d %{buildroot}%{_bindir}
install -m 0755 packaging/nuxel/ncast-launch %{buildroot}%{_bindir}/ncast-launch
install -m 0755 "${CARGO_TARGET_DIR:-target}"/release/ncast-app %{buildroot}%{_bindir}/ncast-app
install -m 0755 "${CARGO_TARGET_DIR:-target}"/release/ncastd %{buildroot}%{_bindir}/ncastd
install -m 0755 "${CARGO_TARGET_DIR:-target}"/release/ncastctl %{buildroot}%{_bindir}/ncastctl
install -m 0755 "${CARGO_TARGET_DIR:-target}"/release/ncast-recv %{buildroot}%{_bindir}/ncast-recv
install -m 0755 "${CARGO_TARGET_DIR:-target}"/release/ncast-send %{buildroot}%{_bindir}/ncast-send

install -d %{buildroot}%{_datadir}/applications
install -m 0644 packaging/nuxel/org.ncast.Ncast.desktop %{buildroot}%{_datadir}/applications/ncast.desktop
# Nuxel Home resolves a native app's artwork through the bridge by the
# registry app id (org.ncast.Ncast). The bridge looks for
# <app-id>.desktop and reads its Icon=; without that exact filename the
# tile falls back to a blank well. Install the same entry under the
# canonical id as well (the launcher lists from the registry, not by
# scanning this directory, so this does not duplicate the tile).
install -m 0644 packaging/nuxel/org.ncast.Ncast.desktop %{buildroot}%{_datadir}/applications/org.ncast.Ncast.desktop
install -d %{buildroot}%{_datadir}/metainfo
install -m 0644 packaging/nuxel/org.ncast.Ncast.metainfo.xml %{buildroot}%{_datadir}/metainfo/org.ncast.Ncast.metainfo.xml

install -d %{buildroot}%{_datadir}/pixmaps
install -m 0644 assets/icons/hicolor/512x512/apps/ncast.png %{buildroot}%{_datadir}/pixmaps/ncast.png

install -d %{buildroot}%{_datadir}/icons/hicolor/512x512/apps
install -m 0644 assets/icons/hicolor/512x512/apps/ncast.png %{buildroot}%{_datadir}/icons/hicolor/512x512/apps/ncast.png
install -d %{buildroot}%{_datadir}/icons/hicolor/256x256/apps
install -m 0644 assets/icons/hicolor/256x256/apps/ncast.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/ncast.png
install -d %{buildroot}%{_datadir}/icons/hicolor/128x128/apps
install -m 0644 assets/icons/hicolor/128x128/apps/ncast.png %{buildroot}%{_datadir}/icons/hicolor/128x128/apps/ncast.png
install -d %{buildroot}%{_datadir}/icons/hicolor/64x64/apps
install -m 0644 assets/icons/hicolor/64x64/apps/ncast.png %{buildroot}%{_datadir}/icons/hicolor/64x64/apps/ncast.png

install -d %{buildroot}%{_libexecdir}/ncast
install -m 0755 packaging/nuxel/register-home.py %{buildroot}%{_libexecdir}/ncast/register-home

# Nuxel Home's registry resolves iconAsset under its shared web asset root.
# The desktop icon theme alone does not populate that launcher tile.
install -d %{buildroot}%{_datadir}/nuxel/assets/app-icons/128
install -m 0644 assets/icons/hicolor/128x128/apps/ncast.png %{buildroot}%{_datadir}/nuxel/assets/app-icons/128/ncast-appicon.png

install -d %{buildroot}%{_datadir}/licenses/%{name}
install -m 0644 LICENSE %{buildroot}%{_datadir}/licenses/%{name}/LICENSE

%post
%{_libexecdir}/ncast/register-home

%files
%{_libexecdir}/ncast/register-home
%license LICENSE
%{_bindir}/ncast-app
%{_bindir}/ncast-launch
%{_bindir}/ncastd
%{_bindir}/ncastctl
%{_bindir}/ncast-recv
%{_bindir}/ncast-send
%{_datadir}/applications/ncast.desktop
%{_datadir}/applications/org.ncast.Ncast.desktop
%{_datadir}/metainfo/org.ncast.Ncast.metainfo.xml
%{_datadir}/icons/hicolor/512x512/apps/ncast.png
%{_datadir}/icons/hicolor/256x256/apps/ncast.png
%{_datadir}/icons/hicolor/128x128/apps/ncast.png
%{_datadir}/icons/hicolor/64x64/apps/ncast.png
%{_datadir}/pixmaps/ncast.png
%{_datadir}/nuxel/assets/app-icons/128/ncast-appicon.png

%changelog
* Sun Dec 13 2026 Ncast contributors - 0.2.7-1
- Two-way Penguin test-pattern casting, native capture and system audio; DMA-BUF zero-copy and ScreenCaptureKit screen capture deferred to v0.2.8.

* Sat Dec 12 2026 Ncast contributors - 0.2.6-1
- Two-way casting fixes, Nuxel launcher/desktop integration and qualification evidence.

* Fri Dec 11 2026 Ncast contributors - 0.2.4-1
- Add iOS to the combined release matrix and rename Linux DEB/RPM targets.
- Harden macOS/libnice bundling and publish the verified v0.2.4 release.

* Fri Dec 11 2026 Ncast contributors - 0.2.3-1
- Add Debian/Ubuntu packages and ship the v0.2.3 release.

* Thu Dec 10 2026 Ncast contributors - 0.2.1-1
- First-cast beta candidate; CI formatting and version synchronization.

* Thu Dec 10 2026 Ncast contributors <net.rvp@gmail.com> - 0.1.0-1
- First cross-platform release.
