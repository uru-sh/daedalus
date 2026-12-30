{
  imports = [ ./proton-bridge.nix ];
  # Here, not in the code: the number is taken while the app is off, too.
  fleet.userNumbers.proton-bridge = 2001;
}
