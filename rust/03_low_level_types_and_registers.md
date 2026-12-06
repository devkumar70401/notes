# Chapter 3: Low-Level Types, Bit Manipulation & Hardware Registers

## 3.1 Hexadecimal, Binary Literals, and Byte Slices (`&[u8]`)

Microcontrollers don't understand high-level objects or JSON strings. At the copper level, wires carry electrical voltages:
* **`0 V`** = logic `0`
* **`3.3 V`** = logic `1`

To command motors, read gyroscopes, and send telemetry, we speak in raw bits, hexadecimal addresses, and byte buffers—with **zero runtime overhead** and **compile-time memory safety**.

---

### 1. The 8 Light Switches & Hexadecimal

Imagine a wall of **8 toggle switches**:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                   THE 8 TOGGLE SWITCHES (1 BYTE = 8 BITS)                   │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│     Switch 7   Switch 6   Switch 5   Switch 4   Switch 3   Switch 2   Switch 1   Switch 0 │
│       [▲]        [▼]        [▲]        [▲]        [▼]        [▼]        [▼]        [▲]    │
│        1          0          1          1          0          0          0          1     │
│       ON         OFF        ON         ON         OFF        OFF        OFF        ON     │
│     (3.3V)      (0V)      (3.3V)     (3.3V)       (0V)       (0V)       (0V)     (3.3V)   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

* **Bit:** A single switch—**UP (`1`)** or **DOWN (`0`)**.
* **Byte (Octet):** A group of **8 switches**, yielding $2^8 = 256$ unique patterns ($0$ to $255$).

**Why Decimal Fails:** Saying *"the board is set to decimal 177"* hides which physical switches are ON. Instead, **Binary Literals (`0b...`)** show every wire directly (`let motor_control_byte = 0b1011_0001;`).

**The Hexadecimal Shortcut (4-Bit Nibbles):** Modern MCUs (ARM Cortex-M4, ESP32) use **32-bit registers**. Writing `0b01000000000000100000000000000000` by hand invites typos. Splitting a byte into two 4-bit **Nibbles** ($2^4 = 16$ values, `0`–`F`) solves this:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                      FROM BINARY SWITCHES TO HEXADECIMAL                    │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   Full 8-Bit Byte:               1   0   1   1   0   0   0   1              │
│                                 └───┬───┘   └───┬───┘                       │
│   Split into 4-bit Nibbles:     [ 1 0 1 1 ] [ 0 0 0 1 ]                     │
│                                      │           │                          │
│   Each 4-bit value (0 to 15):       11           1                          │
│                                      │           │                          │
│   Single Hexadecimal Digit:          B           1     ──► Hex: 0xB1        │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

| Binary (4 Bits) | Decimal | Hex | | Binary (4 Bits) | Decimal | Hex |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `0000` | 0 | `0` | | `1000` | 8 | `8` |
| `0001` | 1 | `1` | | `1001` | 9 | `9` |
| `0010` | 2 | `2` | | `1010` | 10 | `A` |
| `0011` | 3 | `3` | | `1011` | 11 | `B` |
| `0100` | 4 | `4` | | `1100` | 12 | `C` |
| `0101` | 5 | `5` | | `1101` | 13 | `D` |
| `0110` | 6 | `6` | | `1110` | 14 | `E` |
| `0111` | 7 | `7` | | `1111` | 15 | `F` |

> [!NOTE] What is Hexadecimal?
> Hexadecimal (base-16) is a compact human shorthand for binary. **Two hex characters = one 8-bit byte** (`0x00` = 0, `0xFF` = 255), with zero runtime cost.

---

### 2. Preemptive Syntax Training: Low-Level Literals in Rust

1. **Number Prefixes (`0b`, `0x`, `0o`):** Tell the compiler the base—all four below compile to the exact same byte (`240`):
   ```rust
   let binary_val  = 0b1111_0000; // Binary (Base 2)
   let hex_val     = 0xF0;        // Hexadecimal (Base 16)
   let octal_val   = 0o360;       // Octal (Base 8)
   let decimal_val = 240;         // Decimal (Base 10)
   ```
