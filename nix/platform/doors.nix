# What lets a person into this server from outside, in one place, and whether
# somebody is at home to repair it. Each app that is a way in says so in its own
# folder. While nobody is at home those apps keep their version: a daily job
# updates the others. A host's own tools (one that lands a change, say) read
# the same list to refuse what would stop a unit of it.
{ config, lib, ... }:
let
  cfg = config.fleet.doors;
in
{
  options.fleet.doors = {
    somebodyHome = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Somebody is at home and can repair the server at its own keyboard. False keeps the versions of `fleet.doors.apps`.";
    };
    apps = lib.mkOption {
      type = lib.types.attrsOf (
        lib.types.submodule {
          options.entry = lib.mkOption {
            type = lib.types.bool;
            default = false;
            description = "It is a way in by itself. False: another one needs it (the sign-in).";
          };
        }
      );
      default = { };
      description = "The apps a person comes in through, by container.";
    };
    units = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      description = "Every unit that must keep running for a person to come in, as shell patterns. What one of these needs is for the reader to find.";
    };
  };

  config.fleet = {
    doors.units = map (app: "podman-${app}.service") (lib.attrNames cfg.apps) ++ [
      "sshd*"
      "firewall.service"
      "nftables.service"
      "network-*"
      "systemd-networkd*"
      "dhcpcd.service"
      "user@*"
      "user-*.slice"
    ];
    imageUpdates = lib.mkIf (!cfg.somebodyHome) (
      lib.mapAttrs (_: _: { updatable = lib.mkForce false; }) cfg.apps
    );
  };
}
