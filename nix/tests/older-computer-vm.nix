# A computer that still runs agent 0.50.0, the program as it was released, in a home
# on a server of today (Daedalus 1.0 card 18.3): the controller's own unit and
# `studio`, whose models the home asks at the door its gateway uses.
{
  pkgs,
  host,
  agent,
}:
let
  inherit (pkgs) lib;
  inherit (host) config;
  machines = import ./machines-vm.nix { inherit pkgs config agent; };
  older = import ./older-agent.nix {
    inherit pkgs agent;
    version = "0.50.0";
    sha256 = "f4fef84baa883e29af178dd92f3d6bcb1e36bc3a08a73d1006960c7541486bda";
  };
  gateway = 990;
in
pkgs.testers.runNixOSTest {
  name = "older-computer";
  skipTypeCheck = true;
  skipLint = true;
  nodes = {
    home = { nodes, ... }: {
      imports = [ machines.home ];
      # As its DNS says it.
      networking.extraHosts = "${nodes.studio.networking.primaryIPAddress} studio.${config.fleet.lanDomain}";
      environment = {
        systemPackages = [ pkgs.tcpdump ];
        # Settings of its own: the test gives a name to a model.
        etc."nixos/site".source = lib.mkForce "/var/lib/test-site";
      };
      users.users.gateway = {
        isSystemUser = true;
        group = "nogroup";
        uid = gateway;
      };
      systemd = {
        tmpfiles.rules = [
          "C+ /var/lib/test-site 0755 ${config.fleet.operator.user} users - ${../../example-host/site}"
          "Z /var/lib/test-site u+w - - -"
          "d /run/test-models 0710 ${config.fleet.operator.user} nogroup -"
        ];
        services.daedalus-controller.serviceConfig = {
          ReadWritePaths = [ "/run/test-models" ];
          EnvironmentFile = pkgs.writeText "home.env" ''
            DAEDALUS_MODELS_SOCKET=/run/test-models/models.sock
            DAEDALUS_MODELS_URL=http://models.test
            DAEDALUS_MODELS_UID=${toString gateway}
          '';
        };
      };
    };
    studio = {
      imports = [
        machines.computer
        older
      ];
      environment.systemPackages = [ pkgs.tcpdump ];
      # Stands in for Lemonade.
      systemd.services.model-server = {
        wantedBy = [ "multi-user.target" ];
        serviceConfig = {
          ExecStart = "${lib.getExe pkgs.nodejs} ${./first-minutes/model-server.mjs}";
          StateDirectory = "model-server";
        };
      };
    };
  };
  testScript =
    lib.concatStrings (
      lib.mapAttrsToList (k: v: "${k} = ${builtins.toJSON v}\n") {
        USER = config.fleet.operator.user;
        SITE = config.fleet.webApps.daedalus.hostname;
        REVISION = machines.revision;
        PORT = config.fleet.daedalus.controllerPort;
        KEYS = "${config.fleet.machineState}/controller";
        GATEWAY = gateway;
      }
    )
    + lib.concatMapStringsSep "\n\n" builtins.readFile [
      ./on-the-way.py
      ./home-and-studio.py
      ./older-computer-vm.py
    ];
}
