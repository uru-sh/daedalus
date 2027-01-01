# The way in from the internet on a Debian: `cloudflared` under the agent, with
# the home closed to it. A container cannot show that: the wall is the
# system's own and needs a real one.
#
# The maker's program is started once as it is, to see that it lives in the
# room it is given. Then a pretend one (pretend.go) stands in its place, which
# tries every way into the home and writes down how each ended, and once takes
# more memory than it gets. The internet is
# a pretend one too: a second network inside the computer, with the address of
# a public name server. Cloudflare is there as well (cloud.go): what somebody
# asks of an address comes down the line that the program holds, and so to the
# agent's own front and to an app.
#
# Then the computer keeps a home with an owner, who opens and closes addresses
# through the calls of its page: signed in with Cloudflare, cut off at each
# step, without the internet, and with what somebody else has in the account.
#
# Not a flake check (no VM builds in CI):
# `nix build --no-link .#vmtest-way-in-internet -L`.
{ pkgs, agent }:
let
  inherit (pkgs) lib;
  disk = import ../remove-vm/debian.nix { inherit pkgs; };
  images = import ../parts-vm-image.nix { inherit pkgs; };
  said = lib.mapAttrsToList (k: v: "${k} = ${builtins.toJSON "${v}"}\n");
  # Two apps that each answer with a page, in folders as a person puts them.
  folder =
    id:
    let
      # Its one thing and its one run have its name.
      app = {
        version = 6;
        inherit id;
        name = lib.toSentenceCase id;
        about = "Shows a page.";
        category = "household";
        things.${id} = {
          from = {
            kind = "image";
            at = "example.org/part";
          };
          source = {
            kind = "image";
            at = "example.org/part";
          };
        };
        runs.${id} = {
          internet = false;
          arguments = [ "page" ];
          memoryMb = 64;
        };
        addresses.web = {
          run = id;
          port = 8080;
          health = "/";
          signIn = "home";
        };
      };
      versions = {
        format = 1;
        things.${id} = {
          version = "1";
          builds.linux-x64 = {
            digest = "sha256:${lib.last (lib.splitString "@sha256:" images.plain.reference)}";
            size = 5000000;
          };
        };
      };
    in
    ''
      mkdir -p $out/${id}
      cp ${pkgs.writeText "app.json" (builtins.toJSON app)} $out/${id}/app.json
      cp ${pkgs.writeText "versions.json" (builtins.toJSON versions)} $out/${id}/versions.json
      cp ${../folder-run/shelf/icon.svg} $out/${id}/icon.svg
    '';
  folders = pkgs.runCommand "folders" { } (
    lib.concatMapStrings folder [
      "board"
      "shelf"
    ]
  );
  # What the pretend internet says it is, and who this computer believes.
  certificate = pkgs.runCommand "certificate" { nativeBuildInputs = [ pkgs.openssl ]; } ''
    mkdir $out
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 3650 \
      -subj "/CN=Test" -keyout ca.key -out $out/ca.pem
    openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes \
      -subj "/CN=pretend" -keyout $out/key.pem -out request.pem
    echo "subjectAltName=DNS:api.cloudflare.com,DNS:dash.cloudflare.com,DNS:github.com,DNS:*.example.org" >extra
    openssl x509 -req -in request.pem -CA $out/ca.pem -CAkey ca.key -days 3650 \
      -extfile extra -out $out/cert.pem
  '';
  release = (lib.importJSON ../../tested/list.json).things.way-in;
  real = pkgs.fetchurl {
    # Its maker's file has the name of the folder it is in (node/way_in/bring.rs).
    url = "${release.from}${builtins.elemAt (lib.splitString "/" release.from) 4}-linux-amd64";
    hash = release.builds.linux-x64.digest;
  };
  pretend =
    pkgs.runCommand "pretend-way-in"
      {
        nativeBuildInputs = [ pkgs.go ];
        CGO_ENABLED = 0;
      }
      ''
        export HOME=$TMPDIR
        cp ${./pretend.go} main.go
        cp ${./cloud.go} cloud.go
        go vet main.go cloud.go
        go build -o $out main.go cloud.go
      '';
  # Beside the program lies which one it is (node/way_in/bring.rs): with
  # this the agent takes the one that is there, and asks nobody for it.
  note =
    program:
    pkgs.runCommand "program.json" { nativeBuildInputs = [ pkgs.jq ]; } ''
      jq -n --slurpfile r ${pkgs.writeText "release.json" (builtins.toJSON release)} \
        --arg sha256 "$(sha256sum < ${program} | cut -d' ' -f1)" \
        '{release: $r[0], sha256: $sha256}' > $out
    '';
in
pkgs.testers.runNixOSTest {
  name = "way-in-internet";
  skipTypeCheck = true;
  skipLint = true;
  # The one computer is no NixOS: the script starts it itself.
  nodes = { };
  testScript =
    lib.concatStrings (
      said {
        QEMU = "${pkgs.qemu_test}/bin";
        DISK = "${disk}/disk-image.qcow2";
        KERNEL = "${disk}/kernel";
        INITRD = "${disk}/initrd";
        AGENT = lib.getExe' agent "daedalus-agent";
        REAL = real;
        REAL_NOTE = note real;
        PRETEND = pretend;
        PRETEND_NOTE = note pretend;
        FOLDERS = folders;
        CERTIFICATE = certificate;
      }
      ++ said images.beside
    )
    + builtins.readFile ./test.py;
}
