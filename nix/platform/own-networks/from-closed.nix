# For a rule of the door: the visit is from one of these networks, each
# `10.1.2.0/24`. The scripts' test asks a real Traefik with it.
subnets:
let
  at = subnet: n: "${builtins.head (builtins.match "(.*)\\.[0-9]+/24" subnet)}.${toString n}";
  # What comes in by a port of this computer has the door's own address or the
  # network's first one, on whichever network podman takes.
  from = s: "(ClientIP(`${s}`) && !ClientIP(`${at s 254}`) && !ClientIP(`${at s 1}`))";
in
# Every network has these too, and an app finds the door's by asking around.
# Nobody else comes from one.
builtins.concatStringsSep " || " (map from subnets ++ [ "ClientIP(`fe80::/10`)" ])
