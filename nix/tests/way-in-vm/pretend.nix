# The maker's own `cloudflared`, a pretend one that stands in its place
# (pretend.go, cloud.go), and the note that lies beside either.
{ pkgs }:
let
  inherit (pkgs) lib;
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
{
  inherit real pretend note;
}
