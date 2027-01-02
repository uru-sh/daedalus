# updates-plan — what the Rust updaters need from the host.
# Part of the daedalus stack (daedalus.nix holds the switch);
# never imports its siblings.
#
# The update queue, its runs and the computed lists live in the controller's
# store (agent store crate `ownership::updates`), and every
# update verb is driven by the machines in agent/updates:
# the root units call their host/*-run.sh helpers one effect at a time.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (import ./daedalus-lib.nix { inherit config lib pkgs; })
    verbsDir
    controllerDir
    ;
in
{
  config = lib.mkIf config.fleet.modules.daedalus.enable (
    lib.mkMerge [
      {
        # The maintenance drivers' journals (version, tools, engine).
        systemd.tmpfiles.rules = [ "d ${verbsDir}/maintenance 0700 root root 30d" ];
      }
      # The engine updater waits for the replacement controller's readiness
      # receipt (agent/src/service/controller.rs).
      {
        systemd.services.daedalus-controller.environment.DAEDALUS_ENGINE_READY =
          "${controllerDir}/engine-ready";
      }
    ]
  );
}