2. **Visual Digit Separator (`_`):** Group nibbles or 16-bit halves anywhere in a literal (`let mask = 0b1100_1010_1111_0000_u16;`, `let gpio_base = 0x4002_0000_u32;`).
   > [!TIP] Zero Cost of `_`
   > The compiler strips `_` during parsing—zero machine instructions, zero runtime cost.
3. **Explicit Type Suffixes (`_u8`, `_u16`, `_u32`, `_usize`):** Rust defaults integer literals to `i32`, whereas registers and buffers use unsigned types:
   ```rust
   let small_reg: u8 = 0xFF_u8;    // 8 bits (1 byte)
   let bus_addr: u32 = 0x4000_u32; // 32 bits (4 bytes)
   let array_idx     = 12_usize;   // Pointer-sized integer for indexing
   ```
4. **Byte Literals (`b'...'`):** `'A'` is a 4-byte Unicode `char`; `b'A'` is a 1-byte ASCII `u8`:
   ```rust
   let ascii_char: char = 'A';  // ❌ 4 BYTES (Unicode: U+0041)
   let ascii_byte: u8   = b'A'; // ✅ 1 BYTE (Decimal 65, Hex 0x41)
   ```
5. **Byte String Literals (`b"..."`):** Creates `&'static [u8; N]` stored in Flash ROM (`.rodata`):
   ```rust
   let handshake = b"PING"; // Type: &'static [u8; 4] -> [0x50, 0x49, 0x4E, 0x47]
   ```

---

### 3. Silicon-Level Ground Truth: Why Microcontrollers Live in Hex

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                 MICROCONTROLLER 32-BIT MEMORY MAP (ARM CORTEX-M)            │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   Memory Boundary       Address in Hex        Address in Decimal            │
│   ──────────────────────────────────────────────────────────────            │
│   Top of Memory         0xFFFF_FFFF           4,294,967,295 (4 GB limit)    │
│   System Control (NVIC) 0xE000_E000           3,758,153,728                 │
│   Peripherals (AHB1)    0x4002_0000 (GPIOA)   1,073,872,896                 │
│   Peripherals (APB1)    0x4000_4400 (USART2)  1,073,759,232                 │
│   SRAM (RAM)            0x2000_0000           536,870,912                   │
│   Flash Memory (ROM)    0x0800_0000           134,217,728                   │
│   Bottom of Memory      0x0000_0000           0                             │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

**1 Hex Digit = 4 Copper Bus Wires:** A 32-bit ARM address bus has **32 physical copper traces**. Reading `0x4002_0000`, the first digit `4` (`0100`) immediately tells you trace #30 is at 3.3V and traces #31, #29, #28 are at 0V. Decimal (`1,073,872,896`) hides the wire states.

---

### 4. Arrays vs. Byte Slices: The Bread Loaf & The Magnifying Glass

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                   THE BREAD LOAF VS. THE SLICING FRAME                      │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  1. THE FIXED ARRAY: `[u8; 6]` (The Entire Baked Loaf)                      │
│     [ Byte 0 ] [ Byte 1 ] [ Byte 2 ] [ Byte 3 ] [ Byte 4 ] [ Byte 5 ]       │
│     • The array OWNS all 6 bytes.                                           │
│     • Size is fixed forever in stone at compile time.                        │
│     • Moving the array copies all 6 bytes across memory.                    │
│                                                                             │
│  2. THE BYTE SLICE: `&[u8]` (The Magnifying Glass / Window)                 │
│                       ┌───────────────────────┐                             │
│     [ Byte 0 ] [ Byte 1 ] [ Byte 2 ] [ Byte 3 ] [ Byte 4 ] [ Byte 5 ]       │
│                       └───────────────────────┘                             │
│                       ▲                       ▲                             │
│                       │                       │                             │
│     The Slice starts here (ptr)      Slice length = 3 bytes                 │
│                                                                             │
│     • The slice does NOT own the bread! It only looks at it.                │
│     • It is a lightweight viewing window into existing memory.              │
│     • Creating a slice copies ZERO bytes of payload data!                   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

