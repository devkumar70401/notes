//! Chapter 1 Hands-On Firmware Labs (Rust 2024, #![no_std], NASA Power of 10)
//!
//! Run unit tests on host:
//!   rustc --edition 2024 --test ch01_flight_control_basics.rs -o /tmp/ch01_labs && /tmp/ch01_labs
//! Verify #![no_std] compilation:
//!   rustc --edition 2024 --crate-type lib ch01_flight_control_basics.rs -o /tmp/libch01.rlib

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]
#![deny(warnings)]
#![deny(unused_must_use)]

// ---------------------------------------------------------------------------
// Lab 1.1: 1 kHz Deterministic Balance Loop Duty Calculation
// ---------------------------------------------------------------------------
pub const LOOP_PERIOD_US: u32 = 1_000;
pub const MAX_TILT_CDEG: i16 = 4_500; // +/-45.00 deg in centidegrees

pub fn compute_pid_duty(tilt_cdeg: i16) -> u8 {
    let clamped = tilt_cdeg.clamp(-MAX_TILT_CDEG, MAX_TILT_CDEG);
    (clamped.unsigned_abs() / 20).min(255) as u8
}

// ---------------------------------------------------------------------------
// Lab 1.3: Fixed-Point ADC Conversion & Safe IMU Magnitude
// ---------------------------------------------------------------------------
pub const fn adc_to_millivolts(raw_adc_12bit: u16, vref_mv: u16) -> u16 {
    let clamped = if raw_adc_12bit > 4095 { 4095 } else { raw_adc_12bit };
    ((clamped as u32 * vref_mv as u32) / 4095) as u16
}

pub const fn safe_imu_magnitude(accel_sample: i16) -> u16 {
    accel_sample.unsigned_abs()
}

// ---------------------------------------------------------------------------
// Lab 1.2 + 1.4: Compile-Time Timer Reload & Safe Motor PWM Controller
// ---------------------------------------------------------------------------
pub const fn timer_reload_const(clock_hz: u32, pwm_freq_hz: u32) -> u32 {
    if pwm_freq_hz == 0 || clock_hz < pwm_freq_hz {
        return 0;
    }
    (clock_hz / pwm_freq_hz) - 1
}

pub const PWM_PERIOD_20KHZ: u32 = timer_reload_const(84_000_000, 20_000);

pub fn scale_steering_cdeg(raw_adc: u16, emergency_stop: bool) -> i16 {
    let clamped: u16 = if emergency_stop {
        return 0;
    } else if raw_adc > 4095 {
        4095
    } else {
        raw_adc
    };
    let centered = (clamped as i32) - 2048;
    let cdeg = (centered * MAX_TILT_CDEG as i32) / 2048;
    cdeg.clamp(-(MAX_TILT_CDEG as i32), MAX_TILT_CDEG as i32) as i16
}

#[inline]
fn voltage_to_percentage(battery_volts: f32) -> f32 {
    let min_volts = 3.0_f32;
    let max_volts = 4.2_f32;
    let clamped = battery_volts.clamp(min_volts, max_volts);
    ((clamped - min_volts) / (max_volts - min_volts)) * 100.0_f32
}

pub fn compute_motor_pwm(
    commanded_speed: u8,
    obstacle_distance_cm: u16,
    battery_volts: f32,
    emergency_switch_pressed: bool,
) -> u8 {
    if emergency_switch_pressed || obstacle_distance_cm < 15 {
        return 0;
    }
    if !battery_volts.is_finite() || battery_volts < 3.1_f32 {
        return 0;
    }
    let scale_factor = voltage_to_percentage(battery_volts) / 100.0_f32;
    let scaled = ((commanded_speed as f32) * scale_factor).clamp(0.0_f32, 255.0_f32);
    scaled as u8
}

// ---------------------------------------------------------------------------
// Lab 1.5: Bounded Sensor Poll & Expression-Based Navigation
// ---------------------------------------------------------------------------
#[derive(Debug, PartialEq, Copy, Clone)]
pub enum NavCommand {
    FullAhead(u8),
    TurnLeft(u8),
    TurnRight(u8),
    EmergencyStop,
}

#[derive(Debug, PartialEq, Copy, Clone)]
pub enum SensorError {
    BusTimeout,
}

pub fn bounded_poll_sim(ready_on_attempt: Option<u32>, max_attempts: u32, reading: u16) -> Result<u16, SensorError> {
    for attempt in 0..max_attempts {
        if ready_on_attempt == Some(attempt) {
            return Ok(reading);
        }
    }
    Err(SensorError::BusTimeout)
}

pub fn evaluate_navigation_path(
    ahead_cm: u16,
    left_cm: u16,
    right_cm: u16,
    battery_critical: bool,
) -> NavCommand {
    if battery_critical {
        NavCommand::EmergencyStop
    } else if ahead_cm > 50 {
        NavCommand::FullAhead(200)
    } else if left_cm > right_cm && left_cm >= 20 {
        NavCommand::TurnLeft(140)
    } else if right_cm >= 20 {
        NavCommand::TurnRight(140)
    } else {
        NavCommand::EmergencyStop
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lab_1_1_pid_duty_extreme_tilts() {
        assert_eq!(compute_pid_duty(0), 0);
        assert_eq!(compute_pid_duty(i16::MIN), 225);
        assert_eq!(compute_pid_duty(i16::MAX), 225);
        assert_eq!(compute_pid_duty(-1_000), 50);
    }

    #[test]
    fn test_lab_1_2_and_1_3_fixed_point_and_abs() {
        assert_eq!(adc_to_millivolts(0, 3300), 0);
        assert_eq!(adc_to_millivolts(4095, 3300), 3300);
        assert_eq!(adc_to_millivolts(u16::MAX, 3300), 3300);
        assert_eq!(safe_imu_magnitude(i16::MIN), 32_768);
        assert_eq!(scale_steering_cdeg(2048, false), 0);
        assert_eq!(scale_steering_cdeg(4095, true), 0);
    }

    #[test]
    fn test_lab_1_4_motor_pwm_nan_and_guards() {
        assert_eq!(PWM_PERIOD_20KHZ, 4199);
        assert_eq!(compute_motor_pwm(200, 100, f32::NAN, false), 0);
        assert_eq!(compute_motor_pwm(200, 100, f32::INFINITY, false), 0);
        assert_eq!(compute_motor_pwm(200, 10, 4.2_f32, false), 0);
        assert_eq!(compute_motor_pwm(200, 100, 4.2_f32, true), 0);
        assert_eq!(compute_motor_pwm(200, 100, 4.2_f32, false), 200);
    }

    #[test]
    fn test_lab_1_5_bounded_poll_and_nav() {
        assert_eq!(bounded_poll_sim(Some(3), 10, 154), Ok(154));
        assert_eq!(bounded_poll_sim(Some(10), 10, 154), Err(SensorError::BusTimeout));
        assert_eq!(bounded_poll_sim(None, 5, 0), Err(SensorError::BusTimeout));
        assert_eq!(evaluate_navigation_path(10, 10, 10, false), NavCommand::EmergencyStop);
        assert_eq!(evaluate_navigation_path(60, 10, 10, false), NavCommand::FullAhead(200));
    }
}
