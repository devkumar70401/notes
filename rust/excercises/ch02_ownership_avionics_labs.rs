//! Chapter 2 Hands-On Avionics Ownership Labs (Rust 2024, #![no_std], NASA Power of 10)
//!
//! Run unit tests on host:
//!   rustc --edition 2024 --test ch02_ownership_avionics_labs.rs -o /tmp/ch02_labs && /tmp/ch02_labs
//! Verify #![no_std] compilation:
//!   rustc --edition 2024 --crate-type lib ch02_ownership_avionics_labs.rs -o /tmp/libch02.rlib

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
#![deny(warnings)]
#![deny(unused_must_use)]

use core::cell::Cell;
use core::sync::atomic::{AtomicBool, Ordering};

// ---------------------------------------------------------------------------
// Lab 2.1: Stack-Allocated Fixed-Capacity Telemetry Queue (Zero Heap)
// ---------------------------------------------------------------------------
pub struct BoundedTelemetryQueue<const N: usize> {
    buf: [i16; N],
    len: usize,
}

impl<const N: usize> BoundedTelemetryQueue<N> {
    pub const fn new() -> Self {
        Self { buf: [0; N], len: 0 }
    }

    pub fn push(&mut self, sample: i16) -> Result<(), ()> {
        let Some(slot) = self.buf.get_mut(self.len) else {
            return Err(());
        };
        *slot = sample;
        self.len += 1;
        Ok(())
    }

    pub fn as_slice(&self) -> &[i16] {
        &self.buf[..self.len]
    }
}

// ---------------------------------------------------------------------------
// Lab 2.2: Consuming `self` Typestate Motor Esc (Disarmed -> Armed -> Disarmed)
// ---------------------------------------------------------------------------
pub struct DisarmedEsc {
    pub channel: u8,
}

pub struct ArmedEsc {
    channel: u8,
    duty: u8,
}

impl DisarmedEsc {
    pub const fn new(channel: u8) -> Self {
        Self { channel }
    }

    pub fn arm(self) -> ArmedEsc {
        ArmedEsc { channel: self.channel, duty: 0 }
    }
}

impl ArmedEsc {
    pub fn set_duty(&mut self, duty: u8) {
        self.duty = duty;
    }

    pub fn current_duty(&self) -> u8 {
        self.duty
    }

    pub fn disarm(self) -> DisarmedEsc {
        DisarmedEsc { channel: self.channel }
    }
}

// ---------------------------------------------------------------------------
// Lab 2.3: Safe Flight Mixer (`is_inverted`, `saturating_*`, `split_at_mut`)
// ---------------------------------------------------------------------------
pub struct DroneState {
    pub pitch_deg: f32,
    pub roll_deg: f32,
}

pub struct MotorThrottles {
    pub front_left: u8,
    pub front_right: u8,
    pub rear_left: u8,
    pub rear_right: u8,
}

pub fn is_inverted(state: &DroneState) -> bool {
    !state.pitch_deg.is_finite()
        || !state.roll_deg.is_finite()
        || state.pitch_deg.abs() > 80.0_f32
        || state.roll_deg.abs() > 80.0_f32
}

pub fn calculate_flight_mix(state: &DroneState, motors: &mut MotorThrottles) {
    let pitch_trim: i16 = (state.pitch_deg * 2.0_f32) as i16;
    motors.front_left = 150_i16.saturating_sub(pitch_trim).clamp(0, 255) as u8;
    motors.front_right = 150_i16.saturating_sub(pitch_trim).clamp(0, 255) as u8;
    motors.rear_left = 150_i16.saturating_add(pitch_trim).clamp(0, 255) as u8;
    motors.rear_right = 150_i16.saturating_add(pitch_trim).clamp(0, 255) as u8;
}

pub fn split_dma_packet(buf: &mut [u8], mid: usize) -> Option<(&mut [u8], &mut [u8])> {
    if mid > buf.len() {
        return None;
    }
    Some(buf.split_at_mut(mid))
}

// ---------------------------------------------------------------------------
// Lab 2.4: Atomic Singleton `Peripherals::take()` + Zero-Panic `Cell` Counter
// ---------------------------------------------------------------------------
pub struct Peripherals {
    pub pa5_pin: u8,
}

static PERIPHERALS_TAKEN: AtomicBool = AtomicBool::new(false);

impl Peripherals {
    pub fn take() -> Option<Self> {
        if PERIPHERALS_TAKEN.swap(true, Ordering::AcqRel) {
            None
        } else {
            Some(Self { pa5_pin: 5 })
        }
    }
}

pub struct TelemetryStats {
    pub dropped_frames: Cell<u32>,
}

impl TelemetryStats {
    pub const fn new() -> Self {
        Self { dropped_frames: Cell::new(0) }
    }

    pub fn record_drop(&self) {
        self.dropped_frames.set(self.dropped_frames.get().saturating_add(1));
    }
}