* **Fixed Array (`[T; N]`):** Size `N` is part of the type (`let pkt: [u8; 4] = [0xAA, 0x55, 0x01, 0xFF];`). `[u8; 4]` and `[u8; 5]` are incompatible types.
* **Byte Slice (`&[u8]`):** A borrowed view into a contiguous sequence of bytes (in Flash, Stack, or SRAM). Lets one function handle variable-length packets without copying.

---

### 5. Silicon Architecture: The Anatomy of a Fat Pointer

A C pointer (`uint8_t*`) is just a 32-bit address with **no length**, causing silent buffer overflows. A Rust slice `&[u8]` is a **Fat Pointer** carrying both address and length:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                 ANATOMY OF A FAT POINTER IN CPU REGISTERS                   │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   Rust Slice Reference: `&[u8]`                                             │
│   Consists of exactly TWO words in CPU registers:                           │
│                                                                             │
│   Register R0 (Pointer):    0x2000_0104 ──► Points to Address in SRAM       │
│   Register R1 (Length):     3           ──► Holds the count of valid bytes  │
│                                                                             │
│   Total Size on 32-bit ARM: 4 bytes (ptr) + 4 bytes (len) = 8 bytes total   │
│   Total Size on 64-bit CPU: 8 bytes (ptr) + 8 bytes (len) = 16 bytes total  │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

Passing `&[u8]` loads the address into `R0` and length into `R1`, enabling instant bounds checking with zero heap allocation.

---

### 6. Preemptive Syntax Training: Slicing Ranges

Borrow an array as a slice using the range operator (`..`):

```rust
let raw_data: [u8; 6] = [0x10, 0x20, 0x30, 0x40, 0x50, 0x60];

let middle_slice: &[u8]    = &raw_data[1..4];  // [0x20, 0x30, 0x40] (len = 3, excludes 4)
let start_slice: &[u8]     = &raw_data[..3];   // [0x10, 0x20, 0x30] (len = 3, from 0)
let tail_slice: &[u8]      = &raw_data[3..];   // [0x40, 0x50, 0x60] (len = 3, to end)
let all_slice: &[u8]       = &raw_data[..];    // All 6 bytes (len = 6)
let inclusive_slice: &[u8] = &raw_data[1..=3]; // [0x20, 0x30, 0x40] (len = 3, includes 3)
```

---

### 7. Practical Robotics Case Study: Zero-Copy UART Telemetry Framing

A UART telemetry frame contains: **Preamble** (`0xAA`, `0x55`), **Packet ID** (`0x01` Motor Command / `0x02` Sensor Request), **Payload Length** ($N$), **Payload** ($N$ bytes), and **XOR CRC Checksum** (1 byte).

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                       ROBOT SERIAL TELEMETRY PACKET                         │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   Offset:      0x00     0x01     0x02     0x03     0x04     0x05     0x06   │
│   Field:     [ 0xAA ] [ 0x55 ] [ 0x01 ] [ 0x02 ] [ 0x64 ] [ 0xC8 ] [ 0x33 ]│
│              └───────┬───────┘    │        │     └───────┬───────┘    │     │
│                   Header          ID      Len         Payload        CRC    │
│                 (Preamble)               (2 bytes)  (Left/Right)            │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

```rust
#![no_std]

/// Parses an incoming telemetry frame using zero-copy byte slicing.
pub fn parse_robot_telemetry(packet: &[u8]) -> Result<&[u8], &'static str> {
    // 1. Minimum size: 2 (header) + 1 (id) + 1 (len) + 1 (crc) = 5 bytes
    if packet.len() < 5 {
        return Err("Packet too short");
    }

    // 2. Verify Magic Header (0xAA, 0x55)
    if &packet[0..2] != [0xAA, 0x55] {
        return Err("Invalid magic preamble header");
    }

    let payload_len = packet[3] as usize;

    // 3. Bounds check: ensure entire claimed frame exists
    if packet.len() < 4 + payload_len + 1 {
        return Err("Packet truncated: payload incomplete");
    }

    // 4. Extract payload slice with ZERO allocation
    let payload_slice = &packet[4..4 + payload_len];

    // 5. Verify XOR checksum
    let mut calculated_crc: u8 = 0;
    for &byte in &packet[0..4 + payload_len] {
        calculated_crc ^= byte;
    }

    if calculated_crc != packet[4 + payload_len] {
        return Err("CRC Checksum mismatch");
    }

    Ok(payload_slice)
}

pub fn process_incoming_buffer() {
    let rx_buffer: [u8; 7] = [0xAA, 0x55, 0x01, 0x02, 0x64, 0xC8, 0x33];

    match parse_robot_telemetry(&rx_buffer) {
        Ok(motors) => {
            let _left_speed  = motors[0]; // +100 RPM
            let _right_speed = motors[1]; // +200 RPM
        }
        Err(_err) => {
            // Drop corrupted packet and reset UART receiver
        }
    }
}
```

