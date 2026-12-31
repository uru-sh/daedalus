# The further VPN exits of a home: each row `vpn-<name>` under `exits` in its
# site/network.json is one, and without such a row there is none. The exits a
# module owns keep that module's names and folders.
#
# A row has `vault` (the same name), `keyExpiry` and `reminderDates`. Reserve
# the subnets <id>-uplink, <id>-control and <id>-metrics, an `.exit` address on
# each, a `.reader` on control and metrics. Its key is
# site/vault/modules/<id>/wg0.conf.sops: put it there first. On renewal replace
# that file and both dates together. `fleet.vpnLinks.enable` attaches the
# readers. Such an exit has no tenant and nothing of the host by itself.
#
# mkHost gives the file: which options a module sets may not depend on
# `config`, or the evaluation never ends.
network:
{
  config,
  lib,
  pkgs,
  mkRootlessContainer,
  ...
}:
let
  inherit
    (import ./. {
      inherit
        config
        lib
        pkgs
        mkRootlessContainer
        ;
    })
    exit
    ;
  ledger = (import ../../platform/lib/allocations.nix { inherit lib; }).read (
    builtins.readFile network
  );
  rows = lib.filterAttrs (name: _: lib.hasPrefix "vpn-" name) (
    lib.optionalAttrs (builtins.pathExists network) ledger.exits
  );
in
{
  config = lib.mkMerge (
    lib.mapAttrsToList (
      name: row:
      assert lib.assertMsg (
        row.vault == name
      ) "site/network.json exits.${name}: its vault must have the same name";
      lib.mkMerge [
        (exit name {
          profile = {
            inherit (config.fleet.gluetun) authConfig;
            stateRoot = "${config.fleet.stateRoot}/vpn/${name}";
            subject = "VPN (${name})";
            runbookPath = "nix/providers/vpn/exits.nix";
          };
        })
        {
          fleet.site.imagePinAliases = {
            ${name} = "gluetun";
            "${name}-exporter" = "gluetun-exporter";
          };
          fleet.logStacks.${name} = [
            name
            "${name}-exporter"
          ];
        }
      ]
    ) rows
  );
}
