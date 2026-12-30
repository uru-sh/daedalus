# The readers' side of every VPN exit. An exit (`providers/vpn`) makes its own
# side of its private links: one for its pages, one for its control server, one
# for the metrics, one to the database and one to the file store if it uses
# them. This attaches who is at the other end, one internal link per role, so no
# default route moves. Who that is says its own folder. The control link's
# reader is `fleet.vpnControlReader`, attached by who reads it.
{ config, lib, ... }:
let
  cfg = config.fleet.vpnLinks;
  inherit (config.fleet) allocations vpnEgress;
  exits = cfg.first ++ lib.subtractLists cfg.first (lib.attrNames vpnEgress);
  # The kinds of link an exit has by itself; what else reads one adds its own.
  roles = {
    proxy = e: e.proxyPorts != [ ];
    control = _: true;
    metrics = _: true;
    pg = e: e.databaseLink;
  }
  // lib.mapAttrs (_: reader: reader.uses) (removeAttrs cfg.readers known);
  links =
    role:
    map (exit: "${exit}-${role}") (
      lib.filter (
        exit: vpnEgress ? ${exit} && vpnEgress.${exit}.bridged && roles.${role} vpnEgress.${exit}
      ) exits
    );
  known = [
    "proxy"
    "control"
    "metrics"
    "pg"
  ];
  all = lib.concatMap links (known ++ lib.subtractLists known (lib.attrNames cfg.readers));
in
{
  options.fleet.vpnLinks = {
    enable = lib.mkEnableOption "the readers' side of every VPN exit's private links";
    first = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      description = "Exits whose links go first, in this order: a host keeps the order its running containers have.";
    };
    readers = lib.mkOption {
      type = lib.types.attrsOf (
        lib.types.submodule {
          options = {
            run = lib.mkOption {
              type = lib.types.str;
              description = "The container at the other end.";
            };
            peer = lib.mkOption {
              type = lib.types.str;
              default = "reader";
              description = "Its name in the ledger, after the link's.";
            };
            uses = lib.mkOption {
              type = lib.types.functionTo lib.types.bool;
              default = _: true;
              description = "Which exits have such a link, from the row in `fleet.vpnEgress`. For a kind an exit does not have by itself.";
            };
          };
        }
      );
      default = { };
      description = "Who is at the other end of each kind of link.";
    };
  };

  config = lib.mkIf cfg.enable {
    fleet.bridgeSubnets = lib.genAttrs all (link: allocations.subnets.${link});
    fleet.internalBridges = all;
    fleet.networkRuns = lib.mapAttrs' (
      role: reader:
      lib.nameValuePair reader.run {
        attachments = lib.mkOrder 1600 (
          map (link: "${link}:ip=${allocations.peer link reader.peer}") (links role)
        );
      }
    ) cfg.readers;
  };
}