---

### 8. Multi-Language Contrast Matrix: Raw Buffers & Slices

| Language | How Slices / Buffers Are Represented | Memory Footprint | Out-of-Bounds Behavior | Memory Safety Rating |
| :--- | :--- | :--- | :--- | :--- |
| **C (Bare Metal)** | Raw Pointer + separate integer: `uint8_t *buf, size_t len` | 8 bytes (32-bit) / 16 bytes (64-bit) | ❌ **Silent Undefined Behavior:** Corrupts adjacent memory, crashes CPU, or triggers security vulnerability. | ☠️ **Extremely Unsafe** |
| **C++ (`std::span`)** | Pointer + Size: `std::span<const uint8_t>` | 8 bytes (32-bit) / 16 bytes (64-bit) | ⚠️ **Unchecked by default:** `operator[]` does NOT check bounds unless `.at()` is used or special debug flags enabled. | ⚠️ **Partially Safe** |
| **Java** | `ByteBuffer` or `byte[]` | Massive object header (16+ bytes) + Heap allocation + Pointer indirection | Throws `IndexOutOfBoundsException` (Allocates exception object, pauses real-time execution). | 🛡️ **Safe, but High Overhead** |
| **Python** | `memoryview` or `bytes` object | Heavy PyObject header (56+ bytes) + Garbage Collector tracking | Raises `IndexError` (High latency, dynamic interpreter overhead). | 🛡️ **Safe, but Non-Deterministic** |
| **Rust (`no_std`)** | **Fat Pointer: `&[u8]` (`ptr` + `len`)** | **Exactly 2 CPU words (8 bytes on 32-bit, 16 bytes on 64-bit)** | ✅ **Guaranteed Safety:** Bounds checked at compile time or triggers deterministic panic handler. Zero allocation! | 🏆 **Aerospace-Grade Safe** |

---

### 9. Exhaustive Traps, Caveats & Compiler Diagnostics

#### Trap 1: Out-of-Bounds Direct Indexing (`panic!`)
In flight controllers or medical actuators, a `panic!` halts the motor loop (`panic-halt` / `panic-probe-sys`). Direct `[]` indexing on an invalid index panics:
```rust
let buffer: &[u8] = &[0x10, 0x20];
let byte = buffer[5]; // ❌ RUNTIME PANIC!
```
* **NASA JPL Rule #5 Fix:** Never use `[]` on unchecked external data. Use `.get()`, which returns `Option<&u8>`:
```rust
match buffer.get(5) {
    Some(&byte) => { /* Process valid byte */ }
    None => { /* Gracefully handle missing data */ }
}
```

#### Trap 2: Constant Literal Overflow (`error[E0080]`)
Assigning a value $> 255$ to a `u8` fails at compile time because `0x100` (256) needs 9 bits:
```rust
let bad_byte: u8 = 0x100;
```
```text
error[E0080]: evaluation of constant value failed
 --> src/main.rs:2:24
  |
2 |     let bad_byte: u8 = 0x100;
  |                        ^^^^^ attempt to compute `256_u8`, which would overflow
```
* **Fix:** Fit the literal to `u8` (`0x00`–`0xFF`) or widen to `u16` (`0x100_u16`).

