#!/bin/sh
# Put Memrium on this NixOS machine through a flake, with one command:
#     sudo ./install.sh
# It copies this checkout (without target/) to /etc/nixos/memrium, makes /etc/nixos/flake.nix (your configuration.nix plus
# the Memrium module, nixpkgs pinned to the revision the system runs now, so nothing else is upgraded) and runs
# nixos-rebuild. Run it again after changing the sources. The first build takes about 12 minutes.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
etc=${ETC:-/etc/nixos}
host=${HOST_NAME:-$(hostname)}

if [ "$(id -u)" != 0 ] && [ -z "${ETC:-}" ]; then
    echo "run it with sudo: sudo $0" >&2
    exit 1
fi

# the sources, without the build output and screenshots (a flake input is copied to the store whole)
mkdir -p "$etc/memrium"
(cd "$here" && tar --exclude=./target --exclude='./target-*' --exclude=./link/target --exclude=./music/target --exclude=./android --exclude=./frames --exclude='./*.png' --exclude=./a.out --exclude=./result --exclude=./.git -cf - .) | (cd "$etc/memrium" && tar -xf -)

# the old non-flake way in configuration.nix would add the session a second time
if grep -q "session/nixos-session.nix" "$etc/configuration.nix"; then
    cp -n "$etc/configuration.nix" "$etc/configuration.nix.before-memrium"
    sed -i '\#session/nixos-session.nix#d' "$etc/configuration.nix"
    echo "removed the nixos-session.nix import from configuration.nix (copy: configuration.nix.before-memrium)"
fi

rev=$(nixos-version --revision 2>/dev/null || true)
if [ -n "$rev" ]; then nixpkgs="github:NixOS/nixpkgs/$rev"; else nixpkgs="github:NixOS/nixpkgs/nixos-unstable"; fi

if [ ! -e "$etc/flake.nix" ] || grep -q "memrium" "$etc/flake.nix"; then
    cat > "$etc/flake.nix" <<FLAKE
{
  description = "NixOS with the Memrium desktop";
  inputs.nixpkgs.url = "$nixpkgs";
  inputs.memrium.url = "path:$etc/memrium";
  inputs.memrium.inputs.nixpkgs.follows = "nixpkgs";

  outputs = { nixpkgs, memrium, ... }: {
    nixosConfigurations."$host" = nixpkgs.lib.nixosSystem {
      system = "$(uname -m)-linux";
      modules = [
        ./configuration.nix
        memrium.nixosModules.default
        { programs.memrium.enable = true; }
      ];
    };
  };
}
FLAKE
else
    echo "$etc/flake.nix exists and is not ours: add the memrium input and module to it by hand (see README)" >&2
    exit 1
fi

# flake inputs must be tracked by nothing: "path:" needs no git
nix_opts="--extra-experimental-features nix-command --extra-experimental-features flakes"
if [ -n "${ETC:-}" ]; then
    exec nixos-rebuild dry-build --flake "$etc#$host" --option experimental-features "nix-command flakes"
fi
# the sources were copied again, so the hash of the memrium input in flake.lock is old
nix $nix_opts flake update memrium --flake "$etc"
nixos-rebuild switch --flake "$etc#$host" --option experimental-features "nix-command flakes"
echo
echo "Done. Log out and pick \"Memrium\" in the session list."
