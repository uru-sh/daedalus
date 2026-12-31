{
  imports = [ ./matrix.nix ];
  # Here, not in the code: the numbers are taken while the app is off, too.
  fleet.userNumbers = {
    matrix-whatsapp = 2011;
    matrix-status = 2012;
    matrix-linkedin = 2013;
    matrix-synapse = 2014;
    matrix-mcp = {
      number = 2015;
      containers = [
        "matrix-mcp"
        "matrix-mcp-linkedin"
      ];
    };
  };
}