#### Trap 3: Returning a Slice of a Local Stack Buffer (`error[E0515]`)
```rust
fn get_sensor_packet() -> &[u8] {
    let local_data = [0xAA, 0x55, 0x01]; // Lives on stack
    &local_data[..] // ❌ COMPILATION FAILS!
}
```
```text
error[E0515]: cannot return value referencing local variable `local_data`
 --> src/main.rs:3:5
  |
3 |     &local_data[..]
  |     ^^^^^^^^^^^^^^^ returns a value referencing data owned by the current function
```
* **Silicon Ground Truth:** When the function returns, the Stack Pointer (`SP` / `R13`) unwinds, destroying `local_data` and leaving a dangling pointer.
* **Fix:** Return an owned `[u8; 3]`, write into a caller-provided `&mut [u8]`, or return a `&'static [u8]` from Flash.

#### Trap 4: Confusing `&str` with `&[u8]`
`&str` must be valid **UTF-8**, whereas `&[u8]` holds arbitrary raw bytes (`0`–`255`). Sensor bytes like `0xFF` or `0xFE` are invalid UTF-8:
```rust
let raw_uart_bytes: &[u8] = &[0xFF, 0xFE, 0x01];
// let text: &str = core::str::from_utf8(raw_uart_bytes).unwrap(); // 💥 PANIC!

let command_header: &[u8] = b"CMD"; // ✅ Keep hardware data as &[u8]
if &raw_uart_bytes[0..3] == command_header { /* ... */ }
```

---

### 10. Section 3.1 Self-Check

1. **Why is `0x4002_0000` preferred over decimal `1,073,872,896` for hardware registers?**
   * *Answer:* Each hex digit maps 1-to-1 to 4 physical address bus wires (`0x4` = lines 31..28 are `0100`); decimal hides wire states.
2. **What are the two parts of a Fat Pointer `&[u8]` on a 32-bit MCU?**
   * *Answer:* A 32-bit pointer address in `R0` and a 32-bit length in `R1` (8 bytes total).
3. **Why does `&buffer[2..6]` copy zero bytes?**
   * *Answer:* It only constructs a new `(ptr + 2, len = 4)` fat pointer; the underlying SRAM/Flash bytes stay untouched.

---

## 3.2 Bitwise Operations: AND (`&`), OR (`|`), XOR (`^`), NOT (`!`), Shifts (`<<`, `>>`)

In embedded systems, a single byte from a sensor or motor driver is rarely one number—each bit is an independent hardware flag:

```text
Byte from Motor Controller: 0b1000_0101
                              │   │  └─► Bit 0: Motor Enabled (1 = YES)
                              │   └────► Bit 2: Direction (1 = Forward, 0 = Reverse)
                              └────────► Bit 7: OVERHEATING ALARM! (1 = FIRE HAZARD!)
```

To check that alarm, flip direction without stopping the motor, or merge two 8-bit bytes into a 16-bit reading, we use **Bitwise Operations**.

---

### 1. The Physical Intuition: Stories of the 6 Silicon Tools

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                     THE 6 SILICON BITWISE OPERATORS                         │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   Operator   Name            Everyday Intuition                             │
│   ────────────────────────────────────────────────────────────────────────  │
│      &       Bitwise AND     The Two-Key Bank Vault (Both keys required)    │
│      |       Bitwise OR      The Emergency Exit Door (Either push bar opens)│
│      ^       Bitwise XOR     The Staircase Two-Way Light Switch             │
│      !       Bitwise NOT     Opposite Day (Every switch is flipped)         │
│      <<      Left Shift      The Factory Assembly Conveyor Belt (Pushed ◄)  │
│      >>      Right Shift     The Drop Chute Conveyor Belt (Pushed ►)        │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

* **Bitwise AND (`&`) — Two-Key Bank Vault:** Opens (`1`) only if **both** keys are turned (`1`). Used as a **Filter/Stencil** to isolate specific bits while zeroing the rest.
* **Bitwise OR (`|`) — Emergency Exit Door:** Opens (`1`) if **either** push bar is pressed (`1`). Used as an **Activator/Combiner** to turn bits ON without disturbing existing bits.
* **Bitwise XOR (`^`) — Staircase Two-Way Light Switch:** Output is `1` only when the two inputs are **different**. Used as a **Toggle Switch** or **Difference Detector**.
* **Bitwise NOT (`!`) — Opposite Day:** Flips every `1` to `0` and every `0` to `1`.
  > [!WARNING] The C vs. Rust Syntax Trap!
  > C, C++, Java, and Python use `~x` for bitwise NOT. **Rust uses `!x`** (for both `bool` and integers like `u8`/`u32`).
