//! Chapter 3 Hands-On Register, Bitmask, Endian & Layout Labs (Rust 2024, #![no_std])
//!
//! Run unit tests on host:
//!   rustc --edition 2024 --test ch03_registers_and_framing_labs.rs -o /tmp/ch03_labs && /tmp/ch03_labs
//! Verify #![no_std] compilation:
//!   rustc --edition 2024 --crate-type lib ch03_registers_and_framing_labs.rs -o /tmp/libch03.rlib

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
#![deny(warnings)]
#![deny(unused_must_use)]

use core::mem::{align_of, offset_of, size_of};

// ---------------------------------------------------------------------------
// Lab 3.1: Zero-Copy UART Framing + CRC-8 vs. XOR Checksum
// ---------------------------------------------------------------------------
pub fn crc8_ccitt(data: &[u8]) -> u8 {
    let mut crc: u8 = 0x00;
    for &byte in data {
        crc ^= byte;
        for _ in 0..8 {
            crc = if (crc & 0x80) != 0 {
                (crc << 1) ^ 0x07
            } else {
                crc << 1
            };
        }
    }
    crc
}

pub fn parse_robot_telemetry(packet: &[u8]) -> Result<&[u8], &'static str> {
    if packet.len() < 5 {
        return Err("Packet too short");
    }
    if packet.get(0..2) != Some(&[0xAA, 0x55][..]) {
        return Err("Invalid magic preamble header");
    }
    let payload_len = *packet.get(3).ok_or("Missing length")? as usize;
    if packet.len() < 4 + payload_len + 1 {
        return Err("Packet truncated: payload incomplete");
    }
    let body = packet.get(0..4 + payload_len).ok_or("Invalid body slice")?;
    let expected_xor = *packet.get(4 + payload_len).ok_or("Missing checksum")?;

    let mut calc: u8 = 0;
    for &b in body {
        calc ^= b;
    }
    if calc != expected_xor {
        return Err("Checksum mismatch");
    }
    packet.get(4..4 + payload_len).ok_or("Invalid payload slice")
}

// ---------------------------------------------------------------------------
// Lab 3.2: 24-Bit Sign Extension, Trailing Zeros, & Checked Shift
// ---------------------------------------------------------------------------
pub const fn sign_extend_24bit(raw_24bit: u32) -> i32 {
    ((raw_24bit << 8) as i32) >> 8
}

pub const fn lowest_pending_irq(pending_mask: u32) -> Option<u32> {
    if pending_mask == 0 {
        None
    } else {
        Some(pending_mask.trailing_zeros())
    }
}

pub const fn safe_shift_mask(bit: u32) -> Option<u32> {
    1_u32.checked_shl(bit)
}

// ---------------------------------------------------------------------------
// Lab 3.3: GPIO MODER Bitmasking, Atomic BSRR, & W1C Flag Clearing
// ---------------------------------------------------------------------------
pub const MODE_MASK_2BIT: u32 = 0b11;

pub fn set_pin_mode(moder_reg: &mut u32, pin: u8, mode: u32) {
    if pin > 15 {
        return;
    }
    let shift = (pin as u32) * 2;
    let clear_mask = !(MODE_MASK_2BIT << shift);
    let new_bits = (mode & MODE_MASK_2BIT) << shift;
    *moder_reg = (*moder_reg & clear_mask) | new_bits;
}

pub const fn bsrr_mask(pin: u8, high: bool) -> u32 {
    if pin > 15 {
        return 0;
    }
    if high {
        1_u32 << (pin as u32)
    } else {
        1_u32 << ((pin as u32) + 16)
    }
}

/// Simulates a Write-1-to-Clear (W1C) peripheral status register.
pub fn w1c_clear_flag(hw_sr: &mut u32, write_val: u32) {
    *hw_sr &= !write_val;
}

// ---------------------------------------------------------------------------
// Lab 3.4: Dual-Protocol Endianness Bridge (BE Sensor -> LE Telemetry)
// ---------------------------------------------------------------------------
const GYRO_SCALE_DPS_PER_LSB: f32 = 1.0_f32 / 131.0_f32;
const ACCEL_SCALE_G_PER_LSB: f32 = 1.0_f32 / 16384.0_f32;

pub fn encode_imu_telemetry(seq: u16, imu_bytes: &[u8]) -> Result<[u8; 10], &'static str> {
    if imu_bytes.len() < 4 {
        return Err("IMU buffer too short");
    }
    let raw_accel_z = i16::from_be_bytes([imu_bytes[0], imu_bytes[1]]);
    let raw_gyro_z = i16::from_be_bytes([imu_bytes[2], imu_bytes[3]]);

    let accel_z_g = (raw_accel_z as f32) * ACCEL_SCALE_G_PER_LSB;
    let gyro_z_dps = (raw_gyro_z as f32) * GYRO_SCALE_DPS_PER_LSB;

    let seq_b = seq.to_le_bytes();
    let acc_b = accel_z_g.to_le_bytes();
    let gyr_b = gyro_z_dps.to_le_bytes();

    Ok([
        seq_b[0], seq_b[1],
        acc_b[0], acc_b[1], acc_b[2], acc_b[3],
        gyr_b[0], gyr_b[1], gyr_b[2], gyr_b[3],
    ])
}

