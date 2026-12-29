//! What anybody on a computer's network sees: every packet that goes in and out of it.
//! A file for tcpdump and Wireshark, but tcpdump itself wants to become another user, and
//! there is none in here.

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::FromRawFd;
use std::path::Path;

use anyhow::Result;

use crate::peer::unix_ms;

/// Until it is killed.
pub fn record(to: &Path) -> Result<()> {
    let all = i32::from((libc::ETH_P_ALL as u16).to_be());
    let packets = unsafe { libc::socket(libc::AF_PACKET, libc::SOCK_RAW, all) };
    if packets < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let mut packets = unsafe { File::from_raw_fd(packets) };
    let mut to = File::create(to)?;
    // Microseconds, version 2.4, whole packets, Ethernet.
    for word in [0xa1b2_c3d4, 0x0004_0002, 0, 0, 1 << 16, 1u32] {
        to.write_all(&word.to_le_bytes())?;
    }
    let mut packet = vec![0; 1 << 16];
    loop {
        // A network that goes down meanwhile is an error once.
        if let Ok(n) = packets.read(&mut packet) {
            let now = unix_ms();
            let (secs, micros, n32) = (now / 1000, now % 1000 * 1000, n as u64);
            for word in [secs, micros, n32, n32] {
                to.write_all(&(word as u32).to_le_bytes())?;
            }
            to.write_all(&packet[..n])?;
        }
    }
}
