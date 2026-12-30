# The addresses of a bridge nobody reserved any for: from its name alone, so they
# stay the same whatever else comes or goes (a rule names them, and a bridge
# that is there keeps its own). Two names can come to the same ones, one time in
# sixteen thousand: `met` says with whom, and the build stops there.
{ lib }:
let
  ip = address: lib.foldl' (sum: part: sum * 256 + lib.toInt part) 0 (lib.splitString "." address);
  power = n: lib.foldl' (x: _: x * 2) 1 (lib.genList (_: null) n);
  parse =
    subnet:
    let
      parts = lib.splitString "/" subnet;
    in
    {
      at = ip (lib.head parts);
      width = lib.toInt (lib.last parts);
    };
  overlap =
    a: b:
    let
      size = power (32 - lib.min a.width b.width);
    in
    a.at / size == b.at / size;
in
{
  of =
    name:
    let
      hash = builtins.hashString "sha256" name;
      byte = at: lib.fromHexString (lib.substring at 2 hash);
    in
    "10.${toString (128 + lib.mod (byte 0) 64)}.${toString (byte 2)}.0/24";
  # Who else is where `bridge` is: another bridge, or this computer's own network.
  met =
    config: bridge:
    let
      subnets = lib.filterAttrs (_: s: !lib.hasInfix ":" s) config.fleet.bridgeSubnets;
      here = lib.concatLists (
        lib.mapAttrsToList (
          name: i:
          map (a: {
            inherit name;
            value = "${a.address}/${toString a.prefixLength}";
          }) i.ipv4.addresses
        ) config.networking.interfaces
      );
      mine = parse subnets.${bridge};
    in
    map (o: o.name) (
      lib.filter (o: overlap mine (parse o.value)) (
        lib.attrsToList (removeAttrs subnets [ bridge ]) ++ here
      )
    );
  says = config: bridge: whose: with': {
    assertion = with' == [ ];
    message = "The network ${whose}, ${
      config.fleet.bridgeSubnets.${bridge}
    }, is another's too (${lib.concatStringsSep ", " with'}). Give it one of its own: fleet.bridgeSubnets.${lib.strings.escapeNixIdentifier bridge}.";
  };
}