// ---------------------------------------------------------------------------
// Lab 2.5: Zero-Copy Radio Packet Parser (`TelemetryFrame<'a>`)
// ---------------------------------------------------------------------------
#[derive(Debug, PartialEq)]
pub struct TelemetryFrame<'a> {
    pub packet_id: u8,
    pub payload: &'a [u8],
    pub checksum: u16,
}

impl<'a> TelemetryFrame<'a> {
    pub fn parse(raw_memory: &'a [u8]) -> Option<TelemetryFrame<'a>> {
        if raw_memory.len() < 5 || *raw_memory.first()? != 0x55 {
            return None;
        }
        let packet_id = *raw_memory.get(1)?;
        let payload_len = *raw_memory.get(2)? as usize;
        if raw_memory.len() < 3 + payload_len + 2 {
            return None;
        }
        let payload = raw_memory.get(3..3 + payload_len)?;
        let crc_offset = 3 + payload_len;
        let crc_bytes: [u8; 2] = raw_memory.get(crc_offset..crc_offset + 2)?.try_into().ok()?;
        let checksum = u16::from_le_bytes(crc_bytes);
        Some(TelemetryFrame { packet_id, payload, checksum })
    }
}

// ---------------------------------------------------------------------------
// Lab 2.6: `Copy` Sample vs. Move-Only Actuator & Safe `i16::MIN` Throttle
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImuSample {
    pub timestamp_ms: u32,
    pub pitch: i16,
    pub roll: i16,
    pub yaw: i16,
}

pub struct PwmMotorActuator {
    pub motor_channel: u8,
    pub current_duty: u16,
}

impl PwmMotorActuator {
    pub const fn new(channel: u8) -> Self {
        Self { motor_channel: channel, current_duty: 0 }
    }

    pub fn set_throttle(&mut self, duty: u16) {
        self.current_duty = duty;
    }
}

pub fn flight_control_tick(motor: &mut PwmMotorActuator, sample: ImuSample) {
    motor.set_throttle(sample.pitch.unsigned_abs().saturating_mul(10));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lab_2_1_bounded_queue() {
        let mut q = BoundedTelemetryQueue::<2>::new();
        assert_eq!(q.push(10), Ok(()));
        assert_eq!(q.push(-20), Ok(()));
        assert_eq!(q.push(30), Err(()));
        assert_eq!(q.as_slice(), &[10, -20]);
    }

    #[test]
    fn test_lab_2_2_consuming_typestate() {
        let disarmed = DisarmedEsc::new(1);
        let mut armed = disarmed.arm();
        armed.set_duty(180);
        assert_eq!(armed.current_duty(), 180);
        let back = armed.disarm();
        assert_eq!(back.channel, 1);
    }

    #[test]
    fn test_lab_2_3_mixer_safety_and_split() {
        assert!(is_inverted(&DroneState { pitch_deg: f32::NAN, roll_deg: 0.0 }));
        let mut motors = MotorThrottles { front_left: 0, front_right: 0, rear_left: 0, rear_right: 0 };
        calculate_flight_mix(&DroneState { pitch_deg: -20_000.0, roll_deg: 0.0 }, &mut motors);
        assert_eq!(motors.front_left, 255);
        assert_eq!(motors.rear_left, 0);

        let mut dma = [1_u8, 2, 3, 4];
        let (tx, rx) = split_dma_packet(&mut dma, 2).expect("valid split");
        tx[0] = 9;
        rx[1] = 8;
        assert_eq!(dma, [9, 2, 3, 8]);
        assert!(split_dma_packet(&mut dma, 5).is_none());
    }

    #[test]
    fn test_lab_2_4_singleton_and_cell() {
        assert!(Peripherals::take().is_some());
        assert!(Peripherals::take().is_none());
        let stats = TelemetryStats::new();
        stats.record_drop();
        stats.record_drop();
        assert_eq!(stats.dropped_frames.get(), 2);
    }

    #[test]
    fn test_lab_2_5_zero_copy_frame() {
        let raw = [0x55_u8, 0x01, 0x04, 0x10, 0x20, 0x30, 0x40, 0xEF, 0xBE];
        let parsed = TelemetryFrame::parse(&raw).expect("valid frame");
        assert_eq!(parsed.packet_id, 0x01);
        assert_eq!(parsed.payload, &[0x10, 0x20, 0x30, 0x40]);
        assert_eq!(parsed.checksum, 0xBEEF);

        let zero_len = [0x55_u8, 0x02, 0x00, 0x34, 0x12];
        assert_eq!(TelemetryFrame::parse(&zero_len).expect("0-len").payload, &[]);
        assert!(TelemetryFrame::parse(&[0x55, 0x01, 0x04, 0x10]).is_none());
    }

    #[test]
    fn test_lab_2_6_i16_min_throttle() {
        let mut motor = PwmMotorActuator::new(0);
        let sample = ImuSample { timestamp_ms: 100, pitch: i16::MIN, roll: 0, yaw: 0 };
        flight_control_tick(&mut motor, sample);
        assert_eq!(motor.current_duty, u16::MAX);
    }
}
