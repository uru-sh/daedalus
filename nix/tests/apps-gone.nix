# What an app whose folder is gone leaves (platform/apps-gone.nix): the script
# run in the sandbox (apps-gone.sh), and what a real host tells it.
{ pkgs, host }:
let
  unit = host.config.systemd.services.apps-gone;
in
pkgs.runCommand "apps-gone" { nativeBuildInputs = [ pkgs.shellcheck ]; } ''
  shellcheck -s bash ${../platform/assets/apps-gone.sh} ${./apps-gone.sh}
  bash ${./apps-gone.sh} ${../platform/assets/apps-gone.sh}
  # What it is told of is of an app that is known, on or off.
  test -s ${unit.environment.HAS}
  cut -f1 ${unit.environment.HAS} | sort -u | while read -r app; do
    grep -qxF "$app" ${unit.environment.APPS}
  done
  touch $out
''
