# The name of a download that is made from a lock file, with the file's own
# fingerprint in it. Nix looks for such a download by its name and hash alone:
# with this, a changed lock never finds the old copy, and a hash that did not
# move with it fails at once, on every computer.
name: lock: "${name}-${builtins.substring 0 12 (builtins.hashFile "sha256" lock)}"
