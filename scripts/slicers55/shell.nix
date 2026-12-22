# Optional NixOS test environment. Keep the desktop stack out of project builds.
{ pkgs ? import <nixpkgs> { } }:
with pkgs;
mkShell {
  packages = [ bubblewrap curl imagemagick just python313 xdotool xvfb-run ];
  NIX_LD = "${stdenv.cc.libc}/lib/ld-linux-x86-64.so.2";
  SLICER_LIBS = lib.makeLibraryPath [
    stdenv.cc.cc fontconfig libglvnd gtk3 pango cairo gdk-pixbuf glib
    libx11 gst_all_1.gstreamer gst_all_1.gst-plugins-base webkitgtk_4_1
    dbus wayland libdrm libsoup_3 harfbuzz at-spi2-core libsecret libsm
    libice libxext libxkbcommon zlib xz
  ] + ":/run/opengl-driver/lib";
  shellHook = ''
    export XDG_DATA_DIRS=${gtk3}/share/gsettings-schemas/${gtk3.name}:${gsettings-desktop-schemas}/share/gsettings-schemas/${gsettings-desktop-schemas.name}:/run/current-system/sw/share
  '';
}
