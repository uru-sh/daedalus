# "Run it on studio" while studio still has agent 0.51.0, as it was released
# (Daedalus 1.0 card 18.6): it is told in the words it knows, and the home
# writes down where the app lives. Then studio is updated, with the app on it.
#
# Not a flake check (no VM builds in CI). Run it by hand:
# `nix build --no-link .#vmtest-put-app-older -L`.
args:
import ./put-app-vm.nix (
  args
  // {
    name = "put-app-older";
    asks = ./put-app-older-vm.py;
    app = ./older-app-on-studio.py;
    images = image: [ (image "myspeed" "sha256-zIjRnB0g9kGwFuwwpDJ5L3yg4psmbbtTUZPkkFV/ccI=") ];
    more.studio = import ./older-agent.nix {
      inherit (args) pkgs agent;
      version = "0.51.0";
      sha256 = "53bcd6797e3d0fdc87c9da3b114b8c9aa1656ab5023b13f8da3435e71571ac16";
    };
  }
)
