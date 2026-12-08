# Chapter 1: From Java/Python to Rust: Syntax & Execution Model

> [!NOTE] Chapter Roadmap
> This chapter bridges high-level managed languages (Python and Java) to bare-metal Embedded Rust:
> * **1.1** Why microcontrollers require Ahead-of-Time (AOT) machine code instead of a JVM/interpreter
> * **1.2** Cross-compilation, target triples (`thumbv7em`, `riscv32`), Cargo profiles, and flashing with `probe-rs`
> * **1.3** Variables, immutability by default, shadowing, scope, and storage (`let` vs. `const` vs. `static`)
> * **1.4** Fixed-width primitive types, safe overflow math, `f32` vs. `f64`, casting (`as` vs. `TryFrom`), and compounds
> * **1.5** Expression-oriented functions, semicolons, the ARM AAPCS calling convention, `#[inline]`, `const fn`, and `-> !`
> * **1.6** Control flow (`if/else` expressions, `loop`, bounded `while`, `for` iterators, and bounds-check elimination)
>
> Where an example previews a later-chapter feature (`&[u8]`, `struct`, `enum`, `Result`, `#![no_std]`, `defmt`, `ADC`), it is tagged explicitly so you can build intuition now without losing track of the core progression.

---

## 1.1 The Compilation Model: Bytecode & Interpreters vs. Ahead-of-Time (AOT) Machine Code

### 1. The Physical Intuition

#### Core Mental Model: Interpreted vs. JIT vs. Native AOT

* Java and Python run on top of an intermediary runtime: a **Virtual Machine (JVM)** or an **Interpreter (CPython)**.
* On robotics microcontrollers, managed runtimes collapse under strict RAM and timing limits. Rust's **Ahead-of-Time (AOT)** compilation (`rustc + LLVM`) delivers native machine code with zero runtime overhead.

```text
1. PYTHON (Interpreted Bytecode):
   code.py ──► Bytecode (.pyc) ──► [ CPython Interpreter (in C) ] ──► CPU
                                   ├── Requires Host OS & Dynamic Allocator
                                   ├── Reference Counting & Cyclic GC
                                   └── High Overhead (~10 MB+ RAM baseline)

2. JAVA (Just-In-Time Bytecode):
   code.java ──► Bytecode (.class) ──► [ JVM (Java Virtual Machine) ] ──► CPU
                                       ├── JIT Warmup & Compilation Jitter
                                       ├── Tracing Garbage Collector Pauses
                                       └── Massive Footprint (~30 MB–100 MB+)

3. RUST (Ahead-of-Time Native Machine Code):
   main.rs ──► [ rustc + LLVM ] ──► Pure Machine Code (.bin / .elf) ──► CPU
               Ahead-of-Time        ├── Zero Runtime / No Interpreter
               Safety & Borrow      ├── Direct Memory-Mapped I/O Registers
               Verification         └── Cycle-Accurate (< 2 KB RAM footprint)
```

> [!NOTE] Ahead-of-Time (AOT) Guarantees
> In **Ahead-of-Time (AOT)** compilation, 100% of translation, optimization, borrow checking, and type validation runs on your host PC before the binary touches silicon. Flashing writes pure machine code directly into Flash, so the CPU executes immediately on power-up with zero startup lag and cycle-accurate predictability.

#### Physical Silicon Constraints & The Triad of Failure

Microcontrollers (e.g., **RP2350** on Raspberry Pi Pico 2, **STM32H7** on a drone flight controller) typically have:
* **Flash (Code Storage):** `< 4 MB` on-chip (up to 32 MB via external QSPI Flash)
* **RAM (Active Working Memory):** `64 KB` to `1.4 MB`
* **Clock Speed:** `48 MHz` to `600 MHz`

Managed runtimes break bare metal in three ways (**The Triad of Failure**):
1. **The RAM Cliff:** A JVM or Python interpreter requires tens of megabytes just to initialize—exceeding the entire physical RAM of most microcontrollers before user code even runs.
2. **The "Stop-the-World" Garbage Collection Problem (Fatal for Robotics):** If a balancing robot reads an IMU/gyroscope at `1 kHz` (`1,000` times/sec) and a garbage collector pauses execution for `10 ms` to reclaim memory, the control loop misses 10 consecutive sensor updates and motor corrections—causing the robot to crash.
3. **Direct Silicon Access via Hardware Registers (`MMIO`):** Peripherals (`GPIO`, `PWM`, `I2C`, `SPI`) are controlled by reading/writing fixed physical addresses (**Memory-Mapped I/O**). Managed runtimes (Java, Python) are **sandboxed**—forbidding direct physical address access and forcing heavy C-bridges (`JNI`/CPython). In Rust, modifying a hardware register compiles directly to a single CPU store instruction (`STR r0, [r1]`) in 1–2 clock cycles with zero interpreter or VM latency.

### 3. Silicon-Level Ground Truth: `MCU` vs. `MPU` vs. `CPU` vs. Mobile `SoC`

| Feature | Microcontroller (`MCU`) | Microprocessor (`MPU`) | Desktop/Server (`CPU`) | Mobile Processor (`SoC`) |
| :--- | :--- | :--- | :--- | :--- |
| **Examples** | `STM32`, `ESP32`, `RP2040`, `nRF52` | `NXP i.MX`, `TI Sitara`, Raspberry Pi `SoC` | Intel Core, AMD Ryzen, Xeon | Apple A-series, Qualcomm Snapdragon |
| **What's Inside** | `CPU` + Flash (internal or external QSPI) + internal `SRAM` + peripherals (`GPIO`, `PWM`, `ADC`, `I2C`, `SPI`) | `CPU` + peripherals (needs **external** `RAM` & Flash) | Multi-core `CPU` + Cache (needs **external** `RAM`, chipset, storage) | `CPU` + `GPU` + `NPU` + Modem + `ISP` + often stacked `LPDDR` |
| **Physical Size** | **Tiny** (2×2 mm to 14×14 mm), single chip | **Small–Medium** (10×10 mm to 20×20 mm), larger `PCB` (`DDR` routing) | **Large** (37×37 mm+ socketed) + motherboard & cooling | **Compact** (10×10 mm to 15×15 mm), ultra-dense `BGA` |
| **Power Draw** | **Ultra-low** (microamps sleep, milliwatts active) | **Low–Medium** (hundreds of mW to a few W) | **High** (15 W–250 W+), active cooling | **High efficiency** (1 W–10 W peak, milliwatts idle) |
| **Custom Freedom** | **Highest:** direct registers, real-time timing, simple 2-layer `PCB`s | **High software freedom:** runs Linux, harder `PCB` design | **Low custom freedom:** locked to standard `PC` motherboards | **Lowest custom freedom:** proprietary chips, `NDA`s, 8–12 layer `PCB`s |

> [!NOTE] Why Don't `MCU`s Have Gigabytes of Internal `RAM` and Flash?
> High-end `MCU`s (`STM32H7`) reach 1–2 MB of `SRAM` and 2 MB of Flash, but do not include gigabytes internally because:
> 1. **Silicon Area & Cost:** Internal `SRAM` and embedded Flash take massive die area compared to external `DRAM`.
> 2. **Manufacturing Mismatch:** Fast logic + embedded Flash uses a different silicon process than ultra-dense `DRAM`/`NAND`.
> 3. **Sleep Power:** Every megabyte of `SRAM` leaks static current in sleep mode, destroying microamp battery life.
> 4. **External Expansion:** When more memory is needed, `MCU`s use `QSPI`/`OSPI` or `FMC` interfaces to attach external Flash/`PSRAM`/`SDRAM`.

#### System Architecture: One Multi-`MCU` Gadget vs. Separate Single-Purpose Gadgets
* **Can an array of `MCU`s handle a complex task?** Yes—when tasks split into independent routines (cars use 50–100+ `MCU`s over `CAN` bus; drones separate flight control, motor `ESC`s, and telemetry). Tasks needing shared high-speed memory (video, AI/vision, heavy networking) bottleneck on slow buses (`UART`/`SPI`/`CAN`) and belong on an `MPU`/`SoC`.
* **One Multi-`MCU` Gadget (1–2+ `MCU`s):** Best when size, weight, shared battery, and zero external wireless/cable signature matter; downside is a single point of failure.
* **Separate Single-Purpose Gadgets (1 `MCU` each):** Best for **fault isolation** (if one fails or is compromised, others keep running) and simpler modular firmware; downside is extra bulk, batteries, and wired/`RF` inter-unit links.

### 2. Preemptive Syntax Training

Before diving into toolchains in **§1.2**, recognize the four structural markers that separate bare-metal Embedded Rust from desktop Python/Java:

```rust
#![no_std]  // Opt out of OS standard library (no heap/threads/println!)
#![no_main] // Boot directly into microcontroller entry instead of OS main()

const LOOP_PERIOD_US: u32 = 1_000; // 1 kHz fixed control interval

fn run_step() {
    let gyro_cdeg: i16 = 125; // Immutable local binding (1.25 deg/s)
    let _scaled = gyro_cdeg / 2;
}
```

* **`#![no_std]` / `#![no_main]`:** Inner crate attributes (`#!`) placed at the top of `main.rs` so the compiler emits zero OS assumptions.
* **`const` vs. `let`:** `const` inlines fixed hardware constants into Flash; `let` binds stack/register values (immutable by default).
* **No `println!`:** Standard output requires an OS console; bare-metal chips log binary frames over SWD (`defmt`) or UART instead.
* **Encode physical units in names:** Use explicit unit suffixes (`_us`, `_cdeg`, `_mv`) to prevent unit-mismatch bugs. `1_000` µs = `1 ms` (`1 kHz`); `125` cdeg/s = `1.25 deg/s` (fixed-point $100\times$ scaling avoids slow soft-float `f32`/`f64` on FPU-less MCUs).
* **Use `/ 2`, never `>> 1`, for arithmetic halving:**
  * Unsigned (`u32`): `x / 2` compiles to the exact same 1-cycle `LSR #1` as `x >> 1`.
  * Signed (`i16`/`i32`): `>> 1` (`ASR #1`) rounds toward $-\infty$, so `(-1) >> 1 == -1` while `(+1) >> 1 == 0`, injecting a permanent negative DC drift bias into zero-mean sensor noise. `/ 2` truncates symmetrically toward `0` (`-1 / 2 == 0`) in 2–3 cycles (`ADD + ASR`, no `SDIV`). Reserve `>>` strictly for **bitwise field extraction**, not math.
* **Frequency vs. period are inverse ($T_{\mu\text{s}} = 1{,}000{,}000 / f_{\text{Hz}}$):** Faster (`10 kHz`) $\rightarrow$ smaller period (`100 µs`, fits in `u16`); slower (`10 Hz`) $\rightarrow$ larger period (`100_000 µs`, overflows `u16` max `65_535`). Standardize microsecond periods and timers on `u32` (wraps every ~71.5 min instead of 65.5 ms).
* **Integer truncation bias:** `125 / 2 = 62` drops `.5` toward zero; widen to `i32` (`mdeg/s`) or round-to-nearest before scaling down inside integrators (e.g., gyro-to-angle) to prevent drift.

### 4. Practical Robotics Case Study: 1 kHz Deterministic Balance Loop Skeleton

This `#![no_std]` + `#![forbid(unsafe_code)]` skeleton demonstrates a 1 kHz (`1,000 µs`) balance controller executing with zero heap allocations and zero GC pauses:

```rust
#![no_std]
#![forbid(unsafe_code)]

const LOOP_PERIOD_US: u32 = 1_000;
const MAX_TILT_CDEG: i16 = 4_500; // 45.00 deg tilt limit

fn read_gyro_cdeg() -> i16 {
    1_200 // Simulated 12.00 deg tilt
}

fn compute_pid_duty(tilt_cdeg: i16) -> u8 {
    let clamped = tilt_cdeg.clamp(-MAX_TILT_CDEG, MAX_TILT_CDEG);
    (clamped.unsigned_abs() / 20).min(255) as u8
}

fn set_motor_pwm(_duty: u8) {}

pub fn run_control_tick() {
    let _budget = LOOP_PERIOD_US;
    let tilt = read_gyro_cdeg();
    let duty = compute_pid_duty(tilt);
    set_motor_pwm(duty);
}
```

#### Code Walkthrough
* **`#![no_std]` & `#![forbid(unsafe_code)]`:** Guarantees zero hidden OS/heap runtime and pure Safe Rust in flight-control logic.
* **Fixed-Width `i16` & `u8`:** Keeps sensor readings (`centidegrees`) and PWM duty cycles (`0..=255`) in single 32-bit CPU registers (`R0`) without heap wrappers.
* **Deterministic Latency:** `compute_pid_duty` avoids `i16::MIN.abs()` overflow using `.unsigned_abs()` and runs in fixed CPU cycles every `1,000 µs`.

#### Preview: What Are PWM & PID? (Chapters 16 & 26)

If `PWM` and `PID` look unfamiliar in Chapter 1, don't worry—they are covered in full detail in **Chapter 16** (Timers & PWM) and **Chapter 26** (Closed-Loop PID Control). Here they serve as realistic placeholders for the two halves of every robot's control loop: **PID** is the mathematical **brain** that decides *how much* power to apply, and **PWM** is the electrical **muscle** that delivers that power to the motor.

**1. Plain-English Analogies (Zero-Jargon Intuition First)**

* **PWM (Pulse-Width Modulation) — The Ceiling Fan Switch:**
  A microcontroller pin is a digital switch—it can only output `3.3 V` (`ON`) or `0 V` (`OFF`), never an analog `1.65 V`. If you flip a ceiling fan's wall switch ON and OFF **20,000 times per second** (`20 kHz`), the heavy blades cannot stop and start that fast, so they average the pulses into smooth speed: `25% ON` = quarter speed, `50% ON` = half speed, `90% ON` = nearly full speed.
  * **Duty Cycle (%):** Percentage of each cycle spent `ON` (`0%` = stopped, `100%` = full blast).
  * **Frequency (Hz):** How many `ON/OFF` cycles happen per second (must be fast enough that motors spin smoothly without jerking or whining).

```text
25% Duty Cycle (Slow):    |‾‾|______|‾‾|______|‾‾|______
50% Duty Cycle (Half):    |‾‾‾‾|____|‾‾‾‾|____|‾‾‾‾|____
75% Duty Cycle (Fast):    |‾‾‾‾‾‾|__|‾‾‾‾‾‾|__|‾‾‾‾‾‾|__
```

* **PID (Proportional–Integral–Derivative) — Smart Cruise Control to `60 km/h`:**
  Naive `if speed < 60 { gas = 100% } else { 0% }` ("bang-bang" control) slams the gas and brakes, lurching back and forth forever. Instead, PID calculates `error = Target - Current` and adds three human driving instincts:
  * **P (Proportional — React to NOW):** *"How far off am I right now?"* Big error $\rightarrow$ press gas hard; small error $\rightarrow$ press gently. Alone, `P` stops slightly short once friction or wind balances it.
  * **I (Integral — Remember the PAST):** *"Have I been stuck slightly off-target?"* Keeps a running sum of past errors to push through steady hills, wind, or battery voltage sag.
  * **D (Derivative — Look at the FUTURE / Shock Absorber):** *"Am I approaching too fast?"* Sees how fast the error is shrinking and eases off the gas right before arriving so you don't overshoot.

* **Concrete PID Numerical Trace (`Target = 100`):**