pub fn decode_imu_telemetry(frame: &[u8; 10]) -> (u16, f32, f32) {
    let seq = u16::from_le_bytes([frame[0], frame[1]]);
    let accel = f32::from_le_bytes([frame[2], frame[3], frame[4], frame[5]]);
    let gyro = f32::from_le_bytes([frame[6], frame[7], frame[8], frame[9]]);
    (seq, accel, gyro)
}

// ---------------------------------------------------------------------------
// Lab 3.5: Memory Layouts, `offset_of!`, `#[repr(transparent)]`, & Packed Copy
// ---------------------------------------------------------------------------
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DroneTelemetryFrame {
    pub sync_magic: [u8; 2],
    pub packet_id: u8,
    pub flags: u8,
    pub timestamp_ms: u32,
    pub pitch_mdeg: i16,
    pub roll_mdeg: i16,
}

const _: () = assert!(size_of::<DroneTelemetryFrame>() == 12);
const _: () = assert!(align_of::<DroneTelemetryFrame>() == 4);
const _: () = assert!(offset_of!(DroneTelemetryFrame, timestamp_ms) == 4);
const _: () = assert!(offset_of!(DroneTelemetryFrame, pitch_mdeg) == 8);
const _: () = assert!(offset_of!(DroneTelemetryFrame, roll_mdeg) == 10);

#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Millivolts(pub u16);

const _: () = assert!(size_of::<Millivolts>() == size_of::<u16>());
const _: () = assert!(align_of::<Millivolts>() == align_of::<u16>());

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct CompactGpsHeader {
    pub sync: u8,
    pub latitude_e7: i32,
}

const _: () = assert!(size_of::<CompactGpsHeader>() == 5);
const _: () = assert!(align_of::<CompactGpsHeader>() == 1);

pub fn read_gps_lat_safely(hdr: CompactGpsHeader) -> i32 {
    let lat: i32 = hdr.latitude_e7;
    lat
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lab_3_1_framing_and_crc_vs_xor() {
        let valid = [0xAA, 0x55, 0x01, 0x02, 0x64, 0xC8, 0x50];
        assert_eq!(parse_robot_telemetry(&valid), Ok(&[0x64, 0xC8][..]));

        let zero_payload = [0xAA, 0x55, 0x01, 0x00, 0xFE];
        assert_eq!(parse_robot_telemetry(&zero_payload), Ok(&[][..]));

        assert!(parse_robot_telemetry(&[0xAA, 0x55, 0x01, 0x04, 0x00]).is_err());

        // Swapped bytes defeat XOR, but CRC-8 catches the transposition:
        let a = [0xAA, 0x55, 0x01, 0x02, 0x64, 0xC8];
        let b = [0xAA, 0x55, 0x01, 0x02, 0xC8, 0x64];
        assert_ne!(crc8_ccitt(&a), crc8_ccitt(&b));
    }

    #[test]
    fn test_lab_3_2_bit_ops_and_sign_ext() {
        assert_eq!(sign_extend_24bit(0x00FF_FFFE), -2);
        assert_eq!(sign_extend_24bit(0x0080_0000), -8_388_608);
        assert_eq!(sign_extend_24bit(0x007F_FFFF), 8_388_607);
        assert_eq!(lowest_pending_irq(0b0010_1000), Some(3));
        assert_eq!(lowest_pending_irq(0), None);
        assert_eq!(safe_shift_mask(31), Some(0x8000_0000));
        assert_eq!(safe_shift_mask(32), None);
    }

    #[test]
    fn test_lab_3_3_registers_bsrr_w1c() {
        let mut moder: u32 = 0xA800_0000;
        set_pin_mode(&mut moder, 5, 0b01);
        set_pin_mode(&mut moder, 9, 0b10);
        set_pin_mode(&mut moder, 16, 0b11); // Out of range: no-op
        assert_eq!(moder, 0xA808_0400);

        assert_eq!(bsrr_mask(5, true), 1_u32 << 5);
        assert_eq!(bsrr_mask(5, false), 1_u32 << 21);

        let mut sr: u32 = 0b0010_0001;
        w1c_clear_flag(&mut sr, 1_u32 << 5);
        assert_eq!(sr, 0b0000_0001);
    }

    #[test]
    fn test_lab_3_4_endian_bridge() {
        // -16384 (-1.0 g) and -131 (-1.0 dps) in Big-Endian:
        let mut be = [0_u8; 4];
        be[0..2].copy_from_slice(&(-16384_i16).to_be_bytes());
        be[2..4].copy_from_slice(&(-131_i16).to_be_bytes());

        let frame = encode_imu_telemetry(42, &be).expect("valid frame");
        let (seq, accel, gyro) = decode_imu_telemetry(&frame);
        assert_eq!(seq, 42);
        assert!((accel - (-1.0_f32)).abs() < 1e-6);
        assert!((gyro - (-1.0_f32)).abs() < 1e-6);
        assert!(encode_imu_telemetry(1, &[0x00, 0x01]).is_err());
    }

    #[test]
    fn test_lab_3_5_packed_and_transparent() {
        let hdr = CompactGpsHeader { sync: 0xAA, latitude_e7: 286_139_000 };
        assert_eq!(read_gps_lat_safely(hdr), 286_139_000);
        let mv = Millivolts(3300);
        assert_eq!(mv.0, 3300);
    }
}