* **Shifts (`<< N`, `>> N`) — Conveyor Belt:** Moves bits $N$ positions left or right. Bits pushed past the end fall off and vanish; empty spots on the trailing end are filled.

---

### 2. Preemptive Syntax Training: Isolating Every Operator in Rust

```rust
// 1. Bitwise AND (&): keeps 1s only where BOTH operands have 1
let output: u8 = 0b1100_1010 & 0b1111_0000; // 0b1100_0000 (lower 4 bits wiped)

// 2. Bitwise OR (|): merges 1s from either operand
let combined: u8 = 0b1000_0000 | 0b0000_0101; // 0b1000_0101

// 3. Bitwise XOR (^): flips bits where mask has 1; leaves 0-mask bits untouched
let toggled: u8 = 0b1010_1010 ^ 0b0000_1111; // 0b1010_0101

// 4. Bitwise NOT (!): flips every bit
let inverted: u8 = !0b1111_0000_u8; // 0b0000_1111

// 5. Shifts (<< and >>)
let val: u8 = 0b0000_0001;          // 1
let shifted_left = val << 3;        // 0b0000_1000 (8)
let shifted_back = shifted_left >> 2; // 0b0000_0010 (2)

// 6. Compound Assignment (&=, |=, ^=, <<=, >>=)
let mut ctrl: u8 = 0b0000_0000;
ctrl |= 0b0000_0001; // Turn ON bit 0
ctrl <<= 4;          // Shift register left by 4
```

---

### 3. Silicon-Level Ground Truth: Inside the ALU

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                 ALU (ARITHMETIC LOGIC UNIT) SILICON PIPELINE                │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   Register R0: [ 1 1 0 0 1 0 1 0 ] ───┐                                     │
│                                       ├──► [ 8 Microscopic Parallel ] ────►  Register R2:
│   Register R1: [ 1 1 1 1 0 0 0 0 ] ───┘    [    AND Logic Gates     ]        [ 1 1 0 0 0 0 0 0 ]
│                                                                             │
│   Execution Time: Exactly 1 CPU Clock Cycle!                                │
│   At 168 MHz (STM32F4): 1 cycle = 1 / 168,000,000 = 5.95 nanoseconds!       │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

* **Parallel Silicon Gates:** A 32-bit ARM Cortex-M has **32 physical logic gates side-by-side**. An instruction like `ands r2, r0, r1` processes all 32 bits simultaneously in **1 clock cycle** ($5.95\,\text{ns}$ at $168\,\text{MHz}$).
* **Shifts as Fast Math:** `x << N` multiplies by $2^N$; `x >> N` divides by $2^N$ (truncating remainder):
  ```text
  0b0000_0011 (3) << 1 = 0b0000_0110 (6)   [3 x 2]
  0b0000_0011 (3) << 2 = 0b0000_1100 (12)  [3 x 4]
  0b0000_0011 (3) << 3 = 0b0001_1000 (24)  [3 x 8]
  ```
  > [!TIP] Why Roboticists Love Shifts
  > Hardware division takes **2 to 12 clock cycles** (if the MCU even has a divider). A shift (`lsl` / `lsr`) takes **1 cycle**.

---

### 4. Silicon Architecture: Logical vs. Arithmetic Right Shift