| Step | Current | Error (`100 - Current`) | **P** (Now) | **I** (Past sum) | **D** (Rate of change) | Total Output | What Is Happening |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **1** | `0` | `100` | `+50` | `+2` | `0` | **`52%`** | Far from target $\rightarrow$ push hard |
| **2** | `70` | `30` | `+15` | `+5` | `-10` | **`10%`** | Closing fast $\rightarrow$ `D` brakes to prevent overshoot |
| **3** | `98` | `2` | `+1` | `+6` | `0` | **`7%`** | Hovering at target; `I` holds against gravity/wind |

**2. Hardware & Control Jargon Decoder**

| Term | Plain-English Meaning |
| :--- | :--- |
| **`GPIO`** | General-Purpose Input/Output: the physical metal pins on the MCU configured as digital sensor inputs or `3.3 V / 0 V` switches. |
| **`TIMx` & `CNT`** | Hardware Timer (`TIM1`, `TIM2`) & Counter Register: a dedicated silicon stopwatch ticking `0, 1, 2...` in the background without CPU help. |
| **`ARR`** | Auto-Reload Register: the stopwatch's "finish line" (e.g., `999`). Hitting `ARR` resets `CNT` to `0`, fixing the **PWM frequency**. |
| **`CCR`** | Capture/Compare Register: the "switch-off threshold" (e.g., `650`). Pin stays `HIGH` while `CNT < CCR` and drops `LOW` when `CNT >= CCR`, setting **duty cycle**. |
| **`MOSFET` & `ESC`** | Power electronics: a `MOSFET` is a heavy-duty electronic valve letting `3.3 V` MCU pulses switch `12–24 V / 30 A` battery power; an `ESC` (Electronic Speed Controller) packs 6 MOSFETs + a mini-chip to drive 3-wire brushless motors. |
| **`Bit-banging` & `ISR`** | `Bit-banging` toggles a pin with CPU `delay()` loops instead of `TIMx`; any `ISR` (Interrupt Service Routine—"emergency phone call" pausing the CPU) stretches the pulse and makes motors twitch. |
| **`DShot`** | Digital Shot: a modern digital protocol replacing analog PWM on racing drones—sends exact `1`/`0` throttle bits (`0..=2047`) + checksum so there is zero timing drift. |
| **`Kp`, `Ki`, `Kd`** | The three tuning multiplier knobs that scale how aggressively `P`, `I`, and `D` react for a given robot's weight and motor power. |
| **`Steady-State Error`** | Getting stuck *almost* at the target (e.g., hovering tilted `2°` in steady wind) when `P` alone cannot push at `error == 0`. |
| **`Saturation`** | Hitting the physical `100%` ceiling (`CCR = ARR`); motors cannot deliver `140%` thrust. |
| **`Integral Windup` / `Anti-Windup`** | If a drone sits tilted on the bench while armed, `I` sums error to `100%` like a snowball and flips on takeoff. **Anti-windup** clamps `I` and freezes it during saturation. |
| **`LSB` & `Low-Pass Filter`** | `LSB` (Least Significant Bit) is the smallest `1`-unit sensor step (`±1 LSB` electrical jitter). A **Low-Pass Filter** is a smoothing average that blocks fast jitter while passing real motion. |
| **`Derivative Kick`** | A violent motor spike caused when a sudden stick input (`target` jump) makes `error_now - error_prev` huge in 1 ms. Fix: compute `D` on `-d(measured)/dt` (derivative-on-measurement). |

**3. Silicon Ground Truth & Production Realities**

* **PWM Frequency Selection:** Brushed DC and BLDC MOSFET stages switch at **`20–32 kHz`** (ultrasonic/silent above human hearing). Legacy hobby servos and older ESCs use **`50 Hz`** (`20 ms` period, where a `1,000–2,000 µs` pulse encodes `0–100%` command), while modern racing drones use **DShot**.
* **Fixed-Period Control Loop:** Running PID at a fixed interval (`LOOP_PERIOD_US = 1_000` = `1 kHz`) keeps $\Delta t$ constant so it folds directly into `Kp`, `Ki`, and `Kd` with zero runtime division.
* **Never Bit-Bang Motor PWM:** Always offload pulsing to a hardware timer (`TIMx` `ARR`/`CCR`) so `ISR` preemptions never corrupt pulse width.

**4. How It All Works Together (One `1,000 µs` Drone Tick)**

```text
1. [Gyro Sensor]      ──► Measures tilt rate (`500 cdeg/s` + ±1 LSB electrical noise)
        │
        ▼
2. [Low-Pass Filter]  ──► Smooths out ±1 LSB jitter, keeps real tilt motion
        │
        ▼
3. [PID Math (CPU)]   ──► P (now) + I (clamped past) + D (-measured speed) = 65% thrust
        │
        ▼  (Clamped 0..=100% to prevent saturation; written in 1 CPU store instruction)
4. [TIM1 CCR = 650]   ──► Hardware stopwatch counts CNT 0..ARR (999) at 20 kHz in background
   ├── CNT < 650:  GPIO pin HIGH (3.3 V)
   └── CNT >= 650: GPIO pin LOW  (0 V)
        │
        ▼
5. [ESC / MOSFETs]    ──► Switches 65% battery power to motor coils ─► Drone levels back to 0°
```

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook / Prototype Habit:** Running MicroPython or `std` Rust on a Linux SBC for fast motor loops, tolerating OS scheduler jitter and GC sweeps.
> * **Senior Production Standard:** Split intelligence cleanly—run hard real-time `1 kHz`–`8 kHz` inner loops on a `#![no_std]` MCU (`STM32`/`RP2350`) with bounded cycle budgets, and push non-real-time vision/SLAM to an MPU over `UART`/`SPI`/`CAN`.

### 5. Multi-Language Contrast Matrix: Execution Models

| Dimension | Python | Java | Rust |
| :--- | :--- | :--- | :--- |
| **Translation** | Interpreted Bytecode | JIT-compiled Bytecode | **Ahead-of-Time (AOT) Machine Code** |
| **Runtime Engine** | CPython interpreter | JVM (Virtual Machine) | **None (Zero runtime overhead)** |
| **Memory Management** | Reference counting + cyclic GC | Tracing Garbage Collector | **Compile-time Ownership (No GC)** |
| **RAM Footprint** | Tens of MB (`10 MB+` min) | Tens/hundreds of MB (`30–64 MB+`) | **Bytes to kilobytes (`< 2 KB` possible)** |
| **Execution Timing** | Non-deterministic | Jittery (JIT warmup + GC pauses) | **Cycle-accurate hard real-time** |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

1. **Calling `println!` in Bare-Metal Firmware:**
   ```rust
   #![no_std]
   // ❌ COMPILE ERROR: error: cannot find macro `println` in this scope
   // println!("Booting flight controller");
   ```
   `println!` lives in `std::io`, which does not exist without an OS. Use `defmt::info!` (over RTT/SWD) or write raw bytes to a UART peripheral (**§1.2**).
2. **Assuming `MCU` = Mini-Linux:** Microcontrollers lack an MMU and virtual memory; desktop libraries expecting `std::fs`, threads, or megabytes of RAM fail to compile or overflow SRAM at boot.
3. **Confusing Flash Size with SRAM Size:** A chip advertised as "512 KB" often has `512 KB` Flash (program code) and only `64 KB`–`128 KB` SRAM (working stack/buffers). Never size runtime arrays against Flash capacity.

### 7. Section 1.1 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **Why does a `10 ms` GC pause crash a balancing robot running at `1 kHz`?**
   * *Answer:* At `1 kHz`, control updates are due every `1 ms`. A `10 ms` stop-the-world pause skips 10 consecutive gyro reads and motor corrections.
2. **Why do microcontrollers limit internal `SRAM` to kilobytes or a few megabytes?**
   * *Answer:* Internal `SRAM` consumes large die area, uses a different process than dense `DRAM`, and leaks current during battery sleep modes.
3. **When should a robotics team split work across multiple MCUs vs. moving to an MPU/SoC?**
   * *Answer:* Multiple MCUs excel for isolated real-time control loops (`ESC`s, IMU, safety monitor) over `CAN`; high-bandwidth vision/SLAM requiring shared memory belongs on an MPU/SoC.

#### Tier B — Predict Compiler Output & Timing
1. **What error does `rustc` report if you add `#![no_std]` and call `println!("tick");`?**
   * *Answer:* `error: cannot find macro println in this scope` (since `std` is excluded).
2. **A `1 kHz` loop takes `220 µs` per tick in Rust vs. `650 µs` nominal + `12 ms` cyclic GC sweep in MicroPython. How many deadlines are missed during one sweep?**
   * *Answer:* At `1 ms` per deadline, a `12 ms` pause misses `12` consecutive control deadlines.

