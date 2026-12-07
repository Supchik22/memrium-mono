# WPE WebKit, the engine port made for embedding (nixpkgs has only its small libraries). Built from the release
# tarball with the recipe of nixpkgs' WebKitGTK, with the port changed and GTK taken out.
#
#   nix-build web/nix/wpewebkit.nix --cores 6 -o ~/.local/share/memrium/wpewebkit
#
# Long (an hour or more) and hungry for disk and memory. Never run from a flake of this directory.
{ pkgs ? import <nixpkgs> { } }:

pkgs.webkitgtk_6_0.overrideAttrs (old: rec {
  pname = "wpewebkit";
  version = "2.54.4";
  name = "${pname}-${version}";

  src = pkgs.fetchurl {
    url = "https://wpewebkit.org/releases/wpewebkit-${version}.tar.xz";
    hash = "sha256-HCbwmZM2ZsFKh0JJB6Z7DLCCY+jqfHBlr2RIF8BQUfc=";
  };

  # (debug info of WebKit is tens of gigabytes)
  outputs = [ "out" "dev" ];
  separateDebugInfo = false;

  # the sandbox's patch of nixpkgs stays: without it the web process sees no libraries
  patches = builtins.filter (p: pkgs.lib.hasInfix "bubblewrap" (toString p)) old.patches;

  # (the last row came with GTK before)
  buildInputs = old.buildInputs ++ (with pkgs; [ libwpe libdrm libinput udev wayland wayland-protocols
    libjpeg libpng zlib pcre2 util-linux libselinux libsepol fontconfig libthai libdatrie ]);
  propagatedBuildInputs = with pkgs; [ glib libsoup_3 libwpe libxkbcommon ];

  cmakeFlags = [
    "-DPORT=WPE"
    "-DENABLE_WPE_PLATFORM=ON"
    "-DENABLE_WPE_PLATFORM_HEADLESS=ON"
    "-DENABLE_WPE_PLATFORM_WAYLAND=ON"
    "-DENABLE_WPE_PLATFORM_DRM=OFF"
    "-DENABLE_WPE_QT_API=OFF"
    "-DENABLE_INTROSPECTION=OFF"
    "-DENABLE_DOCUMENTATION=OFF"
    "-DENABLE_WEBDRIVER=OFF"
    "-DUSE_LIBSECRET=ON"
    "-DBWRAP_EXECUTABLE=${pkgs.lib.getExe pkgs.bubblewrap}"
    "-DDBUS_PROXY_EXECUTABLE=${pkgs.lib.getExe pkgs.xdg-dbus-proxy}"
  ];

  postFixup = "";
  passthru = { };
  meta = {
    description = "Web content rendering engine, WPE port";
    license = pkgs.lib.licenses.bsd2;
    platforms = pkgs.lib.platforms.linux;
  };
})
