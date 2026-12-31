# A computer (machines-vm.nix) that runs the agent as an older release had it,
# for as long as /var/lib/older is there; without that file, today's.
{
  pkgs,
  agent,
  version,
  sha256,
}:
let
  inherit (pkgs) lib;
  names = lib.importJSON ../../agent/names/names.json;
  before = pkgs.fetchurl {
    url = "https://github.com/${names.repo}/releases/download/agent-v${version}/daedalus-agent-x86_64-unknown-linux-musl";
    inherit sha256;
  };
  either = pkgs.writeShellScriptBin "daedalus-agent" ''
    [ -e /var/lib/older ] || exec ${lib.getExe' agent "daedalus-agent"} "$@"
    install -Dm755 ${before} /run/older/daedalus-agent
    exec /run/older/daedalus-agent "$@"
  '';
in
{
  environment.systemPackages = [ (lib.hiPrio either) ];
  systemd = {
    tmpfiles.rules = [ "f /var/lib/older 0644 root root -" ];
    services.agent.serviceConfig.ExecStart = lib.mkForce "${lib.getExe either} run";
  };
}