#### Tier C — Spot the Hardware Bug in Production Code
```rust
// Buggy prototype snippet intended for a 1 kHz flight controller:
pub fn control_step(tilt_cdeg: i16) -> u8 {
    // Runs fine for -1000..=1000 in bench tests, crashes on hard impact!
    (tilt_cdeg.abs() / 20) as u8
}
```
* *Bug & Fix:* At `tilt_cdeg == i16::MIN` (`-32_768`), `.abs()` overflows `i16` (panics in debug, stays `-32_768` in release), and large values truncate on `as u8`. Fix: `(tilt_cdeg.unsigned_abs() / 20).min(255) as u8`.

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 1.1 (`compute_pid_duty` & `LoopBudget`)** in [ch01_flight_control_basics.rs](file:///home/dev/notes/rust/excercises/ch01_flight_control_basics.rs), verifying behavior for `0`, `i16::MIN`, `i16::MAX`, and extreme positive/negative tilt angles.

---

## 1.2 Cargo, Toolchains, and Cross-Compilation Targets

In Java and Python, we rarely think about CPU architecture. In embedded robotics, **it is the very first thing we configure**.

> [!NOTE] What Are "Embedded" and "Firmware"?
> * **Embedded:** Computer hardware and software permanently built inside a physical product (like a drone, microwave, or mini-robot) to do **one dedicated job**—thinking directly in **voltages, hardware pins, sensors, and real-time physical limits**.
> * **Firmware:** Low-level code permanently saved in a chip's Flash memory, providing its operating logic the instant it receives power.

### 1. The Physical Intuition

#### Core Mental Model: Host vs. Target & Target Triples

* **Host (Your Development Machine):** Your laptop/PC (e.g., 64-bit Intel/AMD running Linux) with a full OS and gigabytes of RAM.
* **Target (The Robot's Brain):** The microcontroller inside the robot (e.g., `STM32F4` running an ARM Cortex-M4) with no OS (**Bare Metal**) and kilobytes of RAM. Microcontrollers can be 8-bit, 16-bit, 32-bit, or 64-bit; for modern robotics, **32-bit is the sweet spot**.

Because the target chip is too small to run a compiler, the **Host** compiles machine code specifically formatted for the **Target**—called **Cross-Compilation**.

* **`.bin` (Raw Binary):** Pure machine code `0`s and `1`s the target chip directly executes.
* **`.elf` (Executable and Linkable Format):** The exact same machine code PLUS metadata (memory addresses, function/variable names, debug symbols). The `.elf` stays on your laptop for the debugger while machine code is flashed to silicon. **`.elf` is the standard in embedded Rust.**

#### Anatomy of a Target Triple
A **Target Triple** tells `rustc` four things (historically 3 parts `arch-vendor-os`; a 4th environment/ABI part was added later, and the name "triple" stuck):
1. **Architecture:** Which instruction dialect the CPU speaks (`thumbv7em`, `riscv32imc`).
2. **Vendor:** Who made the chip (`unknown` or omitted).
3. **OS:** Which OS manages the hardware (`none` for bare metal).
4. **Environment / ABI:** Which low-level calling rules it follows (`eabihf`, `elf`).

### 2. Preemptive Syntax Training

#### Toolchain & Configuration: `rustup`, `Cargo`, Crates, and TOML

Where Java uses JDKs + Maven/Gradle and Python uses `python3` + `pyenv` + `pip`, Rust uses two tools:
1. **`rustup`:** Manages compiler versions and pre-compiled target `core` libraries.
2. **`Cargo`:** Package manager, dependency resolver, build orchestrator, and test runner.

A **Crate** is a package of Rust code—either a **Binary Crate** (has `fn main()`, compiles to runnable firmware) or a **Library Crate** (no `main()`, reusable code imported into projects).

| Language | Package Name | Where Packages Come From |
| :--- | :--- | :--- |
| **Python** | Module / package (`requests`, `numpy`) | **PyPI** (`pip install`) |
| **Java** | Package / JAR library (`commons-lang.jar`) | **Maven Central** (`pom.xml`) |
| **Rust** | **Crate** (`heapless`, `embedded-hal`) | [crates.io](https://crates.io) (`Cargo.toml`) |

```bash
# 1. Add pre-compiled `core` support for ARM Cortex-M4F or RISC-V:
rustup target add thumbv7em-none-eabihf
rustup target add riscv32imc-unknown-none-elf

# 2. Cross-compile with Cargo:
cargo build --target thumbv7em-none-eabihf
```

#### TOML Syntax & The Two Config Files (`Cargo.toml` vs. `.cargo/config.toml`)
**TOML** (*Tom's Obvious, Minimal Language*) supports `#` comments, trailing commas, and explicit key-value pairs without whitespace-dependent indentation:

| Concept | TOML Syntax | Cargo Manifest Usage |
| :--- | :--- | :--- |
| **Key-Value Pairs** | `name = "value"` | Setting `name`, `version`, `edition = "2024"` |
| **Tables (Sections)** | `[section_name]` | Declaring `[package]`, `[dependencies]`, `[profile.release]` |
| **Inline Tables** | `crate = { version = "1.0", features = ["derive"] }` | Concise single-line dependency options |
| **Arrays** | `members = ["crates/core", "crates/cli"]` | Declaring lists of flags, features, or workspace members |

Rust separates **the project recipe** from **your workshop hardware settings**:

| File | Purpose | Equivalent |
| :--- | :--- | :--- |
| **`Cargo.toml`** | Project name, version, external crate dependencies, and optimization profiles | `pom.xml` (Java) or `requirements.txt` (Python) |
| **`.cargo/config.toml`** | Active target chip, linker script (`-Tlink.x`), and USB flash `runner` | Compiler flags & IDE run configurations |

```text
my_drone_project/
├── .cargo/
│   └── config.toml      <-- Hardware & toolchain settings (target, runner, flags)
├── src/
│   └── main.rs          <-- Your actual Rust code
└── Cargo.toml           <-- Project name & library dependencies
```

### 3. Silicon-Level Ground Truth: ARM vs. RISC-V, ISAs, and EABI

#### Core Silicon Principles

| Principle | Hardware Explanation |
| :--- | :--- |
| **CPU Architecture (ISA)** | An Instruction Set Architecture is the processor's blueprint/dictionary: instructions (`ADD`, `SUB`, `JUMP`), register count/width, and addressing. Like spoken languages (`x86_64` = English, `ARM (Thumb)` = Spanish, `RISC-V` = Japanese), ARM cannot execute x86 instructions. |
| **"32-bit" vs. "8-bit"** | Width of CPU data pipes and registers. A **32-bit Cortex-M4** holds 32-bit integers (`0`–`4.29B`) and addresses up to `4 GB` in 1 cycle; an **8-bit ATmega328P** (Arduino Uno) uses 8-bit registers (`max 255`) and needs slow multi-step add-and-carry loops. |
| **Clock Cycle** | A quartz crystal sends pulses (`100 MHz` = 100 million ticks/sec). Each instruction runs **1. Fetch** (from Flash) $\rightarrow$ **2. Decode** (e.g., `0001` = `ADD`) $\rightarrow$ **3. Execute** (on registers `R0`/`R1`). Simple ops take 1 cycle. |
| **What Is ARM?** | ARM Ltd. (UK) owns no silicon fabs—it licenses CPU blueprints to manufacturers like **STMicroelectronics** (`STM32`), **Raspberry Pi** (`RP2040`/`RP2350`), and **NXP**, who add peripherals (`GPIO`, `I2C`, `USB`) and fabricate the chips. |

#### Deep Dive: Decoding the ARM Drone Target (`thumbv7em-none-eabihf`)
* **`thumbv7em` (Architecture):** **ARMv7E-M** (Cortex-M4, Cortex-M7) using **Thumb-2** mode—mixing 16-bit and 32-bit instructions so programs fit in tiny Flash without sacrificing 32-bit speed.
* **Omitted Vendor (`unknown`):** Bare-metal targets work across vendors (`STMicroelectronics`, `NXP`, `Nordic`), so the vendor slot is omitted.
* **`none` (Operating System):** Bare metal—no OS, no Linux/Windows system calls, which is why embedded Rust requires `#![no_std]`.
* **`eabihf` (Environment & ABI):**
  * **API vs. ABI:** API is for humans (*"I call `add(5, 10)`"*). Once compiled, variable names disappear leaving only **Registers** and RAM. **EABI** (*Embedded ABI*) is ARM's rulebook so Rust, C, and Assembly agree: Arg 1 goes in `R0`, Arg 2 in `R1`, Arg 3 in `R2`, Arg 4 in `R3`, and the return value comes back in `R0`. Mismatched ABIs read garbage registers and crash.
  * **Hardware Floating Point (`hf`):** Plain `eabi` runs dozens of slow integer tricks to emulate decimals. `eabihf` uses a dedicated **FPU** (`VADD`, `VMUL` in **1 cycle**; `VDIV`/`VSQRT` in ~14 cycles) and passes `f32` values in FPU registers (`s0`, `s1`).

```text
Source Code (API):            result = add(5, 10);
                                      │
                         Compiler applies the ABI rules
                                      ▼
Binary Machine Code (ABI):    1. LOAD 5 INTO Register R0
                              2. LOAD 10 INTO Register R1
                              3. CALL FUNCTION `add`
                              4. READ ANSWER FROM Register R0
```

#### Decoding the Modular RISC-V Target (`riscv32imc-unknown-none-elf`)
**RISC-V** (*"risk-five"*) is an open-source architecture used in **ESP32-C3**, **ESP32-C6**, **CH32V**, and the dual ARM/RISC-V **RP2350**. Manufacturers compose silicon from modular ISA extensions:
* **`I` (Base Integer):** Fundamental 32-bit integer instructions (load, store, add, branch). Present on every RISC-V chip.
* **`M` (Hardware Multiply & Divide):** Dedicated silicon multiply/divide circuits (avoids slow software addition loops).
* **`A` (Atomics):** Hardware `load-reserved`/`store-conditional` atomics for lock-free concurrency.
* **`C` (Compressed Instructions):** 16-bit instructions (like ARM **Thumb-2**), shrinking Flash binary size by 25%–30%.
* **`F` / `D` (Hardware Floating Point):** Single (`F`, 32-bit `f32`) and Double (`D`, 64-bit `f64`) precision FPUs.

| Target String | Core / Architecture | Example Silicon & Notes |
| :--- | :--- | :--- |
| `thumbv7m-none-eabi` | ARM Cortex-M3 | Bare-metal MCU, no FPU (slow software floats) |
| `thumbv7em-none-eabi` | ARM Cortex-M4 | Bare-metal MCU with FPU absent or disabled |
| `thumbv7em-none-eabihf` | ARM Cortex-M4F / M7 | `STM32F4`, `STM32F7`, `nRF52840` (`f32` hardware FPU) |
| `riscv32imc-unknown-none-elf` | RISC-V 32-bit (`I+M+C`) | `ESP32-C3`, `BL602` |
| `riscv32imac-unknown-none-elf` | RISC-V 32-bit (`I+M+A+C`) | `ESP32-C6`, `RP2350` (Hazard3 core) |

> [!TIP] Hardware Recommendation for Robotics
> * **IoT sensor node / WiFi gadget:** **ESP32-C3** is cost-effective and capable.
> * **Balancing robot / drone / inverse kinematics / Kalman filters:** Pick a chip with a single-precision (`f32`) FPU—ARM Cortex-M4F (**STM32F4**), Xtensa LX7 (**ESP32-S3**), or RISC-V with `F` (**ESP32-P4**). *(Note: these chips implement hardware `f32` only—`f64` still runs in software.)*

### 4. Practical Robotics Case Study

#### Practical Robotics Setup: Profiles, Linker Scripts, and `probe-rs`

Unoptimized debug builds can overflow a `64 KB` or `512 KB` Flash chip. Configure compiler profiles in `Cargo.toml` and target/linker/flash settings in `.cargo/config.toml`:

```toml
# Cargo.toml
[package]
name = "drone_flight_controller"
version = "0.1.0"
edition = "2024"

[dependencies]
cortex-m = "0.7"      # Low-level Cortex-M core registers & FPU/interrupt helpers
cortex-m-rt = "0.7"   # Vector table, Reset_Handler, .data/.bss boot init, and link.x
panic-halt = "1.0"    # Minimal panic handler (halts CPU in an infinite loop)

[profile.dev]
# Level 1 optimization makes debug builds small enough to fit on the chip:
opt-level = 1

[profile.release]
# Optimize for binary size ("z" or "s") or speed (3):
opt-level = "s"
# Link-Time Optimization: removes dead functions across all crates:
lto = true
# Compile the entire project as 1 unit to maximize optimizations:
codegen-units = 1
# Remove stack unwinding tables; embedded crashes halt immediately:
panic = "abort"
```

* **`opt-level`:** `0` (none, huge/slow laptop default), `1`/`2` (medium, fits on chip while keeping debug info), `3` (max speed), `"s"` (size), `"z"` (aggressive size).
* **`lto = true`:** Like packing only the scissors instead of a whole Swiss Army knife—deletes unused library functions across all crates to save Flash.
* **`codegen-units = 1`:** Forces single-unit compilation; slightly slower compile, tighter binary.
* **`panic = "abort"`:** Halts immediately instead of storing stack-unwinding tables in Flash (a flying drone has no screen anyway).

```toml
# .cargo/config.toml
[build]
# Default compilation target (no need to pass --target in terminal):
target = "thumbv7em-none-eabihf"

[target.thumbv7em-none-eabihf]
# Instructs `cargo run` to directly flash the chip and stream live logs via probe-rs:
runner = "probe-rs run --chip STM32F401RE"

# Pass hardware-specific linker scripts:
rustflags = [
  "-C", "link-arg=-Tlink.x",
]
```

* **`-C link-arg=-Tlink.x`:** Without an OS, the compiler needs a **Linker Script** (`link.x` from `cortex-m-rt`, pulling in your chip's `memory.x`) telling it where physical silicon regions live:
  ```text
  /* memory.x (placed in your project root for STM32F401RE) */
  MEMORY
  {
    FLASH : ORIGIN = 0x08000000, LENGTH = 512K
    RAM   : ORIGIN = 0x20000000, LENGTH = 96K
  }
  ```
* **What Silicon Actually Does at Power-On (Before `fn main()` Runs):**
  1. Hardware reads the **Vector Table** at `0x0800_0000`: loads initial **Stack Pointer (`SP`)** from `0x0800_0000` and jumps to **`Reset_Handler`** at `0x0800_0004`.
  2. `cortex-m-rt` copies initial global values (`.data`) from Flash into SRAM, zeroes `.bss` globals, and **enables the FPU (`CPACR`)** on `eabihf` targets (without enabling `CPACR`, the first `f32` instruction triggers a `UsageFault`!).
  3. Jumps to your `#[cortex_m_rt::entry] fn main() -> !`.
* **Stack Safety (`flip-link` — Preview: Chapter 13):** Standard linkers place the Stack at the top of RAM growing *downward* toward `.bss`/`.data`—so a stack overflow silently corrupts global variables! Adding `linker = "flip-link"` places the Stack *below* globals so any overflow hits unmapped memory and triggers an immediate **HardFault** instead of silent flight-data corruption.
* **`runner = "probe-rs run ..."`:** Your laptop cannot execute ARM/RISC-V binaries natively, so `cargo run` flashes the chip over USB and streams live debug output to your terminal.

#### Code Walkthrough
* **`[profile.dev]` vs. `[profile.release]`:** Setting `opt-level = 1` in `dev` prevents debug builds from overflowing `64 KB`–`128 KB` Flash, while `lto = true`, `codegen-units = 1`, and `panic = "abort"` strip dead code and unwinding tables in `release`.
* **`memory.x` + `link.x`:** Anchors `.text`/`.rodata` at `0x0800_0000` (Flash) and `.data`/`.bss`/stack at `0x2000_0000` (SRAM) so `Reset_Handler` initializes globals and `CPACR` before `main()`.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook / Default Setup:** Using `opt-level = 0` in debug, standard downward-growing stack next to `.bss`, and default `cargo clippy` lints only.
> * **Senior Production Standard:** Enable `opt-level = 1` in `dev`, `linker = "flip-link"` to turn silent stack corruption into an immediate `HardFault`, `defmt` over SWD, and workspace `clippy::pedantic` (`#![warn(clippy::pedantic)]` in [README.md](file:///home/dev/notes/README.md#L301)).
> * **`clippy::pedantic` Trade-Offs:** `pedantic` catches real embedded killers (`cast_possible_truncation`, `cast_sign_loss`, `float_cmp`, `lossy_float_literal`), **but** also flags noisy style lints (`missing_errors_doc`, `module_name_repetitions`, `must_use_candidate`). Production firmware teams enable `pedantic` workspace-wide and selectively `#![allow(...)]` only the documentation/naming noise—never silencing cast or float lints.

### 5. Multi-Language Contrast Matrix: Toolchains & Builds

| Feature | Python | Java | Rust |
| :--- | :--- | :--- | :--- |
| **Toolchain & Build** | `pyenv` + `pip` | `JDK` + Maven/Gradle | **`rustup` + `Cargo`** |
| **Manifests** | `requirements.txt` / `pyproject.toml` | `pom.xml` / `build.gradle` | **`Cargo.toml` + `.cargo/config.toml`** |
| **Target Selection** | Interpreted on host | Platform-neutral `.class` | **Explicit target triple (`thumbv7em-none-eabihf`)** |
| **Flashing & Running** | MicroPython pre-flashed | Not applicable | **`cargo run` → `probe-rs run`** |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

#### Trap 1: Outer `#[...]` vs. Inner `#![...]` Attributes
* **Inner Attribute (`#!` with exclamation mark):** Applies to the **entire enclosing crate, module, or file** and must sit at the very top (`#![no_std]`, `#![no_main]`, `#![forbid(unsafe_code)]`).
* **Outer Attribute (`#` without exclamation mark):** Applies **only to the single item directly below it** (`#[inline]`, `#[derive(Debug)]`, `#[panic_handler]`).

```rust
// ❌ COMPILE ERROR: an inner attribute is not permitted in this context!
#![inline]
fn calculate_speed() -> u8 { 50 }
```

#### Trap 2: The Three Missing Pillars of Bare-Metal `#![no_std]` (Preview: Chapter 9)
Adding only `#![no_std]` removes the OS C runtime (`crt0`) and panic hooks, causing linker errors (even on targets defaulting to `panic = "abort"`, `#[panic_handler]` and `start` are still required):
```text
error: requires `start` lang_item
error: `#[panic_handler]` function required, but not found
error: language item required, but not found: `eh_personality`
```
Provide all **3 mandatory bare-metal pillars** (covered thoroughly in **Chapter 9**):
```rust
#![no_std]  // Pillar 1: Ban the OS standard library
#![no_main] // Pillar 2: Tell the compiler there is no standard OS C runtime

use core::panic::PanicInfo;

// Pillar 3: Define what the CPU does on panic:
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[cortex_m_rt::entry]
fn main() -> ! {
    loop {}
}
```

#### Trap 3: The Myth of `println!` & How Embedded Logging Works (Preview: Chapter 13.2)
`println!("Motor speed: {}", speed);` fails to compile in `#![no_std]` because there is no OS `stdout`, and string-formatting code consumes **15 KB–30 KB of Flash**. Embedded Rust uses two zero-bloat tools (covered in **Chapter 13.2**):
1. **RTT (Real-Time Transfer via `rtt-target`):** Writes bytes into a circular ring buffer in RAM; the debug probe (ST-Link / J-Link) reads RAM over SWD without pausing the CPU (**1–2 µs per log**).
2. **`defmt` (Deferred Formatting):** Format strings (`"Motor duty: {}"`) are never stored on the chip—they stay on your laptop inside the `.elf` file while the MCU sends only a 1-byte ID + raw numeric bytes (**saves up to 90% Flash, runs 10× faster**):
   ```rust
   defmt::info!("Motor initialized at duty: {}", speed);
   ```

### 7. Section 1.2 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **In `thumbv7em-none-eabihf`, what do `none` and `hf` tell `rustc`?**
   * *Answer:* `none` specifies bare-metal silicon with no OS (`#![no_std]`); `hf` enables the **hardware FPU** (`VADD`/`VMUL`, `s0`/`s1`) instead of software float emulation.
2. **Why do embedded release builds set `lto = true` and `panic = "abort"`?**
   * *Answer:* `lto = true` strips dead functions across all crates to save Flash; `panic = "abort"` removes stack-unwinding tables so panics halt immediately.
3. **Why does `#![inline] fn foo() {}` fail to compile?**
   * *Answer:* `#!` is an *inner* attribute for an enclosing crate/module; single-item attributes like `#[inline]` omit the `!`.
4. **What problem does `flip-link` solve that standard `link.x` leaves exposed?**
   * *Answer:* Standard linkers place the Stack above `.bss`/`.data`, so stack overflow silently corrupts globals; `flip-link` places the Stack *below* globals so overflow hits unmapped memory and triggers a `HardFault`.

#### Tier B — Predict Compiler & Hardware Output
1. **What happens on an `STM32F401` (`eabihf`) if startup code jumps to `main()` and runs an `f32` multiply without enabling `CPACR`?**
   * *Answer:* The Cortex-M core raises a **`UsageFault`** (coprocessor disabled) on the first hardware FPU instruction.
2. **What does `rustc --edition 2024` emit for `#![inline]\nfn calculate_speed() -> u8 { 50 }`?**
   * *Answer:* `error: the inline attribute cannot be used on crates` (`help: the inline attribute can only be applied to functions`).

#### Tier C — Spot the Hardware Bug in Production Code
```toml
# .cargo/config.toml on a 64 KB SRAM STM32F4 drone target
[build]
target = "thumbv7em-none-eabi"
[target.thumbv7em-none-eabi]
rustflags = ["-C", "link-arg=-Tlink.x"]
```
```rust
// Cargo.toml has default [profile.dev] (opt-level = 0) and standard linker
```
* *Bug & Fix:* Two bugs: (1) `thumbv7em-none-eabi` disables hardware FPU, forcing 30×–50× slower software `f32` math in flight loops—switch to `thumbv7em-none-eabihf`; (2) `opt-level = 0` + standard linker risks Flash overflow in `dev` and silent `.bss` stack corruption—set `opt-level = 1` and `linker = "flip-link"`.

#### Tier D — Hands-On Firmware Exercises
* Inspect and verify the `#![no_std]` + `#![forbid(unsafe_code)]` starter harness and `memory.x` / `Cargo.toml` profile checklist in [ch01_flight_control_basics.rs](file:///home/dev/notes/rust/excercises/ch01_flight_control_basics.rs), and test compiling it with `rustc --edition 2024 --test`.

---

## 1.3 Variables, Immutability by Default, and Shadowing

### 1. The Physical Intuition

#### Core Mental Model & Intuition: `let`, `let mut`, and Shadowing

#### Immutability by Default (`let`) & Explicit Mutability (`let mut`)
`let` creates an immutable binding—reassigning it fails to compile:
```rust
let target_altitude = 50; // In meters
// target_altitude = 65;  // ❌ ERROR (`E0384`): cannot assign twice to immutable variable
```

To allow a value to change (motor speed, battery percentage, loop counter), explicitly add `mut`:
```rust
let mut current_rpm: u16 = 0;
current_rpm = 1200; // Allowed!
current_rpm = 1850; // Allowed!
```

* **Why force `mut`?**
  1. **Human Clarity:** When auditing 500 lines of flight code, you only need to track variables marked `mut`; everything else cannot change behind your back.
  2. **Compiler Optimization:** Immutable values can live in CPU registers or Flash, saving RAM.
* **NASA Rule #6 Connection** ([README.md](file:///home/dev/notes/README.md#L256-L263)): Always start with plain `let`; add `mut` only when state must vary. Note that `for i in 0..10` loop counters do **not** need `mut`—only external accumulators mutated inside a loop do.

#### Variable Shadowing: Rust's Secret Weapon
Using `let` again with the **same name** creates a brand-new binding that **shadows** the old one:
```rust
let sensor_pin = 4;
let sensor_pin = sensor_pin + 1; // Shadows old `sensor_pin`; now 5!
```
Unlike `let mut`, shadowing gives two major safety advantages:
1. **You can change the Type (without losing type safety):**
   With `let mut`, types cannot change (`let mut distance = 1024; distance = 15.4;` fails). With shadowing, you can transform a raw integer into an `f32` distance step-by-step:
   ```rust
   let distance = 1024;            // 1. Raw integer reading
   let distance = distance as f32; // 2. Convert to float
   let distance = distance * 0.05; // 3. Calibrated cm: 51.2 cm
   ```
   *(Distinct names like `let raw_adc: u16 = 1024; let distance_cm: f32 = (raw_adc as f32) * 0.05;` are equally clean.)*
2. **The result is frozen (immutable) again:** Because every step uses plain `let`, once the conversion finishes, `distance` is locked down and cannot be accidentally corrupted later.

### 2. Preemptive Syntax Training

#### Syntax & Language Mechanics: Storage Classes, Scope, and Definite Assignment

#### The Three Storage Classes: `let` vs. `const` vs. `static`

| Feature | `let` (Local Variable) | `const` (Compile-Time Constant) | `static` (Global Storage) |
| :--- | :--- | :--- | :--- |
| **Memory Location** | Stack (RAM) or CPU Registers (`R0`–`R12`) | None (Inlined into Flash instructions, e.g., `MOV R0, #5`) | Permanent fixed address in Flash (`.rodata`) or RAM (`.data`/`.bss`) |
| **Memory Address** | Temporary stack address | **Has no memory address** | **Permanent fixed memory address** |
| **Lifespan** | Dies when enclosing `{ }` ends | Lives forever (inlined into code) | Lives forever (boot to shutdown) |
| **Evaluation Time** | Runtime | Compile-time by `rustc` | Compile-time initialization |
| **Type Annotation** | Optional (inferred) | **Mandatory** (`const X: u32 = 5;`) | **Mandatory** (`static BUF: [u8; 128] = ...;`) |
| **Naming Convention** | `snake_case` | `UPPER_SNAKE_CASE` | `UPPER_SNAKE_CASE` |
| **Primary Robotics Use** | Local math & sensor transformations | Pin numbers, calibration factors, buffer sizes | Global hardware buffers (DMA/UART), shared ISR state |

* **Practical Robotics Example:**
  ```rust
  const SYSTEM_CLOCK_HZ: u32 = 168_000_000; // 168 MHz (STM32F4)
  const MAX_STEERING_ANGLE_DEG: f32 = 45.0;

  fn calculate_pwm(_duty_cycle: f32) {
      let _current_voltage = read_battery_voltage(); // Runtime immutable variable
  }
  ```
* **The Golden Rule (`const` vs. `let`):**
  * Use **`const`** for hardware pin definitions (`const MOTOR_PWM_PIN: u8 = 9;`), physics/system limits (`const MAX_RPM: u32 = 6000;`), and buffer sizes (`const RX_BUF_SIZE: usize = 64;`).
  * Use **`let`** for all local calculations, function parameters/returns, and intermediate sensor transformations.

#### Embedded `static` Buffer Preview (Chapters 9 & 17)
Because GPS or laptop bytes arrive continuously in the background over **UART** (`TX`, `RX`, `GND`), the chip needs a permanent parking lot at a fixed RAM address from boot to shutdown—hence **`static`**:

```rust
static UART_RX_BUFFER: [u8; 128] = [0; 128];
// │         │              │            │
// │         │              │            └─ VALUE: Repeat `0` exactly 128 times
// │         │              └────────────── TYPE: Fixed array of 128 bytes (§1.4; avoids heap, NASA Rule #3)
// │         └───────────────────────────── NAME: UPPERCASE for static storage
// └─────────────────────────────────────── KEYWORD: Permanent fixed address in memory
```

```text
UART Physical Wiring & Fixed Static RAM Buffer (Preview: Ch 9 & Ch 17):
┌───────────────────────────┐    TX Wire      ┌───────────────────────────┐
│ Microcontroller (Robot)   │ ──────────────► │ Laptop / GPS Sensor       │
│   [ TX ]    [ RX ]        │ ◄────────────── │   [ RX ]    [ TX ]        │
│   [ GND ]                 │ ─────────────── │   [ GND ]                 │
└───────────────────────────┘                 └───────────────────────────┘
0x2000_0000: UART_RX_BUFFER (128 zeroed byte slots in RAM, boot to shutdown)
```

#### Variable Scope (`{ ... }`)
Curly brackets `{ ... }` create a lexical scope; variables declared inside die at `}` and their stack memory is reclaimed immediately:

```rust
let main_motor = 1;

{
    let temporary_boost = 50;
    let _total = main_motor + temporary_boost;
} // ◄── `temporary_boost` DIES right here!

// ❌ ERROR: `temporary_boost` no longer exists here
```
*(Expression blocks that return a value from `{ ... }` are covered in **§1.5** alongside expressions vs. statements.)*

#### Deferred Initialization: Zero Garbage Memory (Definite Assignment Analysis)
In C/C++, uninitialized variables (`int sensor_val;`) read **random electrical noise** left in RAM if a branch misses them. Rust allows deferred initialization, but enforces **Definite Assignment Analysis**—proving every branch assigns a value before it is read:

```rust
let sensor_val: u16; // 1. Declared with explicit type, currently unassigned

if emergency_stop {
    sensor_val = 0;
} else {
    sensor_val = adc_read_pin();
}

// 2. Safe to use! `rustc` proved every branch initialized `sensor_val`:
set_motor_speed(sensor_val);
```
Missing the `else` branch triggers a compile error: `"used binding 'sensor_val' isn't initialized"`. *(In **§1.6**, you'll see how `if/else` as an expression simplifies this to `let sensor_val: u16 = if emergency_stop { 0 } else { adc_read_pin() };`.)*

### 3. Silicon-Level Ground Truth: Constants, Constant Folding, and Inference Cost

1. **`const` Physically Cannot Use Runtime Data:** A `const` must be 100% known on your laptop at compile time—values from sensors, ADC conversions, or function parameters **must** use `let`:
   ```rust
   // ❌ Compile error: sensor values do not exist at compile time!
   // const CURRENT_TEMP: f32 = read_temperature_sensor();

   // ✅ Must use `let`:
   let current_temp: f32 = read_temperature_sensor();
   ```
2. **Constant Folding on `let` (Zero-Cost Abstraction):** In `--release` builds, LLVM propagates immutable `let` values (`let base = 50; let boost = 10; set_motor(base + boost);`) at compile time and emits `set_motor(60);`—**zero RAM, zero add instruction**.
3. **Zero Cost of Type Inference:** `let x: u32 = 5;` and `let x = 5;` compile to the **exact same machine code**—inference exists strictly at compile time.

| Situation | What to Write | Engineering Reason |
| :--- | :--- | :--- |
| **Normal local calculations** | `let total = count * 2;` | Clean and readable; Rust infers directly from `count`. |
| **Decimals on microcontrollers** | `let dist: f32 = 15.4;` *(or `15.4_f32`)* | Avoids slow `f64` software emulation (`§1.4`). |
| **Hardware pins & byte buffers** | `let pin: u8 = 5;` *(or `5_u8`)* | Registers require exact bit-widths (`u8`, `u16`, `u32`). |
| **Ambiguous method calls** | `let val: Result<u8, _> = ...;` | Disambiguates generic methods like `.parse()`. |

### 4. Practical Robotics Case Study: Motor Scaling with `const`, Shadowing & Definite Assignment

```rust
const SYSTEM_CLOCK_HZ: u32 = 168_000_000;     // Flash-inlined 168 MHz clock
const MAX_STEERING_ANGLE_DEG: f32 = 45.0_f32; // Compile-time limit

fn scale_steering_command(raw_count: u16, emergency_stop: bool) -> f32 {
    // 1. Definite Assignment: every branch must initialize `clamped_count`
    let clamped_count: u16;
    if emergency_stop {
        clamped_count = 0;
    } else {
        clamped_count = raw_count;
    }

    // 2. Variable Shadowing: transform u16 -> f32 -> angle, then lock immutable
    let steer = clamped_count;
    let steer = steer as f32;
    let steer = (steer / 4095.0_f32) * MAX_STEERING_ANGLE_DEG;

    let _clock = SYSTEM_CLOCK_HZ;
    steer
}
```

#### Code Walkthrough
* **`SYSTEM_CLOCK_HZ` & `MAX_STEERING_ANGLE_DEG`:** Inlined directly into Flash instructions with zero RAM usage.
* **`clamped_count`:** Demonstrates definite assignment—omitting either branch would fail compilation.
* **`steer` Shadowing Chain:** Safely changes type from integer to `f32` (`§1.4` details `u16`, `f32`, and `as`), leaving the final `steer` immutable.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Declaring `let mut val = 0.0;` at the top of a function and mutating it across 50 lines, or omitting suffixes (`let max_speed = 15.4;`).
> * **Senior Production Standard:** Follow **NASA Rule #6**: bind results once with `if/else` expressions or shadowing (`let steer = ...;`), store hardware constants in Flash-inlined `const`, and annotate `f32`/`u8`/`u16` suffixes explicitly so `i32`/`f64` never slip in.

### 5. Multi-Language Contrast Matrix: Variables & Constants

| Feature | Python | Java | Rust |
| :--- | :--- | :--- | :--- |
| **Default Behavior** | Mutable (`x = 5; x = 10`) | Mutable (`int x = 5;`) | **Immutable** (`let x = 5;`) |
| **To Make Changeable** | Always changeable | Changeable by default | Must write **`let mut`** |
| **To Make Permanent** | Convention only (`PI = 3.14`) | `final int x = 5;` | Default `let` or `const` |
| **Shadowing in Same Scope** | Allowed, changes type dynamically | **Illegal** (duplicate variable) | **Fully Supported** with compile-time type safety |
| **Uninitialized Reads** | `NameError` at runtime | Compiler error on locals | **Zero garbage:** Definite Assignment Analysis |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

1. **Mutating an Immutable `let` (`error[E0384]`):** Reassigning a plain `let` fails at compile time. Start with `let` and add `mut` only when required.
2. **"Cannot Infer Type" Compiler Ambiguity:** When multiple types satisfy a generic method like `.parse()`, give an explicit type annotation (handling the returned `Result` cleanly as covered in **Chapter 5**, rather than calling `.unwrap()`, which violates **NASA Rule #7**):
   ```rust
   // ❌ Compilation Error: "type annotations needed" (`cannot infer type`)
   // let sensor_id = "42".parse();

   // ✅ Solution: Provide an explicit type hint (`Result` handled safely in Ch 5):
   let sensor_id: Result<u8, _> = "42".parse();
   ```
3. **Default `i32` / `f64` Inference Preview:** Unannotated `let pin = 13;` defaults to `i32` (mismatches `u8` hardware pins) and `let speed = 15.4;` defaults to `f64` (triggers slow software float emulation on `f32` MCUs). **§1.4** explains exact suffixes and widths in full.

### 7. Section 1.3 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **Why can `let` benefit from LLVM constant folding in `--release` while `const` still forbids calling `read_temperature_sensor()`?**
   * *Answer:* `const` must evaluate 100% on your laptop at compile time; `let` is a runtime binding that LLVM folds into a literal *only* when its inputs happen to be statically known.
2. **What two things does variable shadowing (`let x = x as f32;`) give you that `let mut` cannot?**
   * *Answer:* It can change the variable's **type** cleanly, and it leaves the resulting binding **immutable** afterward.
3. **What is the difference in physical memory between `const X: u32 = 5;` and `static BUF: [u8; 128] = [0; 128];`?**
   * *Answer:* `const` has no memory address and is inlined into Flash instructions; `static` occupies a permanent fixed address in Flash (`.rodata`) or RAM (`.data`/`.bss`).

#### Tier B — Predict Compiler Output & Memory
1. **What exact error code and message does `rustc` emit for `let x: u8 = 10; x = 20;`?**
   * *Answer:* `error[E0384]: cannot assign twice to immutable variable \`x\``.
2. **In `const GAIN: u32 = 4;`, how many bytes of SRAM does `GAIN` occupy at runtime?**
   * *Answer:* `0 bytes` of SRAM—`const` values are inlined directly into Flash machine instructions (e.g., `MOV`/`MUL` immediates).

#### Tier C — Spot the Hardware Bug in Production Code
```rust
pub fn compute_cutoff_v(raw_adc: u16) -> f32 {
    let v = (raw_adc as f32 / 4095.0) * 3.3; // Compiles cleanly!
    v
}
```
* *Bug & Fix:* `4095.0` and `3.3` lack `_f32` suffixes only because `raw_adc as f32` forces `f32` inference here—if a teammate writes `let v = 3.3;` or `let v = (raw_adc as f64 / 4095.0) * 3.3;` elsewhere, it silently pulls in 30×–50× slower software `f64`. Always write `4095.0_f32` and `3.3_f32` explicitly (or fixed-point millivolts).

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 1.2 (`scale_steering_cdeg`)** in [ch01_flight_control_basics.rs](file:///home/dev/notes/rust/excercises/ch01_flight_control_basics.rs) using definite assignment, `const`, and shadowing without `mut`.

---

## 1.4 Primitive Types: Fixed-Width Integers, Floats, Booleans, and Chars

In **Bare-Metal Embedded Rust**, every bit maps directly to hardware registers, timers, or ADC channels—choosing the wrong type causes silent truncation bugs or 30×–50× FPU slowdowns.

### 1. The Physical Intuition

#### Core Mental Model & Intuition: Fixed-Width Integers vs. C Ambiguity

In C, `int` and `long` sizes are **implementation-defined** (`int` is 16 bits on an 8-bit Arduino Uno AVR, 32 bits on ARM Cortex-M; `long` is 32 or 64 bits depending on OS), causing subtle porting bugs.

**Rust eliminates integer ambiguity** by encoding signedness and exact bit width in every type:
* **Unsigned (`uN`):** Zero or positive only ($0$ to $2^n - 1$).
* **Signed (`iN`):** Two's complement ($-2^{n-1}$ to $2^{n-1} - 1$).
* **Pointer-Sized (`usize` / `isize`):** 32 bits on Cortex-M, 64 bits on x86_64. **Arrays and slices in Rust can only be indexed with `usize`.**

### 2. Preemptive Syntax Training

#### Syntax & Language Mechanics: Widths, Suffixes, Safe Math, Casting, and Compounds

#### Fixed-Width Integers & Hardware Mapping

| Type | RAM Size | Valid Numeric Range | Primary Robotics / Hardware Role |
| :--- | :--- | :--- | :--- |
| `u8` | 1 Byte (8 bits) | `0` to `255` | **Byte Worker:** UART/SPI/I2C bytes, 8-bit PWM (`0..255`), RGB |
| `i8` | 1 Byte (8 bits) | `-128` to `+127` | Small signed offsets |
| `u16` | 2 Bytes (16 bits) | `0` to `65,535` | **Sensor & Timer Specialist:** 10/12-bit ADC (`0..4095`), 16-bit timer `ARR` |
| `i16` | 2 Bytes (16 bits) | `-32,768` to `+32,767` | **Directional Sensors:** 3-axis IMU accel/gyro, temperatures |
| `u32` | 4 Bytes (32 bits) | `0` to `4,294,967,295` | **Architectural Standard:** MMIO registers (`GPIOx_ODR`, `RCC_CR`), 32-bit timers (1-cycle on Cortex-M) |
| `i32` | 4 Bytes (32 bits) | `-2,147,483,648` to `+2,147,483,647` | Signed 32-bit math (also Rust's default integer literal type) |
| `u64` / `i64` | 8 Bytes (64 bits) | `0` to `1.84e19` ($\pm 9.22\text{e}18$) | Microsecond mission uptime counters |
| `u128` / `i128` | 16 Bytes (128 bits) | 128-bit range | Cryptographic / ultra-wide accumulators |
| `usize` / `isize` | 4B (MCU) / 8B (PC) | Target pointer width | Memory offsets and **mandatory array/slice indices** |

```rust
let motor_pwm: u8 = 180;           // Motor speed: 180 / 255 (~70% duty cycle)
let raw_adc: u16 = 3120;           // 12-bit ADC reading (range: 0 to 4095)
let cpu_cycles: u32 = 168_000_000; // 168 MHz clock ticks in 1 second
let imu_accel_z: i16 = -981;       // -9.81 m/s² (gravity downward)
let buffer_index: usize = 0;       // Array index
```

> [!TIP] Readability with Numeric Underscores
> `_` works in any base (`168_000_000`, `0b1111_0000_u8`, `0x4002_1000_u32`) with zero runtime impact—the compiler strips underscores during parsing.

#### Literal Suffixes & Base Notations
Unannotated integers default to `i32` and floats to `f64`. Glue the exact type directly onto literals with suffixes:

```rust
let duty_cycle = 200_u8;          // Explicitly 1 byte (u8)
let timer_ticks = 65000_u16;      // Explicitly 2 bytes (u16)
let address = 0x4002_1000_u32;    // Explicitly 4 bytes (u32)
let target_voltage = 3.3_f32;     // Single-precision (Hardware FPU native!)

let hex_mask: u8   = 0xFF;        // Hexadecimal (255) — compact addresses & 32-bit masks
let bin_flags: u8  = 0b1010_0101; // Binary — inspect individual GPIO pin flags
let octal_val: u16 = 0o777;       // Octal (511)
let ascii_byte: u8 = b'R';        // Byte literal for ASCII 'R' (82)
```
Base notation has **zero effect** on silicon speed, size, or cost—`255`, `0xFF`, and `0b1111_1111` compile to the exact same `11111111` bits.

#### Mission-Critical Safe Overflow Arithmetic
Standard `+` **panics in debug mode** (`cargo build`) and **silently wraps in release mode** (`cargo build --release`). Choose explicit behavior:

1. **Saturating Math (`.saturating_add`) — The Volume Knob & Motor Throttle:** Clamps at the ceiling instead of wrapping:
   ```rust
   let current_speed: u8 = 250;
   let commanded_speed = current_speed.saturating_add(20);
   // `commanded_speed` is clamped to 255! (If a wind gust adds +20 at 250 throttle,
   // wrapping to 14 would drop the drone out of the sky; saturating stays safe at 255.)
   ```
2. **Checked Math (`.checked_add`) — Asking Permission First:** Returns `Some(answer)` or `None` (ideal for untrusted sensor/radio packets; **Preview: Ch 4–5 `Option`/`match`**):
   ```rust
   let sensor_val: u8 = 250;
   match sensor_val.checked_add(10) {
       Some(val) => { /* Safe to use `val` */ }
       None => { /* OVERFLOW DETECTED! Trigger safety shutdown without crashing */ }
   }
   ```
3. **Wrapping Math (`.wrapping_add`) — The Wall Clock & Hardware Timers:** Rolls over cleanly for timers, wheel encoders, and rolling timestamps:
   ```rust
   let hardware_tick: u8 = 255;
   let next_tick = hardware_tick.wrapping_add(1); // Explicitly 0
   ```
4. **Overflowing Math (`.overflowing_add`) — The Calculation + Red Flag:** Returns `(result, did_overflow)` mirroring the CPU ALU's Overflow Flag:
   ```rust
   let (result, did_overflow) = 250_u8.overflowing_add(20); // result = 14, did_overflow = true
   ```
5. **The Asymmetric Signed Trap (`i16::MIN.abs()`):** Because `i16` spans **`-32,768` to `+32,767`**, there is **no `+32,768`** in `i16`! On a hard drone impact that saturates an IMU axis to `-32,768`, calling `accel.abs()` or `-accel` **panics in debug** and **stays `-32,768` in `--release`**. Use `.saturating_abs()` (clamps to `+32,767`) or `.unsigned_abs()` (returns `32,768_u16` cleanly).

#### Floats (`f32`, `f64`), Booleans (`bool`), and Characters (`char` vs. `u8` / `b"..."`)
* **Floats:** `f32` (32-bit, ~6–9 decimal digits) vs. `f64` (64-bit, ~15–17 digits, Rust's default).
* **Booleans (`bool`):** `true` / `false`; takes **1 byte (8 bits)** in RAM (not 1 bit) because RAM is byte-addressable.
* **Characters (`char`) vs. Bytes (`u8` / `b"..."`):** Unlike C (`sizeof(char) == 1`), Rust's `char` is a **4-byte Unicode Scalar Value** (`'🦀'`, `'字'`, `'A'` = `0x0000_0041`). In ASCII, `'A'` is `65`, written in hex as `0x41` ($(4 \times 16^1) + (1 \times 16^0) = 65$) or binary `0b0100_0001`:
  ```rust
  let unicode_char: char = 'A'; // ❌ 4 BYTES in RAM (0x0000_0041)
  let ascii_byte: u8 = b'A';    // ✅ 1 BYTE in RAM  (0x41 = 65)
  ```
  Hardware buses (`UART`, `SPI`, `I2C`, GPS NMEA) transmit raw `u8` bytes, not UTF-8 text (`&str`). Never use `char` arrays on buses; use **`b'A'`** or **byte string literals `b"HELLO"`** (`&'static [u8; 5]`, `[72, 69, 76, 76, 79]`).

#### Type Casting: The Silent Truncation Trap (`as` vs. `TryFrom`)
In Rust, **implicit type conversion is forbidden** (`let small: u8 = 1000_u16;` fails to compile).
* **`as` (Blunt Chainsaw):** Forces narrowing without checking (`1000_u16 as u8` silently becomes `232`).
* **`TryFrom` (Safety-Critical Solution):** Already in the Rust 2021/2024 prelude (part of zero-dependency `core`), checking bounds and returning `Ok(val)` or `Err(_)`:
  ```rust
  let adc_reading: u16 = 1000;
  match u8::try_from(adc_reading) {
      Ok(safe_byte) => { /* Only runs if 0..=255 */ }
      Err(_) => { /* Gracefully handle out-of-range error */ }
  }
  ```

> [!CAUTION] NASA Casting Rule of Thumb
> Use `as` only when **widening** (`my_u8 as u32`). **Never** use `as` to narrow unless mathematically proven in range; use `TryFrom` or explicit clamping instead.

#### Compound Primitives: Tuples, Arrays, Unit `()`, and Hardware Helpers
* **Tuples `(T1, T2, ...)`:** Fixed-length groups of **different types**:
  ```rust
  let gps_packet: (f32, f32, u8, bool) = (28.6139, 77.2090, 9, true);
  let lat = gps_packet.0;
  let (latitude, longitude, sat_count, fix_ok) = gps_packet; // Destructuring
  ```
  *Annotation vs. Suffixes:* Annotating the tuple on the left (`let gps: (f32, f32, u8, bool) = (...);`) is **recommended**—clean and safe. Writing both is redundant; relying on suffixes alone risks forgetting one; omitting both falls back to `(f64, f64, i32, bool)`, doubling RAM from 12 to **24 bytes** and running **30×–50× slower**.
* **Fixed-Size Arrays `[T; N]`:** Contiguous values of the **exact same type** (`let motor_speeds: [u8; 4] = [120, 150, 150, 120];` or repeat `[0; 128]`). Out-of-bounds access `motor_speeds[4]` fails at compile time for constant indices, or panics safely at runtime for dynamic indices instead of corrupting RAM.
* **The Unit Type `()` (Zero-Sized Type / ZST):** An empty tuple taking **0 bytes** (`core::mem::size_of::<()>() == 0`). Functions without a return value implicitly return `()`. Unlike `void` in C/Java, `()` is a first-class type usable in `Result<(), MotorError>` (**Preview — Chapter 5**):
  ```rust
  fn start_motor() -> Result<(), MotorError> {
      if is_battery_dead() {
          return Err(MotorError::NoPower);
      }
      Ok(()) // Returns success with zero memory overhead!
  }
  ```
  * **Preview — The Typestate Pattern (Chapter 8):** ZSTs (`struct Input; struct Output;`) combined with `struct Pin<Mode>` enforce at compile time that `button_pin.set_high()` on a `Pin<Input>` fails to compile—**zero RAM, zero CPU cycles** (covered in **Chapters 7–8**):
    ```rust
    struct Input;  // 0 bytes in RAM
    struct Output; // 0 bytes in RAM
    struct Pin<Mode> { pin_number: u8, _mode: Mode }

    impl Pin<Output> {
        fn set_high(&mut self) { /* Only compiled for Output! */ }
    }
    ```
* **Built-in Hardware Helper Methods (Preview — Chapter 3):** Integers also provide `u8::MAX` (`255`), `u8::MIN` (`0`), `.count_ones()`, `.leading_zeros()`, and `.swap_bytes()` (explored in depth in **Chapter 3**).

### 3. Silicon-Level Ground Truth: Overflow, IEEE-754 FPU, Endianness, and Stack Layout

1. **The 8-Bit Overflow Problem & Ariane 5:**
   ```text
     255  =  1 1 1 1 1 1 1 1
   +   1  =  0 0 0 0 0 0 0 1
   ─────────────────────────
     256  = [1] 0 0 0 0 0 0 0 0  ──► The 9th bit is dropped! An 8-bit register reads 0!
   ```
   > [!WARNING] Real-World Case: Ariane 5 Flight 501 (1996)
   > Ariane 5 exploded 37 seconds after launch because a 64-bit float velocity was cast into a 16-bit signed integer (`i16`), exceeding `32,767` and crashing the flight computer.

2. **IEEE-754 `f32` Layout & Microcontroller FPU Reality:**
   ```text
   32-Bit Float (f32) Silicon Layout:
   ┌───────┬─────────────────┬───────────────────────────────────────────┐
   │ 1 bit │ 8 bits          │ 23 bits                                   │
   │ Sign  │ Exponent        │ Mantissa / Fraction                       │
   └───────┴─────────────────┴───────────────────────────────────────────┘
   ```
   * **No-FPU Chips** (Cortex-M0, Cortex-M3): Every float op (`+`, `-`, `*`, `/`) is software-emulated (dozens to 100+ clock cycles).
   * **Single-Precision FPU Chips** (Cortex-M4F, STM32F401): `f32` `+`, `-`, `*` finish in **1 cycle** (`/` takes ~14 cycles); **`f64` is still software-emulated (up to 30×–50× slower)**.
   * **Float Poisoning (`NaN`, `Inf`, and Denormals):** An invalid math op (`0.0_f32 / 0.0_f32` or `sqrt(-0.1)`) yields **`NaN`** (*Not a Number*). In IEEE-754, **every comparison with `NaN` returns `false`** (`NaN < 3.1_f32` is `false`, `NaN > 4.2_f32` is `false`), silently bypassing `< 3.1` safety cutoffs! Always validate sensor/PID floats with **`.is_finite()`** (rejects both `NaN` and `±Inf`). Also note that tiny near-zero **denormal** floats ($< 1.18 \times 10^{-38}$) can stall some FPUs into slow microcode unless flushed to zero (`FPSCR.FZ`).
   * **Fixed-Point Alternative:** Use millivolts (`3300_u16`) instead of volts (`3.3_f32`), or millimeters (`1540_u32`) instead of meters (`1.54_f32`).

3. **Little-Endian `char` vs. `u8` in SRAM:**
   ```text
   Little-Endian MCU SRAM:
   Rust char 'A' (4 Bytes, 0x0000_0041):  [ 0x41 | 0x00 | 0x00 | 0x00 ]
   Rust byte b'A' (1 Byte, 0x41):         [ 0x41 ]
   ```

4. **`as u8` Bit Truncation in Silicon (`1000_u16` → `232`):**
   ```text
     1000 in binary (16 bits):   0000 0011  1110 1000
                                 └─High─┘   └─Low──┘
     `as u8` drops top 8 bits ──────┘          ▼
     Result in `small_val`:                 1110 1000  =  232 in decimal!
   ```

5. **Zero-Heap Tuple Stack Layout (`gps_packet: (f32, f32, u8, bool)`):**
   ```text
   Physical RAM Layout (12 Bytes on CPU Stack, Zero Heap):
   ┌──────────────┬──────────────┬────────┬────────┬─────────────────────────┐
   │ f32 (4 bytes)│ f32 (4 bytes)│ u8 (1B)│bool(1B)│ 2 bytes padding         │
   │ Latitude     │ Longitude    │ Sats   │ Valid  │ (for 32-bit alignment)  │
   └──────────────┴──────────────┴────────┴────────┴─────────────────────────┘
   ```
   Python allocates tuples on the heap (120+ bytes with `PyFloatObject` headers/refcounts); Java allocates heap objects with GC pauses. Rust puts all 12 bytes on the **Stack** and reclaims them by adjusting `SP` in **1 clock cycle**.

### 4. Practical Robotics Case Study: 12-Bit ADC & Sensor Signal Chain (Preview: Chapter 20)

Microcontrollers only understand binary (`0` and `1`), not continuous voltages. Here is how a `15.4 cm` obstacle becomes `15.4_f32` via a **12-bit ADC** ($2^{12} = 4096$ steps → `0..4095`, vs. 1-bit `0..1` or 8-bit Arduino `0..255`):

```text
1. Physical World : Obstacle at 15.4 cm
         │
         ▼
2. Analog Sensor  : Infrared detector outputs 1.54 V
         │
         ▼
3. 12-Bit ADC     : Slices 0 V – 3.3 V into 0 – 4095
         │          (1.54 V / 3.3 V) * 4095 = Raw Integer 1911
         ▼
4. Rust Firmware  : Converts 1911 -> 1.54 V -> 15.4 cm
```

| Physical Pin Voltage | Raw ADC Integer (`u16`) | Electrical Meaning |
| :--- | :--- | :--- |
| `0.0 V` | `0` | Ground (`0 V`) |
| `1.65 V` | `2047` | Halfway voltage |
| `3.3 V` | `4095` | Maximum operating voltage |

```rust
// 1. Read raw 12-bit ADC integer from hardware pin (Preview: Chapter 20):
let raw_adc: u16 = 1911; // e.g. adc.read_pin()

// 2. Widen u16 -> f32 safely and convert raw count (0..4095) into voltage:
let voltage: f32 = (raw_adc as f32 / 4095.0_f32) * 3.3_f32; // 1.54 V

// 3. Sensor datasheet formula: Voltage -> Centimeters (shadowing locks final result):
let distance_cm: f32 = voltage * 10.0_f32; // 15.4 cm!
```

#### Code Walkthrough
* **`raw_adc: u16`:** A 12-bit sample (`0..4095`) overflows `u8` (`255`), so `u16` is the exact tightest width.
* **`raw_adc as f32`:** Safe widening cast (`u16 → f32` preserves every integer value `0..4095` exactly).
* **`4095.0_f32` & `3.3_f32`:** Explicit `_f32` suffixes prevent fallback to software-emulated `f64`.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Using `f32` everywhere for voltages/distances, `.abs()` on signed sensors, `as u8` narrowing casts, and bare `< threshold` float checks.
> * **Senior Production Standard:** Use **fixed-point integers** (`millivolts: u16`, `millimeters: u32`) on no-FPU MCUs; use `.unsigned_abs()` / `.saturating_abs()` to survive `i16::MIN`; validate floats with `.is_finite()` against `NaN`/`Inf`; and replace narrowing `as` with `TryFrom` or bounded `.clamp()`.

### 5. Multi-Language Contrast Matrix: Primitives & Casting

| Feature | Python | Java | Rust |
| :--- | :--- | :--- | :--- |
| **Integer Widths** | Arbitrary-precision heap `int` | Signed only (`byte`, `short`, `int`, `long`) | **Explicit signed & unsigned (`u8`–`u128`, `i8`–`i128`, `usize`)** |
| **Overflow** | Seamless promotion (heap cost) | Silent wrap | **Panic in debug / wrap in release + `.saturating_*`/`.checked_*`** |
| **Default Float** | 64-bit `float` | `double` (64-bit) | **`f64` (annotate `f32` on 32-bit MCUs!)** |
| **Char vs. Byte** | 1-char `str` (heap object) | 2-byte UTF-16 `char` | **4-byte Unicode `char` vs. 1-byte `u8` (`b'A'`)** |
| **Narrowing Cast** | Dynamic `int()` | `(byte) val` silent truncation | **Explicit `as` (truncates) or safe `TryFrom`** |
| **Tuples & Arrays** | Heap `PyTupleObject` / `list` | No tuples; heap arrays | **Zero-heap stack tuples `(T1, T2)` & `[T; N]`** |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

#### Trap 1: The Hidden `f64` & `i32` Inference Traps
* `let speed = 15.4;` defaults to **`f64`**, forcing **software math emulation (30×–50× slower)** on single-precision Cortex-M4F/M7 FPUs. Always write `15.4_f32` or `: f32`.
* `let pin = 13;` defaults to **`i32`**, causing type mismatches with `u8` pin/byte APIs. Always write `13_u8` or `: u8`.

#### Trap 2: The Signed-to-Unsigned `as` Reinterpretation Trap
`as u16` keeps the exact same two's complement bits—reinterpreting `-50_i16` (`1111 1111 1100 1110`) as **`65,486_u16`** and slamming motors to full speed!
```text
The Signed Reinterpretation Trap:
  Input Value (i16)  : -50   ──► Binary: 1111 1111 1100 1110
                                          │
                                 `as u16` keeps identical bits!
                                          ▼
  Output Value (u16) : 65486 ──► Binary: 1111 1111 1100 1110  ──► Motors slam to MAX RPM!
```
**Fix:** Clamp negatives explicitly or use `TryFrom`:
```rust
let gyro_offset: i16 = -50;
// ✅ FIX 1: Explicit clamping:
let safe_pwm: u16 = if gyro_offset < 0 { 0 } else { gyro_offset as u16 };
// ✅ FIX 2: TryFrom:
let safe_pwm: u16 = u16::try_from(gyro_offset).unwrap_or(0);
```

#### Trap 3: String Literals (`"..."`) vs. Byte String Literals (`b"..."`) (Preview: Chapter 3.1)
```rust
// ❌ COMPILE ERROR (`E0308`): expected `&[u8]`, found `&str`
// uart.write("AT+RESET\r\n");

// ✅ CORRECT: Byte string literal produces raw `u8` bytes (`&'static [u8; 10]`)
uart.write(b"AT+RESET\r\n");
```

| Syntax | Type | Physical Memory | Embedded Hardware Usage |
| :--- | :--- | :--- | :--- |
| `"HELLO"` | `&str` | UTF-8 text slice | Screen displays, log formatting |
| `b"HELLO"` | `&'static [u8; 5]` | Raw byte array (`[72, 69, 76, 76, 79]`) | UART serial, SPI, radio packets, AT commands |

#### Trap 4: Passing Large Arrays by Value (`[u8; 1024]`) vs. Slices (`&[u8]`) (Preview: Chapters 2.3 & 3.1)
In Rust, `[T; N]` is a **stack value type**, not a heap reference. Passing `buffer: [u8; 1024]` by value copies `1,024` bytes onto a `2 KB` MCU stack:
```text
Microcontroller RAM (2 KB Stack limit):
┌─────────────────────────────────────────────────────────────┐
│ Stack Top (0x20000800)                                      │
│ ├── main() stack frame: rx_data [1024 bytes]                │
│ └── parse_telemetry_packet() stack frame: [1024 bytes copy] │
│     💥 CRASH! STACK OVERFLOW! Collided with program RAM!    │
└─────────────────────────────────────────────────────────────┘
```
Chapters 2 & 3 solve this with **borrowed slices (`buffer: &[u8]`)**—an 8-byte pointer+length with **zero memory copying**.

### 7. Section 1.4 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **Why is `let speed = 15.4;` dangerous on an STM32F4 Cortex-M4F?**
   * *Answer:* It defaults to `f64`, which has no hardware circuit on a single-precision FPU and drops to 30×–50× slower software emulation.
2. **Which safe arithmetic method fits a motor throttle vs. a rolling hardware timer?**
   * *Answer:* `.saturating_add()` clamps throttle at `255` without wrapping to `0`; `.wrapping_add()` models rolling timers explicitly.
3. **Why is `u16::try_from(gyro_offset)` safer than `gyro_offset as u16`?**
   * *Answer:* `as u16` reinterprets `-50_i16` as `65,486`, whereas `TryFrom` catches negative values with `Err`.
4. **Why can `NaN < 3.1_f32` silently bypass a low-battery failsafe, and why does `i16::MIN.abs()` crash?**
   * *Answer:* Every IEEE-754 comparison with `NaN` returns `false` (use `.is_finite()`); `i16` spans `-32,768..=+32,767`, so `+32,768` does not exist in `i16` (use `.unsigned_abs()` or `.saturating_abs()`).

#### Tier B — Predict Compiler Output & Memory
1. **What value does `1000_u16 as u8` produce, and how many bytes does `('A', b'A')` occupy before alignment padding?**
   * *Answer:* `1000_u16 as u8` truncates to `232` (`0xE8`); `'A'` (`char`) is `4` bytes and `b'A'` (`u8`) is `1` byte (`5` payload bytes, padded to `8` bytes on 32-bit targets).
2. **What is the stack size of `(f32, f32, u8, bool)` vs. `(f64, f64, i32, bool)` on 32-bit ARM?**
   * *Answer:* `12 bytes` (`4+4+1+1 + 2 pad`) vs. `24 bytes` (`8+8+4+1 + 3 pad`)—doubling stack footprint and forcing software `f64` math.

#### Tier C — Spot the Hardware Bug in Production Code
```rust
pub fn throttle_from_sensor(raw_pitch_cmd: i16, battery_v: f32) -> u8 {
    if battery_v < 3.1_f32 { return 0; }
    raw_pitch_cmd as u8
}
```
* *Bug & Fix:* Three silent killers: (1) `battery_v = f32::NAN` passes `NaN < 3.1_f32` (`false`), keeping motors spinning on a dead ADC; (2) `raw_pitch_cmd = -1` becomes `255` (`as u8` keeps low byte `0xFF`); (3) `raw_pitch_cmd = 256` wraps to `0`. Fix: check `!battery_v.is_finite() || battery_v < 3.1_f32`, clamp negatives to `0`, and use `u8::try_from(raw_pitch_cmd).unwrap_or(255)`.

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 1.3 (`adc_to_millivolts` & `safe_imu_magnitude`)** in [ch01_flight_control_basics.rs](file:///home/dev/notes/rust/excercises/ch01_flight_control_basics.rs), testing `0`, `4095`, `i16::MIN`, and `f32::NAN`.

---

## 1.5 Functions, Expressions vs. Statements, and Return Values

Unlike Java (methods inside classes) or Python (dynamic `def` objects), Rust functions are standalone AOT-compiled building blocks, and **Rust is an expression-oriented language**.

### 1. The Physical Intuition

#### Core Mental Model & Intuition: Statements vs. Expressions & Semicolons

| Dimension | Statement (`stmt`) | Expression (`expr`) |
| :--- | :--- | :--- |
| **Purpose** | Performs an action or declares an item | Computes and produces a value |
| **Ending Semicolon?** | **Yes (`;`)** | **No** (omits `;`) |
| **Value Produced** | Nothing (evaluates to Unit `()`) | The computed result (e.g., `42`, `3.3_f32`) |
| **Can Bind to `let`?** | No (`let x = (let y = 5);` is illegal) | Yes (`let x = 5 + 3;` binds `8`) |
| **Examples** | Variable declarations (`let`), item definitions | Math, function calls, blocks `{ }`, `if/else` |

> [!CAUTION] The Semicolon Turns Values into Nothing!
> A semicolon `;` tells the compiler: *"Take the expression's value, **throw it in the trash**, and evaluate to `()`!"*

* **Implicit Tail Return (Idiomatic):** The final expression in a function body without `;` is returned automatically (`cargo clippy` flags an explicit `return` on the final line as `unneeded return statement`).
* **Explicit Early Return (`return val;`):** Used for **Guard Clauses & Safety Checks** at the top of a function, preventing 5-level nested *"Pyramid of Doom"* `if` blocks.

### 2. Preemptive Syntax Training

#### Syntax & Language Mechanics: Signatures, Blocks, Returns, and Directives

#### Mandatory Type Signatures
```rust
fn calculate_motor_thrust(voltage: f32, current: f32) -> f32 {
    voltage * current * 0.85_f32
}
```
```text
Anatomy of a Rust Function:
 fn  calculate_motor_thrust ( voltage: f32 , current: f32 ) ->  f32  { ... }
 │   └──────────┬─────────┘   └────────┬─────┘ └────────┬────┘  └───┬──┘
Keyword     Function Name          Parameter 1      Parameter 2  Return Type
```
Parameter types and non-`()` return types are **100% mandatory** (no inference across function boundaries) to guarantee:
1. **Explicit Hardware Contracts:** Prevents accidentally passing `i32` into a `u8` PWM function.
2. **Fast Compilation:** Each function is type-checked independently.
3. **Living Documentation:** Inputs and outputs are visible from the signature alone.

#### Expression Blocks (`{ ... }`)
Unlike Python and Java, any `{ ... }` block is an **expression** that yields its final semicolon-free line while freeing temporary locals immediately:

```rust
let motor_rpm = {
    let battery_voltage = 11.1_f32; // 3S LiPo battery
    let motor_kv = 920.0_f32;       // Drone motor rating

    battery_voltage * motor_kv      // <-- NO semicolon! This value flows out!
};
// `motor_rpm` is 10212.0_f32; `battery_voltage` and `motor_kv` are already freed!
```

#### Implicit Tail Returns vs. Explicit Early Guard Clauses
```rust
// 1. Implicit Tail Return:
fn battery_percentage(voltage: f32) -> f32 {
    let normalized = (voltage - 3.0_f32) / (4.2_f32 - 3.0_f32);
    normalized * 100.0_f32 // Tail expression: directly returned
}

// 2. Explicit Early Return (Guard Clauses):
fn compute_steering_angle(obstacle_distance_cm: u16, raw_angle: f32) -> f32 {
    if obstacle_distance_cm < 20 {
        return 90.0_f32; // Emergency obstacle bailout!
    }
    if obstacle_distance_cm > 4000 {
        return 0.0_f32;  // Sensor malfunction: hold straight
    }
    raw_angle * 0.8_f32  // Normal flight control math (Tail Return)
}
```

#### Returning Multiple Values & Compound Data
1. **Tuples:** Zero heap allocation (unlike Python's `PyTupleObject`); returned in CPU registers:
   ```rust
   fn get_gps_coordinates() -> (f32, f32) {
       let latitude = 28.6139_f32;
       let longitude = 77.2090_f32;
       (latitude, longitude)
   }
   let (lat, lon) = get_gps_coordinates();
   ```
2. **Fixed-Size Arrays:**
   ```rust
   fn read_all_sonar_sensors() -> [u16; 4] {
       [1020, 2045, 1890, 4010]
   }
   ```
3. **Named Structs (5+ Fields — Preview: Chapter 4):**
   ```rust
   struct ImuTelemetry { accel_x: i16, accel_y: i16, accel_z: i16, gyro_z: i16 }

   fn read_imu() -> ImuTelemetry {
       ImuTelemetry { accel_x: 12, accel_y: -4, accel_z: 980, gyro_z: 0 }
   }
   ```
4. **Success Data OR Hardware Errors (`Result<T, E>` — Preview: Chapter 5):**
   ```rust
   enum SensorError { Timeout, BusCollision }

   fn read_distance_sensor() -> Result<u16, SensorError> {
       if is_sensor_timed_out() {
           Err(SensorError::Timeout)
       } else {
           Ok(154)
       }
   }
   ```

#### NASA Power of 10 Rules #4 & #1, `const fn`, and Diverging Functions (`-> !`)
* **NASA Rule #4 (Functions `< 60` Lines):** Every function fits on one screen so safety checks are inspectable at a glance. Inlining makes modularity zero-cost.
* **NASA Rule #1 (Eliminate All Recursion):** Microcontrollers lack virtual memory (`32 KB–256 KB` RAM), so unbounded recursive stack frames cause Stack Overflow crashes:
  ```rust
  // ❌ BANNED UNDER NASA RULE #1: Recursive Fibonacci
  fn fibonacci_bad(n: u32) -> u32 {
      if n <= 1 { return n; }
      fibonacci_bad(n - 1) + fibonacci_bad(n - 2) // Stack can blow up in flight!
  }

  // ✅ NASA-COMPLIANT: Bounded Iterative Loop
  fn fibonacci_safe(n: u32) -> u32 {
      if n <= 1 { return n; }
      let mut prev = 0_u32;
      let mut curr = 1_u32;
      for _ in 2..=n {
          let next = prev.saturating_add(curr);
          prev = curr;
          curr = next;
      }
      curr
  }
  ```
* **Compile-Time Functions (`const fn`):** Dual-nature—executes **at compile time** when initializing a `const`/`static` (compiling to `MOV R0, #167999` with zero runtime division and compile-time divide-by-zero checks), and as a **normal runtime** function when given dynamic arguments:
  ```rust
  const fn calculate_timer_reload(cpu_freq_hz: u32, target_freq_hz: u32) -> u32 {
      (cpu_freq_hz / target_freq_hz) - 1
  }
  const TIMER_RELOAD_1KHZ: u32 = calculate_timer_reload(168_000_000, 1_000);
  ```
* **Diverging Functions (`-> !`):** Bare-metal firmware never exits to an OS (exiting `main()` would execute unprogrammed Flash and crash). The **Never Type (`!`)** marks functions that never return, used in three places:
  1. **Main Entry Point (`#![no_main]` + `#[cortex_m_rt::entry]`):**
     ```rust
     #[cortex_m_rt::entry]
     fn main() -> ! {
         let _peripherals = init_hardware();
         loop {
             read_sensors();
             update_pid();
             drive_motors();
         }
     }
     ```
  2. **Panic Handler (`#[panic_handler]`):**
     ```rust
     #[panic_handler]
     fn panic(_info: &core::panic::PanicInfo) -> ! {
         disable_motors();
         loop {}
     }
     ```
  3. **Hardware System Reset:** `fn system_reset() -> ! { trigger_silicon_reset(); loop {} }` (writes `SCB->AIRCR`).

### 3. Silicon-Level Ground Truth: ARM AAPCS Calling Convention, Inlining, and `-> !`

```text
ARM Cortex-M Hardware Register Allocation during Function Calls (AAPCS ABI):
┌───────────┬─────────────────────────────────────────────────────────────────┐
│ Register  │ Hardware Role in Function Calls                                 │
├───────────┼─────────────────────────────────────────────────────────────────┤
│ R0        │ Argument 1 (Input)  ─── AND ─── Return Value (Output)           │
│ R1 – R3   │ Arguments 2 – 4 (Inputs; 5+ spill onto RAM Stack!)              │
│ R4 – R11  │ Callee-saved general registers (preserved across calls)         │
│ R13 (SP)  │ Stack Pointer (points to current top of RAM Stack)              │
│ R14 (LR)  │ Link Register (holds return memory address saved by `BL`)       │
│ R15 (PC)  │ Program Counter (address of instruction currently executing)    │
└───────────┴─────────────────────────────────────────────────────────────────┘
```

Tracing `fn to_millivolts(raw_adc: u16, vref: u16) -> u32 { (raw_adc as u32 * vref as u32) / 4095 }`:

```text
CALLER FUNCTION                                 CALLEE FUNCTION (`to_millivolts`)
┌─────────────────────────────────────┐         ┌─────────────────────────────────────┐
│ 1. Load `raw_adc` into Register R0  │         │ 4. Read inputs from R0 and R1       │
│ 2. Load `vref` into Register R1     │         │ 5. Math unit computes result        │
│ 3. Execute `BL to_millivolts`       │───────► │ 6. Write final result into R0       │
│    (Saves next PC address into LR)  │         │ 7. Execute `BX LR`                  │
│ 8. Caller reads answer from R0!     │ ◄───────│    (Jumps back to address in LR)    │
└─────────────────────────────────────┘         └─────────────────────────────────────┘
```

* **Zero RAM Allocated:** Up to **$\le 4$ arguments** stay entirely in `R0`–`R3` (`s0`–`s3` for `f32`); a 5th argument spills onto the RAM Stack, costing clock cycles and stack space (**The Embedded 4-Argument Rule**).
* **Diverging Optimization (`-> !`):** The compiler omits stack restoration and `BX LR` return instructions and discards unreachable code.
* **Function Inlining (`#[inline]`):** In `--release`, LLVM pastes small functions directly into the caller—eliminating `BL` jumps and stack frames:
  ```rust
  #[inline(always)]
  fn adc_to_voltage(raw: u16) -> f32 {
      (raw as f32 / 4095.0_f32) * 3.3_f32
  }
  ```

  | Attribute | What It Tells the Compiler | When to Use in Embedded / Robotics |
  | :--- | :--- | :--- |
  | *(None / Default)* | Cost heuristics inline small functions | Standard application logic, helpers |
  | **`#[inline]`** | Suggests cross-crate inlining to LLVM | Reusable device driver libraries and HAL crates |
  | **`#[inline(always)]`** | **Forces** inlining 100% of the time | Critical 1-cycle loops (e.g., bit-banging GPIO/SPI) |
  | **`#[inline(never)]`** | **Forbids** inlining; forces a real jump | One-time boot init or panic handlers to **save Flash** |

### 4. Practical Robotics Case Study: Safety-Critical Robot Motor Controller

```rust
// 1. Compile-Time Calculation (Zero Runtime Cost)
const fn calculate_timer_period(clock_hz: u32, pwm_freq_hz: u32) -> u32 {
    (clock_hz / pwm_freq_hz) - 1
}

// 84 MHz timer clock, 20 kHz PWM for silent motor operation:
const PWM_PERIOD: u32 = calculate_timer_period(84_000_000, 20_000); // 4199

// 2. NASA Rule #4: Small, Modular Helper Function
#[inline]
fn voltage_to_percentage(battery_volts: f32) -> f32 {
    let min_volts = 3.0_f32;
    let max_volts = 4.2_f32;

    let clamped_volts = if battery_volts < min_volts {
        min_volts
    } else if battery_volts > max_volts {
        max_volts
    } else {
        battery_volts
    };

    ((clamped_volts - min_volts) / (max_volts - min_volts)) * 100.0_f32
}

pub fn compute_motor_pwm(
    commanded_speed: u8,
    obstacle_distance_cm: u16,
    battery_volts: f32,
    emergency_switch_pressed: bool,
) -> u8 {
    if emergency_switch_pressed { return 0; } // Guard 1: E-stop
    if obstacle_distance_cm < 15 { return 0; } // Guard 2: Proximity alert
    if !battery_volts.is_finite() || battery_volts < 3.1_f32 { return 0; } // Guard 3: NaN/Inf + low-battery cutoff

    let battery_pct = voltage_to_percentage(battery_volts);
    let scale_factor = battery_pct / 100.0_f32;
    let scaled = ((commanded_speed as f32) * scale_factor).clamp(0.0_f32, 255.0_f32);

    scaled as u8 // Mathematically bounded in [0.0, 255.0] before narrowing
}
```

#### Code Walkthrough
* **`PWM_PERIOD`:** Computed at compile time (`4199`) with zero runtime division cycles.
* **4 Parameters:** Fits in ARM hardware registers (`R0`, `R1`, FPU `s0`, `R2`) with zero RAM stack spills.
* **Three Early Guards + Safe Tail Return:** Immediately returns `0` on E-stop, close obstacle, or low battery, then clamps `scaled` into `[0.0, 255.0]` before converting to `u8`.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Writing 120-line monolithic `update()` functions with 6+ parameters, runtime timer division (`clock_hz / freq_hz`), and recursive helpers.
> * **Senior Production Standard:** Enforce **NASA Rules #1 & #4** (`< 60` lines, zero recursion), keep hot-path helpers at $\le 4$ arguments so parameters stay in `R0`–`R3` / `s0`–`s3`, precompute divider constants with `const fn`, and guard float inputs with `.is_finite()` before `.clamp()`.

### 5. Multi-Language Contrast Matrix: Functions

| Feature | Python | Java | Rust |
| :--- | :--- | :--- | :--- |
| **Declaration** | `def name(args):` | `public ReturnType name(args)` | **`fn name(args) -> ReturnType`** |
| **Parameter / Return Types** | Optional hints (ignored at runtime) | **Mandatory** | **Mandatory** (omitted return = `()`) |
| **Paradigm & Returns** | Statement-based; explicit `return` | Statement-based; explicit `return` | **Expression-oriented; implicit tail return** |
| **Empty Return Value** | `None` (dynamic object) | `void` (keyword only) | **`()`** (Zero-Sized Type, 0 bytes) |
| **Inlining & Compile-Time** | None / None | Runtime JIT / `static final` | **AOT `#[inline]` & `const fn`** |
| **Never-Returning** | `NoReturn` hint only | Throws exception or infinite loop | **First-class `-> !`** |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

1. **The Semicolon Return Trap (`error[E0308]`):** Adding `;` to a tail expression turns `u16` into `()`:
   ```rust
   // ❌ COMPILE ERROR!
   fn calculate_rpm(gear_ratio: u16, motor_speed: u16) -> u16 {
       gear_ratio * motor_speed; // <-- Semicolon turns u16 into ()!
   }
   ```
   ```text
   error[E0308]: mismatched types
    --> src/main.rs:1:56
     |
   1 | fn calculate_rpm(gear_ratio: u16, motor_speed: u16) -> u16 {
     |    -------------                                       ^^^ expected `u16`, found `()`
     |    |
     |    implicitly returns `()` as its body has no tail or `return` expression
   2 |     gear_ratio * motor_speed;
     |                             - help: remove this semicolon to return this value
   ```
2. **Redundant Tail `return`:** Writing `return a + b;` compiles identically, but `cargo clippy` warns `unneeded return statement`.
3. **Recursion in Firmware:** Violates **NASA Rule #1** and risks Stack Overflow on `32 KB–256 KB` MCUs.

### 7. Section 1.5 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **Why do both `let rpm = { let v = 11.1_f32; v * 920.0_f32 };` and `fn add(a: i32, b: i32) -> i32 { a + b }` omit `;` inside `{ ... }`?**
   * *Answer:* Omitting `;` keeps the line as an expression that yields its value upward; adding `;` turns it into a statement yielding `()`.
2. **What hardware benefit comes from keeping parameters $\le 4$ and marking tiny helpers `#[inline(always)]`?**
   * *Answer:* Up to 4 parameters pass in `R0`–`R3` without spilling to RAM, and `#[inline(always)]` eliminates the `BL`/`BX LR` jump instructions.
3. **Why must bare-metal `fn main() -> !` diverge instead of returning `()`?**
   * *Answer:* There is no OS shell to return to; returning from `main()` would execute unprogrammed Flash/garbage instructions and HardFault.

#### Tier B — Predict Compiler Output & ABI Layout
1. **What error code and message does `rustc` emit for `fn scale(x: u16) -> u16 { x * 2; }`?**
   * *Answer:* `error[E0308]: mismatched types` (`expected u16, found ()`, with help to remove the trailing `;`).
2. **In `compute_motor_pwm(speed: u8, dist: u16, volts: f32, estop: bool) -> u8` on `thumbv7em-none-eabihf`, which CPU registers carry the 4 inputs?**
   * *Answer:* `speed` in `R0`, `dist` in `R1`, `volts` in FPU `s0`, and `estop` in `R2`—zero stack spills.

#### Tier C — Spot the Hardware Bug in Production Code
```rust
const fn timer_arr(clk: u32, hz: u32) -> u32 { (clk / hz) - 1 }
pub fn step_pid(depth: u32) -> u32 {
    if depth == 0 { return 1; }
    depth * step_pid(depth - 1) // Called inside 10 kHz motor ISR!
}
```
* *Bug & Fix:* `step_pid` uses unbounded recursion (**NASA Rule #1** violation), risking stack overflow into `.bss`/`.data` inside a `10 kHz` ISR. Replace with a bounded `for i in 1..=depth.min(MAX_STEPS)` loop using `.saturating_mul()`.

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 1.4 (`timer_reload_const` & `compute_motor_pwm`)** in [ch01_flight_control_basics.rs](file:///home/dev/notes/rust/excercises/ch01_flight_control_basics.rs), verifying `const fn` evaluation, early E-stop guards, and `NaN` protection.

---

## 1.6 Control Flow: `if/else` Expressions, `loop`, `while`, and `for` Iterators

Unlike C, Java, and Python—where `if`, `while`, and `for` are statements—Rust's `if/else` and `loop` are **first-class expressions** that yield values directly into immutable variables and registers.

### 1. The Physical Intuition

#### Core Mental Model & Intuition: `if/else` Expressions & The Three Loops

#### `if/else` as an Expression (Why Rust Has No Ternary `? :`)
In C/Java, setting a variable conditionally requires a mutable variable or `turbo_mode ? 255 : 120`. In Rust, **`if/else` is already an expression** that binds directly to an immutable `let` (**NASA Rule #6**):
```rust
let motor_pwm: u8 = if turbo_mode {
    255
} else {
    120
};
```

#### The Three Loops of Rust

| Loop | Behavior | Embedded Role & Safety |
| :--- | :--- | :--- |
| **`loop { }`** | Unconditional infinite loop (replaces `while (1)` / `while True`) | Standard firmware **super-loop**; can yield values via `break val;` and use `'label:` |
| **`while cond { }`** | Evaluates boolean condition before each iteration | Polled registers/state transitions — **requires timeout bounds (NASA Rule #2)** |
| **`for x in iter { }`** | Bounded iterator over ranges (`0..N`) or arrays | **NASA-compliant fixed bounds** + **zero-cost bounds-check elimination** |

### 2. Preemptive Syntax Training

#### Syntax & Language Mechanics: Branch Rules, Loop Values, Labels, and Iterators

#### Type Consistency, Semicolons, and Missing `else`
1. **Both Branches Must Return the Exact Same Type (`error[E0308]`):**
   ```rust
   // ❌ COMPILE ERROR: `if` and `else` have incompatible types (`u8` vs `u16`)
   let target_speed = if high_gear {
       100_u8
   } else {
       500_u16
   };
   ```
2. **The Semicolon Trap in Branches:** Adding `;` inside `else { 0; }` turns that branch into `()`, mismatching `u8`! Notice where `;` goes:
   * Inside `{ 120 }` / `{ 60 }`: **NO `;`** so the value flows out.
   * At the end `};`: **YES `;`** because `let speed = if ... { ... };` is a `let` statement.
   * Action-only `if { stop_motors(); }`: **YES `;`** inside, **NO `;`** after `}`.
3. **No `else` Branch:** An `if` without `else` evaluates to `()`, so `let speed = if turbo { 255 };` fails to compile.

#### The Infinite Super-Loop (`loop`) & Returning Values with `break`
```rust
// Firmware super-loop: compiles to an unconditional jump (`B label` on ARM / `j label` on RISC-V)
loop {
    read_sensors();
    update_motor_pwm();
}
```
Unlike C, `loop` can yield a value when breaking—eliminating mutable dummy variables (`int calibrated_gyro;`):
```rust
let calibrated_gyro: i16 = loop {
    if imu.is_ready() {
        break imu.read_calibration(); // Breaks AND yields the value!
    }
};
// `calibrated_gyro` is 100% IMMUTABLE and guaranteed valid!
```

> [!NOTE] NASA Rule #2 Bounded Timeout Note
> The snippet above illustrates `loop { break val; }` syntax in isolation. In production flight firmware, **never** wait on hardware in an unbounded `loop`—always enforce a `MAX_RETRIES` counter (`for _ in 0..MAX_RETRIES`) as shown in `wait_for_sensor_ready` below so a disconnected IMU returns a timeout error instead of hanging the CPU.

#### Loop Labels (`'label:`) for Nested Hardware Loops
```rust
pub fn process_telemetry_stream() {
    'mission_loop: loop {
        defmt::info!("Mission running...");

        'uart_rx_loop: loop {
            let byte = uart.read_byte();

            if byte == EMERGENCY_SHUTDOWN_BYTE {
                break 'mission_loop; // Exits OUTER mission loop!
            }
            if byte == PACKET_END_BYTE {
                break 'uart_rx_loop; // Exits INNER rx loop only
            }
        }
    }
    defmt::info!("Motors stopped. Firmware halted.");
}
```
`continue 'mission_loop;` aborts the inner loop and restarts the next outer cycle.

#### Conditional `while` Loops & NASA Rule #2 Bounded Timeouts
Never write `while !i2c_bus.is_tx_empty() {}`—if a wire disconnects or a sensor browns out, the balance loop freezes forever and crashes the robot. Under **NASA Power of 10 Rule #2**, every loop must have a **statically provable upper bound**:

```rust
const MAX_I2C_RETRIES: u32 = 10_000;

// Preview: `&I2cSensor` (Ch 2) and `Result` (Ch 5)
fn wait_for_sensor_ready(sensor: &I2cSensor) -> Result<(), HardwareError> {
    let mut retries: u32 = 0;

    while !sensor.is_ready() {
        retries = retries.saturating_add(1);
        if retries >= MAX_I2C_RETRIES {
            return Err(HardwareError::Timeout); // Bail out cleanly!
        }
    }

    Ok(())
}
```

#### Idiomatic `for` Ranges & Zero-Copy Array Iteration
C-style `for (int i = 0; i < 4; i++)` risks off-by-one bugs (`i <= 4`) and counter mutation. Rust uses **Ranges** and **Iterators**:

```rust
// 1. Half-Open Range `0..4` (0, 1, 2, 3)
for motor_index in 0..4 {
    test_motor(motor_index);
}

// 2. Inclusive Range `1..=5` (1, 2, 3, 4, 5)
for step in 1..=5 {
    run_calibration_step(step);
}

// 3. Reversed Range `(0..4).rev()` (3, 2, 1, 0)
for countdown in (0..4).rev() {
    blink_countdown(countdown);
}

// 4. Direct Array Iteration (Zero-Cost Bounds Elimination)
let motor_pwm_values: [u8; 4] = [180, 200, 200, 180];
for speed in motor_pwm_values {
    apply_pwm_to_gate(speed);
}

// 5. With index via `.iter().enumerate()` (Preview: `&` / `*speed` covered in Chapter 2):
for (motor_id, speed) in motor_pwm_values.iter().enumerate() {
    set_motor_output(motor_id as u8, *speed);
}
```

### 3. Silicon-Level Ground Truth: ARM `IT` Blocks, `B` Jumps, and Bounds Elimination

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│ HOW HARDWARE EXECUTES IF / ELSE: CONDITIONAL BRANCH VS. ARM THUMB-2 IT BLOCK│
│                                                                             │
│ Method A: Standard Branching (Flushes instruction prefetch pipeline)        │
│   CMP R0, #0              ; Compare `turbo_mode` with 0                     │
│   BEQ .L_else             ; Jump to else branch                             │
│   MOV R1, #255            ; motor_pwm = 255                                 │
│   B   .L_continue         ; Jump over else branch                           │
│ .L_else:                                                                    │
│   MOV R1, #120            ; motor_pwm = 120                                 │
│                                                                             │
│ Method B: ARM Thumb-2 "IT" (If-Then) Block (Zero Branching! 1 Cycle!)       │
│   CMP   R0, #0            ; Compare condition                               │
│   ITE   NE                ; If-Then-Else conditional execution mask         │
│   MOVNE R1, #255          ; Execute ONLY if != 0 (1 cycle!)                 │
│   MOVEQ R1, #120          ; Execute ONLY if == 0 (1 cycle!)                 │
└─────────────────────────────────────────────────────────────────────────────┘
```

* **`loop { }`:** `rustc` proves reachability statically (flagging dead code after an infinite `loop`), and emits a pure unconditional jump (`B label` / `j label`).
* **`for` Bounds-Check Elimination:** Manual indexing (`buffer[i]`) forces runtime `i < buffer.len()` checks. With `for item in buffer`, LLVM mathematically proves the iterator stays within bounds and **deletes every runtime bounds check**—100% safety at zero cycle cost.

### 4. Practical Robotics Case Study: Autonomous Obstacle-Scan & Bounded Failsafe Controller

> [!NOTE] Forward-Preview Syntax
> This case study previews `#[derive(...)]` (**Ch 2/Ch 6**), `enum` & `match` (**Ch 4**), `Result` (**Ch 5**), and `.iter()`/`*angle` (**Ch 2**) to show how bounded loops and `if/else` expressions work together in real firmware.

```rust
#[derive(Debug, PartialEq, Copy, Clone)]
pub enum NavCommand {
    FullAhead(u8),
    TurnLeft(u8),
    TurnRight(u8),
    EmergencyStop,
}

#[derive(Debug)]
pub enum SensorError {
    BusTimeout,
    SensorFault,
}

const MAX_POLL_CYCLES: u32 = 5_000;

// NASA Rule #2: Bounded Sensor Poll Helper
fn read_distance_bounded(sensor_ready: bool, raw_reading: u16) -> Result<u16, SensorError> {
    let mut attempts: u32 = 0;

    while !sensor_ready {
        attempts = attempts.saturating_add(1);
        if attempts >= MAX_POLL_CYCLES {
            return Err(SensorError::BusTimeout);
        }
    }
    Ok(raw_reading)
}

// NASA Rule #6: `if/else` Expression binds directly to IMMUTABLE NavCommand
pub fn evaluate_navigation_path(
    obstacle_ahead_cm: u16,
    obstacle_left_cm: u16,
    obstacle_right_cm: u16,
    battery_critical: bool,
) -> NavCommand {
    let decision: NavCommand = if battery_critical {
        NavCommand::EmergencyStop
    } else if obstacle_ahead_cm > 50 {
        NavCommand::FullAhead(200)
    } else if obstacle_left_cm > obstacle_right_cm {
        NavCommand::TurnLeft(140)
    } else if obstacle_right_cm >= 20 {
        NavCommand::TurnRight(140)
    } else {
        NavCommand::EmergencyStop
    };

    decision
}

// Multi-Angle Servo Radar Sweep with bounds-eliminated `for` iteration
pub fn scan_surroundings() -> [u16; 4] {
    let scan_angles: [u16; 4] = [0, 45, 90, 135];
    let mut scan_results: [u16; 4] = [0; 4];

    for (i, angle) in scan_angles.iter().enumerate() {
        set_servo_angle(*angle);
        let distance = match read_distance_bounded(true, 42) {
            Ok(dist) => dist,
            Err(_) => 0, // Timed-out sensor treated as immediate obstacle (failsafe)
        };
        scan_results[i] = distance;
    }

    scan_results
}
```

#### Code Walkthrough
* **`read_distance_bounded`:** Enforces `MAX_POLL_CYCLES = 5_000` with `.saturating_add(1)` so a hung sensor cleanly returns `Err(SensorError::BusTimeout)` instead of locking the CPU.
* **`evaluate_navigation_path`:** Uses `if/else` as an expression to bind an immutable `NavCommand` in one shot.
* **`scan_surroundings`:** Sweeps `[0, 45, 90, 135]` using bounds-eliminated iteration and treats any sensor timeout as `0 cm` (immediate failsafe stop).

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Writing `while !spi.tx_empty() {}` busy-waits, manual `i += 1` `u8` loops, and `let mut res; if c { res = a; } else { res = b; }`.
> * **Senior Production Standard:** Enforce **NASA Rules #2 & #6**—bind decisions directly via `if/else` expressions, iterate slices with `for item in slice` for bounds-check elimination (or `.get_mut(i)`), and guard every hardware wait with `MAX_POLL_CYCLES` + `.saturating_add(1)`.

### 5. Multi-Language Contrast Matrix: Control Flow

| Feature | Python | Java | Rust |
| :--- | :--- | :--- | :--- |
| **`if/else` Produces Value?** | Ternary only (`x if c else y`) | Ternary only (`c ? x : y`) | **Yes! `if/else` is a native expression** (no `? :`) |
| **Branch Type Matching** | Dynamic (any type) | Ternary requires common type | **Strictly enforced at compile time** |
| **Infinite Loop & Value** | `while True:` / No value | `while (true)` / No value | **`loop { }`** + **`break value;`** |
| **Labeled Loops** | No | `label: for(...)` + `break label;` | **`'label: loop` + `break 'label;`** |
| **Traditional C `for`** | No | `for (int i=0; i<n; i++)` | **No** (prevents off-by-one bugs) |
| **Range Syntax** | `range(0, 5)` | `IntStream.range(0, 5)` | **`0..5` or `0..=5`** |
| **Bounds Check Elimination** | No (Dynamic bounds) | Limited JIT optimization | **Guaranteed compile-time AOT elimination** |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

#### Trap 1: The `u8` Loop-Counter Overflow Trap (`while duty <= 255` vs. `for duty in 0..=255_u8`)
Porting C's `for (uint8_t d = 0; d <= 255; d++)` into a manual `while` overflows 8 bits after `255`—**panicking in debug** and **wrapping to `0` (infinite loop!) in `--release`**:
```rust
// ❌ CRITICAL BUG: Infinite loop in --release, or runtime panic in debug!
let mut duty: u8 = 0;
while duty <= 255 {
    set_motor_pwm(duty);
    duty += 1;
}
```
```text
The 8-Bit Manual Counter Overflow Trap:
  Iteration 255 ──► duty = 255 (<= 255 : Continue)
  `duty += 1`   ──► 255 + 1 overflows 8 bits ──► wraps to 0 in --release!
  Iteration 0   ──► duty = 0   (<= 255 : Infinite Loop restarts!)
```
> [!NOTE] Rust's `for` Range (`0..=255_u8`) Actually Solves This!
> `for duty in 0..=255_u8` uses `RangeInclusive<u8>`, which tracks an internal `exhausted` flag and **terminates cleanly after 256 iterations** in both debug and release builds (or widen to `for duty in 0..256_u16 { set_motor_pwm(duty as u8); }`).

#### Trap 2: Mismatched `if/else` Types & Branch Semicolons (`error[E0308]`)
Returning `100_u8` vs. `500_u16` or leaving `;` inside `else { 0; }` triggers `error[E0308]` because both branches must yield the exact same type.

#### Trap 3: Unbounded Hardware Polling
Any `while !flag {}` without a retry counter violates **NASA Rule #2** and freezes flight firmware on noisy or disconnected sensor buses.

### 7. Section 1.6 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **Why does `for duty in 0..=255_u8` terminate cleanly while `while duty <= 255 { duty += 1; }` fails?**
   * *Answer:* `0..=255_u8` (`RangeInclusive<u8>`) tracks an internal exhaustion state instead of overflowing `u8`; manual `duty += 1` panics in debug or wraps to `0` forever in `--release`.
2. **Why is `for speed in motor_pwm_values` faster than `motor_pwm_values[i]`?**
   * *Answer:* The compiler proves the iterator stays within bounds statically and eliminates runtime bounds checks.
3. **How do ARM Thumb-2 `ITE` blocks speed up small `if/else` expressions?**
   * *Answer:* Conditional execution (`MOVNE`/`MOVEQ`) avoids branch jumps and instruction prefetch pipeline flushes.

#### Tier B — Predict Compiler Output & Behavior
1. **What happens in `debug` vs. `--release` for `let mut d: u8 = 0; while d <= 255 { d += 1; }`?**
   * *Answer:* `debug` panics at runtime on `255 + 1` (`attempt to add with overflow`); `--release` wraps `255 + 1` to `0`, creating an infinite loop.
2. **Why does `let x = if flag { 10_u8 } else { 20_u16 };` fail, and with which error code?**
   * *Answer:* `error[E0308]: \`if\` and \`else\` have incompatible types` (`expected u8, found u16`).

#### Tier C — Spot the Hardware Bug in Production Code
```rust
pub fn wait_i2c_ack(ready_flag: bool) -> u16 {
    while !ready_flag {
        // Spin until sensor pulls line low
    }
    42
}
```
* *Bug & Fix:* Unbounded `while !ready_flag` violates **NASA Rule #2**: if an I2C wire snaps in flight, the flight controller hangs forever. Replace with a `for _ in 0..MAX_POLL_CYCLES` bounded retry returning `Result<u16, SensorError>`.

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 1.5 (`evaluate_navigation_path` & `bounded_poll_sim`)** in [ch01_flight_control_basics.rs](file:///home/dev/notes/rust/excercises/ch01_flight_control_basics.rs), verifying timeout handling, `0..=255_u8` sweeps, and `if/else` immutability.

---

## Chapter 1 Summary & Synthesis: Pre-Flight Checklist

| Checklist Item | Bad Habit to Avoid | Idiomatic Embedded Rust | Section |
| :--- | :--- | :--- | :--- |
| **Bare-Metal Skeleton** | Just `fn main()` | `#![no_std]`, `#![no_main]`, `#[panic_handler]` | `1.2` |
| **Global File Attributes** | `#[no_std]` (outer syntax error) | `#![no_std]` (inner attribute with `!`) | `1.2` |
| **Debugging Output** | Standard `println!` (fails in `#![no_std]`) | `defmt::info!` or RTT probe logging | `1.2` |
| **Inference & Floats** | Unannotated `15.4` (`f64`) / `13` (`i32`) | Explicit `15.4_f32` and `13_u8` | `1.3` / `1.4` |
| **Signed to Unsigned** | `let u = neg_i16 as u16` (wild jumps) | `u16::try_from(val).unwrap_or(0)` or clamp | `1.4` |
| **Signed Negation & Floats** | `i16::MIN.abs()` or unchecked `f32` (`NaN < 3.1`) | `.saturating_abs()` / `.unsigned_abs()` & `.is_finite()` | `1.4` |
| **UART Strings** | `uart.write("AT\r\n")` (`&str` mismatch) | `uart.write(b"AT\r\n")` (byte literal) | `1.4` |
| **Passing Arrays** | `fn run(buf: [u8; 1024])` (stack blowup) | `fn run(buf: &[u8])` (zero-copy slice, Ch 2–3) | `1.4` |
| **8-Bit Loop Counters** | Manual `while duty <= 255 { duty += 1; }` | `for duty in 0..=255_u8` or `0..256_u16` | `1.6` |

**Next:** Continue to [Chapter 2: The Core Mental Model: Ownership & Borrowing](file:///home/dev/notes/rust/02_ownership_and_borrowing.md) to learn how Rust prevents memory corruption, stack overflows, and concurrent hardware aliasing at compile time.
