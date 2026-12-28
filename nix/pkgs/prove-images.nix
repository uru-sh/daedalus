# `nix run .#prove-images -- /etc/nixos .`: what this server has proven, into
# nix/tested/list.json. `podman` is the server's own, not pinned here.
{
  writeShellApplication,
  coreutils,
  curl,
  gawk,
  git,
  gnugrep,
  gnused,
  jq,
}:
writeShellApplication {
  name = "prove-images";
  runtimeInputs = [
    coreutils
    curl
    gawk
    git
    gnugrep
    gnused
    jq
  ];
  text = builtins.readFile ../tested/prove.sh;
}
