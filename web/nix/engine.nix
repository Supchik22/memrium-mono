# The browser's engine process, against the WPE of wpewebkit.nix.
#
#   nix-build web/nix/engine.nix -o ~/.local/share/memrium/web-engine
{ pkgs ? import <nixpkgs> { }, wpewebkit ? import ./wpewebkit.nix { inherit pkgs; } }:

pkgs.stdenv.mkDerivation {
  pname = "memrium-web-engine";
  version = "0.1";
  src = ../engine/engine.c;
  dontUnpack = true;
  nativeBuildInputs = with pkgs; [ pkg-config wrapGAppsNoGuiHook ];
  # TLS, video and sound are found at run time through these
  buildInputs = [ wpewebkit pkgs.glib pkgs.libsoup_3 pkgs.libxkbcommon pkgs.glib-networking pkgs.gsettings-desktop-schemas ]
    ++ (with pkgs.gst_all_1; [ gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-libav ]);
  selectionScript = ../engine/selection.js;
  quotesScript = ../engine/quotes.js;
  sitesScript = ../engine/sites.js;
  buffersHeader = ../engine/buffers.h;
  memoryHeader = ../engine/memory.h;
  watchHeader = ../engine/watch.h;
  snapHeader = ../engine/snap.h;
  memoryExtension = ../engine/memory_ext.c;
  buildPhase = ''
    cp $buffersHeader buffers.h
    cp $memoryHeader memory.h
    cp $watchHeader watch.h
    cp $snapHeader snap.h
    mkdir -p $out/lib/memrium-web
    $CC -O2 -Wall -Wno-unused-parameter -shared -fPIC -x c $memoryExtension -o $out/lib/memrium-web/memory.so \
      $(pkg-config --cflags --libs wpe-web-process-extension-2.0)
    { echo 'static const char selection_js[] = {'; od -An -v -tx1 $selectionScript | sed 's/\([0-9a-f][0-9a-f]\)/0x\1,/g'; echo '0};'; } > selection.h
    { echo 'static const char quotes_js[] = {'; od -An -v -tx1 $quotesScript | sed 's/\([0-9a-f][0-9a-f]\)/0x\1,/g'; echo '0};'; } > quotes.h
    { echo 'static const char sites_js[] = {'; od -An -v -tx1 $sitesScript | sed 's/\([0-9a-f][0-9a-f]\)/0x\1,/g'; echo '0};'; } > sites.h
    $CC -O2 -Wall -Wno-unused-parameter -I. -DEXTENSION_DIR="\"$out/lib/memrium-web\"" -x c $src -o memrium_web_engine \
      $(pkg-config --cflags --libs wpe-webkit-2.0 wpe-platform-2.0 wpe-platform-headless-2.0 glib-2.0 gio-2.0)
  '';
  installPhase = ''
    install -Dm755 memrium_web_engine $out/bin/memrium_web_engine
  '';
}
