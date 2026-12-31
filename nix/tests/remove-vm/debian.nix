# A Debian as a person has it, for a test that starts it itself (setup.sh): the
# disk, its kernel and its initrd in one folder.
{ pkgs }:
let
  debian = pkgs.vmTools.diskImageFuns.debian13x86_64 {
    size = 8192;
    extraPackages = [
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
      "linux-image-amd64"
    ];
  };
in
# What a person's computer has, and the door the test comes in by: a step of
# its own, so that a change here does not install Debian again.
pkgs.vmTools.runInLinuxVM (
  pkgs.runCommand "debian-of-a-person"
    {
      memSize = 1024;
      preVM = ''
        mkdir -p $out
        diskImage=$out/disk-image.qcow2
        cp --no-preserve=mode ${debian}/disk-image.qcow2 $diskImage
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
)
