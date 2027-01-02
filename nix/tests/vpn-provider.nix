{ pkgs }:
let
  inherit (pkgs) lib;
  ids = map (i: "vpn-${toString i}") (lib.range 1 10);
  rows = lib.genAttrs ids (id: {
    vault = id;
    keyExpiry = "2028-02-29";
    reminderDates = [ "2028-02-22" ];
  });
  provider = import ../providers/vpn {
    inherit pkgs lib;
    mkRootlessContainer = lib.id;
    config.fleet = {
      site.moduleVault = "/fixture";
      allocations = {
        exits = rows;
        bindings = { };
      };
    };
  };
  profile = id: {
    authConfig = "/fixture/policy";
    stateRoot = "/state/${id}";
    subject = id;
    runbookPath = "/fixture/runbook";
  };
  check =
    id:
    let
      plan = provider.exit id { profile = profile id; };
      instance = lib.last plan.contents;
      runs = instance.virtualisation.oci-containers.containers;
    in
    runs."${id}-exporter".join == id
    && instance.sops.secrets."${id}-wg0".sopsFile == "/fixture/${id}/wg0.conf.sops";
in
assert lib.all check ids;
true
