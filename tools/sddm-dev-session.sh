#!/bin/sh
# Add a "Memrium (dev)" entry to the login screen (SDDM) that starts this checkout's cargo build (target/release), exactly
# like session/start-tty.sh does from a text console. The old "Memrium" entry (the installed copy) stays as a fallback.
#
#   sudo tools/sddm-dev-session.sh
#
# Only a small .desktop file is added to the system: the Memrium package itself is not rebuilt.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
etc=/etc/nixos
mod="$etc/memrium-dev-session.nix"

[ "$(id -u)" = 0 ] || { echo "run with sudo" >&2; exit 1; }
[ -x "$here/target/release/memrium_compositor" ] || { echo "build first: nix-shell --run 'cargo build --release'" >&2; exit 1; }

cat > "$mod" <<EOF
# Written by $here/tools/sddm-dev-session.sh
{ pkgs, ... }:
{
  services.displayManager.sessionPackages = [
    ((pkgs.writeTextDir "share/wayland-sessions/memrium-dev.desktop" ''
      [Desktop Entry]
      Name=Memrium (dev)
      Comment=Memrium from the cargo build in $here
      Exec=$here/session/start-dm.sh
      Type=Application
      DesktopNames=Memrium
    '').overrideAttrs (_: { passthru.providedSessions = [ "memrium-dev" ]; }))
  ];
}
EOF

if ! grep -q 'memrium-dev-session.nix' "$etc/flake.nix"; then
    cp "$etc/flake.nix" "$etc/flake.nix.before-dev-session"
    sed -i 's|        ./configuration.nix|        ./configuration.nix\n        ./memrium-dev-session.nix|' "$etc/flake.nix"
fi
grep -q 'memrium-dev-session.nix' "$etc/flake.nix" || { echo "could not add the module to $etc/flake.nix" >&2; exit 1; }

nixos-rebuild switch --flake "$etc#nixos"
echo "done: log out and pick \"Memrium (dev)\" in SDDM; the log goes to ~/memrium-session.log"
