# Memrium built from this checkout: the compositor/shell, its apps and the secret service, wrapped so that the libraries
# that are loaded at run time (wayland, GL/Vulkan, xkb, libmpv, onnxruntime) are found on any NixOS.
{ lib, rustPlatform, pkg-config, makeWrapper, pipewire
, wayland, libxkbcommon, libinput, libGL, mesa, libdrm, libgbm, udev, systemd, seatd, pixman, fontconfig, freetype
, xorg, vulkan-loader, mpv-unwrapped, xkeyboard_config, onnxruntime, rnnoise-plugin
, xwayland, wl-clipboard, ffmpeg, curl, glib, xdg-utils, wireplumber, networkmanager, bluez, dbus, whisper-cpp, util-linux
}:
let
  libs = [ wayland libxkbcommon libinput libGL mesa vulkan-loader mpv-unwrapped xorg.libX11 xorg.libXcursor xorg.libXi xorg.libXrandr ];
  # (pipewire for pw-record and whisper-cpp for whisper-cli: dictation, Super+H)
  tools = [ xwayland wl-clipboard ffmpeg curl glib xdg-utils wireplumber networkmanager bluez dbus fontconfig pipewire whisper-cpp util-linux ];
in
rustPlatform.buildRustPackage {
  pname = "memrium-de";
  version = "0.1.0";

  src = lib.cleanSourceWith {
    src = ../.;
    filter = path: _type:
      let rel = lib.removePrefix (toString ../. + "/") (toString path); in
      !(lib.hasPrefix "target" rel || lib.hasPrefix "qtstyle/build" rel || lib.hasPrefix "frames" rel || lib.hasSuffix ".png" rel && !lib.hasPrefix "chebrium" rel && !lib.hasPrefix "assets" rel);
  };
  cargoLock.lockFile = ../Cargo.lock;

  nativeBuildInputs = [ pkg-config makeWrapper rustPlatform.bindgenHook ];
  buildInputs = [ pipewire wayland libxkbcommon libinput libGL mesa libdrm libgbm udev systemd seatd pixman fontconfig freetype xorg.libX11 xorg.libXcursor xorg.libXi xorg.libXrandr vulkan-loader ];

  # the tests open GPU devices and the session bus
  doCheck = false;

  postInstall = ''
    install -Dm755 session/memrium-session $out/bin/memrium-session
    mkdir -p $out/share/wayland-sessions
    cat > $out/share/wayland-sessions/memrium-de.desktop <<DESKTOP
    [Desktop Entry]
    Name=Memrium
    Comment=Configurable Wayland desktop
    Exec=$out/bin/memrium-session
    Type=Application
    DesktopNames=Memrium
    DESKTOP

    # the desktop widgets that are programs of their own: what the shell reads to offer and start them
    mkdir -p $out/share/memrium/widgets
    cp widgets/manifests/*.toml $out/share/memrium/widgets/

    # the styles of the controls, as files: more can be put beside them or in ~/.local/share/memrium/styles
    mkdir -p $out/share/memrium/styles
    cp chebrium/styles/*.css chebrium/assets/memrium.css $out/share/memrium/styles/

    # the portal backend (file dialogs, screen sharing): xdg-desktop-portal finds it by its .portal file, the bus starts it on demand
    install -Dm644 session/portal/memrium.portal $out/share/xdg-desktop-portal/portals/memrium.portal
    mkdir -p $out/share/dbus-1/services
    sed "s|@BIN@|$out/bin|" session/portal/org.freedesktop.impl.portal.desktop.memrium.service.in \
      > $out/share/dbus-1/services/org.freedesktop.impl.portal.desktop.memrium.service

    # org.freedesktop.FileManager1 ("Show in folder", "Properties" of other programs): the bus starts the small service on demand
    sed "s|@BIN@|$out/bin|" session/filemanager/org.freedesktop.FileManager1.service.in \
      > $out/share/dbus-1/services/org.freedesktop.FileManager1.service

    # Files as the program that opens folders
    mkdir -p $out/share/applications
    cat > $out/share/applications/memrium-files.desktop <<DESKTOP
    [Desktop Entry]
    Name=Memrium Files
    Comment=Browse files and folders
    Exec=$out/bin/memrium_files %U
    Icon=system-file-manager
    Terminal=false
    Type=Application
    Categories=System;FileManager;
    MimeType=inode/directory;
    StartupWMClass=memrium-files
    DESKTOP

    # Myelin opens its notes that were given away (`.myelmd`): their type, and the program that is the one for it
    install -Dm644 session/myelin-mime.xml $out/share/mime/packages/memrium-myelin.xml
    cat > $out/share/applications/memrium-myelin.desktop <<DESKTOP
    [Desktop Entry]
    Name=Memrium Myelin
    Comment=Notes in Markdown
    Exec=$out/bin/memrium_myelin %f
    Icon=memrium-myelin
    Terminal=false
    Type=Application
    Categories=Office;Utility;
    MimeType=text/x-myelin-note;
    StartupWMClass=memrium-myelin
    DESKTOP

    for f in $out/bin/memrium_*; do
      wrapProgram "$f" \
        --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath libs} \
        --suffix PATH : ${lib.makeBinPath tools} \
        --set-default XKB_CONFIG_ROOT ${xkeyboard_config}/etc/X11/xkb \
        --set-default MEMRIUM_LIBMPV ${mpv-unwrapped}/lib/libmpv.so.2 \
        --set-default MEMRIUM_ONNXRUNTIME ${onnxruntime}/lib/libonnxruntime.so \
        --set-default MEMRIUM_RNNOISE ${lib.getOutput "ladspa" rnnoise-plugin}/lib/ladspa/librnnoise_ladspa.so
    done
  '';

  passthru.providedSessions = [ "memrium-de" ];

  meta = {
    description = "Memrium: a configurable Wayland desktop with a glass look, its own toolkit and apps";
    mainProgram = "memrium_compositor";
    license = with lib.licenses; [ gpl3Plus mpl20 ];
    platforms = lib.platforms.linux;
  };
}
