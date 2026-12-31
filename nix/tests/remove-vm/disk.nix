# A Debian and an Ubuntu as a person has them, with podman, and the door a test
# comes in by. No NixOS: a NixOS has its apps and Daedalus from its own
# configuration, and neither is put on or taken off by a command there.
{ pkgs }:
let
  packages = [
    "systemd"
    "systemd-sysv"
    "init"
    "udev"
    "libpam-systemd"
    "dbus"
    "dbus-user-session"
    "sudo"
    "kmod"
    "iproute2"
    "nftables"
    "procps"
    "podman"
    "uidmap"
    "passt"
    "netavark"
    "aardvark-dns"
    "crun"
    "conmon"
    "initramfs-tools"
  ];
  # A step of its own, so that a change here does not install the system again.
  with-a-person =
    name: image:
    pkgs.vmTools.runInLinuxVM (
      pkgs.runCommand "${name}-of-a-person"
        {
          memSize = 1024;
          preVM = ''
            mkdir -p $out
            diskImage=$out/disk-image.qcow2
            cp --no-preserve=mode ${image}/disk-image.qcow2 $diskImage
          '';
        }
        ''
          mkdir /mnt
          ${pkgs.util-linux}/bin/mount /dev/vda /mnt
          for d in proc dev sys; do
            ${pkgs.util-linux}/bin/mount --rbind /$d /mnt/$d
          done
          cp ${./setup.sh} /mnt/setup.sh
          PATH=/usr/bin:/bin:/usr/sbin:/sbin ${pkgs.coreutils}/bin/chroot /mnt /bin/sh /setup.sh
          rm /mnt/setup.sh
          cp /mnt/boot/vmlinuz-* $out/kernel
          cp /mnt/boot/initrd.img-* $out/initrd
          ${pkgs.util-linux}/bin/umount -R /mnt
        ''
    );
  # The two long-lived ones that people have.
  ubuntu-of =
    name: release:
    with-a-person name (
      pkgs.vmTools.diskImageFuns.${release} {
        size = 8192;
        # Its podman still needs these for a network. A person's Ubuntu has iptables,
        # and install.sh brings the others.
        extraPackages = packages ++ [
          "linux-image-virtual"
          "iptables"
          "slirp4netns"
          "catatonit"
        ];
      }
    );
in
{
  debian = with-a-person "debian" (
    pkgs.vmTools.diskImageFuns.debian13x86_64 {
      size = 8192;
      extraPackages = packages ++ [ "linux-image-amd64" ];
    }
  );
  ubuntu = ubuntu-of "ubuntu" "ubuntu2404x86_64";
  ubuntu-26 = ubuntu-of "ubuntu-26" "ubuntu2604x86_64";
}
