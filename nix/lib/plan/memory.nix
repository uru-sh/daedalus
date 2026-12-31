# What podman is told of a container's memory, from the host's own `config`:
# `--memory-swap` is memory and swap together, as in
# agent/src/node/containers/render.rs. Where all that swaps is compressed
# memory it is half as much again; else nothing of it is swapped.
{ zramSwap, swapDevices, ... }:
{
  memoryMb,
  swapMb ? memoryMb + (if zramSwap.enable && swapDevices == [ ] then memoryMb / 2 else 0),
  ...
}:
[
  "--memory=${toString memoryMb}m"
  "--memory-swap=${toString swapMb}m"
]
