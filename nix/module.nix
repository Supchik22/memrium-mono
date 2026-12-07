# NixOS module: adds the Memrium session to the login screen.
#   imports = [ memrium.nixosModules.default ];   programs.memrium.enable = true;
self: { config, lib, pkgs, ... }:
let cfg = config.programs.memrium; in
{
  options.programs.memrium = {
    enable = lib.mkEnableOption "the Memrium desktop session";
    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      description = "The Memrium build to use.";
    };
  };

  config = lib.mkIf cfg.enable {
    environment.systemPackages = [ cfg.package pkgs.wl-clipboard ];
    services.displayManager.sessionPackages = [ cfg.package ];
    # a seat to take (logind), the GPU stack and the portals programs ask for
    security.polkit.enable = true;
    hardware.graphics.enable = true;
    services.dbus.enable = true;
    xdg.portal.enable = true;
    # file dialogs are Memrium Files; the rest of the portals stay with the GTK backend
    xdg.portal.extraPortals = [ cfg.package pkgs.xdg-desktop-portal-gtk ];
    xdg.portal.config.Memrium = {
      default = [ "gtk" ];
      "org.freedesktop.impl.portal.FileChooser" = [ "memrium" ];
      "org.freedesktop.impl.portal.ScreenCast" = [ "memrium" ];
    };
    services.dbus.packages = [ cfg.package ];
    # Settings > Power & Battery can switch the dedicated NVIDIA card off (unload the driver, remove it from the PCI bus, so it
    # draws nothing) and on again. Only these two units are open to the person at the seat; the script refuses while a program uses the card.
    # Settings and the battery's card choose how the battery is charged (the kernel's charge_types); one unit per way, and
    # removable drives are mounted by the session's agent through UDisks.
    services.udisks2.enable = lib.mkDefault true;
    systemd.services = let
      chargeKinds = [ "Standard" "Fast" "Long_Life" ];
      charge = pkgs.writeShellScript "memrium-charge" ''
        for f in /sys/class/power_supply/*/charge_types; do
          [ -e "$f" ] && echo "$1" > "$f"
        done
      '';
      script = pkgs.writeShellScript "memrium-dgpu" ''
        export PATH=${lib.makeBinPath [ pkgs.coreutils pkgs.gnugrep pkgs.kmod pkgs.psmisc pkgs.systemd ]}
        state=/run/memrium-dgpu
        fail() { echo "error: $1" > $state; chmod 644 $state; echo "$1" >&2; exit 1; }
        card() {
          for d in /sys/bus/pci/devices/*; do
            [ "$(cat $d/vendor)" = 0x10de ] && case "$(cat $d/class)" in 0x03*) basename $d; return;; esac
          done
        }
        case "$1" in
        off)
          dev=$(card); [ -n "$dev" ] || fail "no NVIDIA card"
          if fuser /dev/nvidia[0-9]* >/dev/null 2>&1; then
            fail "a program is using the NVIDIA card"
          fi
          systemctl stop nvidia-persistenced.service 2>/dev/null || true
          modprobe -r nvidia_uvm nvidia_drm nvidia_modeset nvidia 2>/dev/null || fail "the NVIDIA driver is busy"
          slot=''${dev%.*}
          for f in /sys/bus/pci/devices/$slot.*; do echo 1 > $f/remove; done
          echo "off $dev" > $state; chmod 644 $state
          ;;
        on)
          echo 1 > /sys/bus/pci/rescan
          sleep 1
          modprobe nvidia 2>/dev/null || true
          systemctl start nvidia-persistenced.service 2>/dev/null || true
          rm -f $state
          ;;
        esac
      '';
      unit = what: { description = "Switch the dedicated NVIDIA card ${what}"; serviceConfig = { Type = "oneshot"; ExecStart = "${script} ${what}"; }; };
    in {
      memrium-dgpu-off = unit "off";
      memrium-dgpu-on = unit "on";
    } // builtins.listToAttrs (map (kind: {
      name = "memrium-charge-${lib.replaceStrings [ "_" ] [ "-" ] (lib.toLower kind)}";
      value = {
        description = "Charge the battery the ${kind} way";
        serviceConfig = { Type = "oneshot"; ExecStart = "${charge} ${kind}"; };
      };
    }) chargeKinds);
    security.polkit.extraConfig = ''
      polkit.addRule(function(action, subject) {
        if (action.id == "org.freedesktop.systemd1.manage-units" && subject.local && subject.active &&
            ["memrium-dgpu-off.service", "memrium-dgpu-on.service", "memrium-charge-standard.service",
             "memrium-charge-fast.service", "memrium-charge-long-life.service"].indexOf(action.lookup("unit")) >= 0)
          return polkit.Result.YES;
      });
    '';
    # folders open in Memrium Files
    xdg.mime.defaultApplications."inode/directory" = "memrium-files.desktop";
  };
}