What gets injected on the left during `>>` depends on whether the type is **unsigned (`u8`, `u16`, `u32`)** or **signed (`i8`, `i16`, `i32`)**:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                 LOGICAL SHIFT VS. ARITHMETIC RIGHT SHIFT                    │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  CASE 1: LOGICAL RIGHT SHIFT (Unsigned Types: `u8`, `u16`, `u32`)            │
│  The CPU always injects ZEROES from the left:                               │
│                                                                             │
│  Initial `u8`:        [ 1 1 0 1 0 0 0 0 ]  (Decimal 208)                    │
│                             │ │ │ │ │ │                                     │
│  After `>> 2`:        [ 0 0 1 1 0 1 0 0 ]  (Decimal 52 = 208 / 4)           │
│                         ▲ ▲                                                 │
│                         └── Fresh 0s always injected!                       │
│                                                                             │
│  ─────────────────────────────────────────────────────────────────────────  │
│                                                                             │
│  CASE 2: ARITHMETIC RIGHT SHIFT (Signed Types: `i8`, `i16`, `i32`)          │
│  The Most Significant Bit (MSB) is the SIGN BIT (1 = Negative, 0 = Positive).│
│  To preserve negative numbers, the CPU REPLICATES THE SIGN BIT!             │
│                                                                             │
│  Initial `i8`:        [ 1 1 0 1 0 0 0 0 ]  (Decimal -48 in Two's Complement)│
│                         │   │ │ │ │ │ │                                     │
│  After `>> 2`:        [ 1 1 1 1 0 1 0 0 ]  (Decimal -12 = -48 / 4)          │
│                         ▲ ▲                                                 │
│                         └── Sign bit (1) was copied to keep number negative!│
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

* ARM assembly: **`lsr`** (Logical Shift Right) for unsigned; **`asr`** (Arithmetic Shift Right) for signed.

> [!CAUTION] Hardware Driver Warning
> For register masks, raw packets, and I2C/SPI bytes, **ALWAYS use unsigned types (`u8`, `u16`, `u32`)**. Right-shifting a signed integer duplicates the sign bit `1` and corrupts masks.

---

### 5. Practical Robotics Case Study: Combining Two 8-bit Sensor Bytes into 16 Bits

16-bit sensors (MPU-6050 IMU, VL53L0X LiDAR, magnetic encoders) transmit over 8-bit I2C/SPI buses as a **High Byte (`msb`, bits 15..8)** and **Low Byte (`lsb`, bits 7..0)**:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                 ASSEMBLING A 16-BIT SENSOR VALUE FROM TWO BYTES             │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   Step 1: Read Two 8-bit Bytes from I2C Bus:                                │
│   High Byte (`msb`):            [ 0x3F ]  ──►  0b0011_1111                  │
│   Low Byte  (`lsb`):            [ 0x9A ]  ──►  0b1001_1010                  │
│                                                                             │
│   Step 2: Cast High Byte to 16 bits:                                        │
│   `msb as u16`                  ──►  0b0000_0000_0011_1111                  │
│                                                                             │
│   Step 3: Shift High Byte Left by 8 positions (`<< 8`):                     │
│   `(msb as u16) << 8`           ──►  0b0011_1111_0000_0000                  │
│                                                                             │
│   Step 4: Combine with Low Byte using Bitwise OR (`|`):                     │
│                                      0b0011_1111_0000_0000  (Shifted High)  │
│                                   |  0b0000_0000_1001_1010  (Low Byte)      │
│                                   ────────────────────────                  │
│   Final 16-Bit Reading:              0b0011_1111_1001_1010  (Hex: 0x3F9A)   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

```rust
#![no_std]

#[inline(always)]
pub fn combine_sensor_bytes(msb: u8, lsb: u8) -> u16 {
    let high_part = (msb as u16) << 8; // Widen first so << 8 doesn't overflow
    let low_part  = lsb as u16;
    high_part | low_part
}

/// Decodes Two's Complement negative/positive accelerometer readings.
pub fn parse_accelerometer_axis(msb: u8, lsb: u8) -> i16 {
    combine_sensor_bytes(msb, lsb) as i16 // Zero-cost bit reinterpretation
}

pub fn test_fusion() {
    let combined_distance_mm = combine_sensor_bytes(0x1A, 0xF4); // 0x1AF4 = 6,900 mm
    let _ = combined_distance_mm;
}
```

---

### 6. Multi-Language Contrast Matrix: Bitwise Operations

| Feature | Rust (`no_std`) | C (Bare Metal) | Java | Python |
| :--- | :--- | :--- | :--- | :--- |
| **Bitwise NOT Syntax** | **`!val`** | `~val` | `~val` | `~val` |
| **Shift Overflow ($\ge$ bit width)** | ✅ **Caught!** Panics in debug; masks in release. | ❌ **Undefined Behavior:** CPU may execute random behavior or crash. | ⚠️ **Silent Masking:** Java masks shift amount by 31 or 63 silently. | ⚠️ **Arbitrary Precision:** Python auto-expands into large integers on heap! |
| **Logical Right Shift on Signed** | Explicit: Cast to unsigned first (`x as u32 >> n`) | Requires manual cast: `((uint32_t)x) >> n` | Dedicated operator: `>>>` | ❌ Complex bitmasking required due to infinite sign extension |
| **Type Strictness** | 🛡️ **Absolute:** Compiler refuses to mix `u8` and `u16` without explicit `as` cast. | ⚠️ **Weak:** Silently promotes `uint8_t` to signed `int`, causing subtle sign bugs. | ⚠️ Promotes `byte` to `int` silently on any bitwise operation. | ⚠️ Dynamically typed; no fixed register widths without `ctypes`. |

---

### 7. Exhaustive Traps, Caveats & Compiler Diagnostics

#### Trap 1: Invalid Unary Operator `~` (`error[E0600]`)
```rust
let mask: u8 = 0b0000_1111;
let inverted = ~mask; // ❌ COMPILATION FAILS!
```
```text
error[E0600]: cannot apply unary operator `~` to type `u8`
 --> src/main.rs:2:20
  |
2 |     let inverted = ~mask;
  |                    ^^^^^
  |
help: did you mean `!`?
  |
2 |     let inverted = !mask;
  |                    +
```
* **Fix:** Rust retired `~`; always use `!mask`.

#### Trap 2: Operator Precedence Landmine
In Rust (and C), **`+` has higher precedence than `<<`**:
```rust
let value = 1 << 2 + 1;   // 😱 Evaluates as 1 << (2 + 1) = 8, NOT 5!
let value = (1 << 2) + 1; // ✅ Always wrap bitwise ops in parentheses!
```

#### Trap 3: Shift Count Overflow
An 8-bit register only has positions `0`–`7`; shifting by `8` overflows:
```rust
let byte: u8 = 0b0000_0001;
let broken = byte << 8; // ❌ Compile error (or runtime panic if dynamic)
```
```text
error: this arithmetic operation will overflow
 --> src/main.rs:2:18
  |
2 |     let broken = byte << 8;
  |                  ^^^^^^^^^ attempt to shift left by `8_i32`, which would overflow
```
* **Fix:** Widen before shifting: `(byte as u16) << 8`. (In C, shifting $\ge \text{width}$ is Undefined Behavior.)

#### Trap 4: Boolean `&&` vs. Bitwise `&` (`error[E0308]`)
`&&` and `||` only accept `bool` (`true`/`false`), never integers:
```rust
let status: u8 = 0b0000_0010;
if status && 0b0000_0010 { } // ❌ COMPILATION ERROR!
```
```text
error[E0308]: mismatched types
 --> src/main.rs:2:8
  |
2 |     if status && 0b0000_0010 { }
  |        ^^^^^^ expected `bool`, found `u8`
```
* **Fix:** Mask with `&` and compare against zero: `if (status & 0b0000_0010) != 0 { /* ... */ }`.

---

### 8. Section 3.2 Self-Check

1. **Why does Rust use `!x` instead of `~x` for bitwise NOT?**
   * *Answer:* Rust unified logical and bitwise negation into `!`, removing `~` from the grammar.
2. **What is the silicon difference between right-shifting a `u8` vs. an `i8`?**
   * *Answer:* `u8` uses Logical Shift Right (`lsr`, injects `0`s); `i8` uses Arithmetic Shift Right (`asr`, replicates the sign bit).
3. **What is `(0x0F as u16) << 8 | 0xAA`?**
   * *Answer:* `0x0FAA` (`0b0000_1111_1010_1010`).
