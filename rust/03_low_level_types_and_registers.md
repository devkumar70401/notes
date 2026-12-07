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

> [!NOTE] Why Don't MCUs Have Large Internal RAM or Flash?
> Every MB of SRAM leaks static current in sleep mode, destroying microamp battery life. When more memory is needed, MCUs use **QSPI / OSPI** or **FMC** interfaces to attach external **Flash / PSRAM / SDRAM**.

#### Why "SRAM" Instead of Just "RAM"?
**RAM** (*Random Access Memory*) is the broad umbrella term for volatile working memory (memory that loses its data when power is removed). In hardware and MCU datasheets, engineers specify the **exact type** of RAM because different types behave very differently in power, speed, cost, and density:

* **SRAM (Static RAM):** Uses flip-flops (typically 6 transistors per bit) to hold data.
  * **Pros:** Very fast, simple to interface, and **retains data as long as power is applied** without needing periodic refresh cycles.
  * **Cons:** Takes up a lot of silicon area (expensive per MB) and **leaks static current** through all those transistors even when the MCU is in sleep mode—which is why MCUs keep internal SRAM small (kilobytes to a few megabytes).
* **DRAM (Dynamic RAM):** Uses 1 transistor + 1 tiny capacitor per bit (what "RAM" in PCs and smartphones usually refers to).
  * **Pros:** Much denser and cheaper per MB.
  * **Cons:** Capacitors leak charge, so a memory controller must constantly **refresh** every row every few milliseconds, and it requires a different silicon manufacturing process than MCU logic/Flash.

#### External Memory Options: SDRAM & PSRAM
When an MCU needs megabytes of external RAM (e.g., for framebuffers, audio buffers, or AI models), it connects to external **SDRAM** or **PSRAM**:

* **SDRAM (Synchronous DRAM):**
  * Standard DRAM whose operations are synchronized to a clock signal.
  * High capacity (tens to hundreds of MBs) and high bandwidth, but requires a relatively complex parallel interface (many pins—data bus, address bus, control lines) via a controller like **FMC** (*Flexible Memory Controller*).
  * Needs active refresh management by the MCU's memory controller.
* **PSRAM (Pseudo-SRAM):**
  * Physically **DRAM** on the inside (1 transistor + 1 capacitor per bit, so it is cheap and dense), **with a built-in refresh controller** on the memory chip itself.
  * From the outside (to the MCU), it **looks and behaves like SRAM**—no external DRAM controller or manual refresh logic needed.
  * Commonly comes in small, low-pin-count packages (using SPI, QSPI, or OSPI) ranging from ~2 MB to 64 MB.

#### Serial Memory Interfaces: QSPI & OSPI
Both are **serial memory interfaces** used to connect external Flash or PSRAM to an MCU using very few pins (unlike parallel interfaces like FMC, which can take 30–50+ pins):

* **QSPI (Quad SPI):**
  * Standard SPI uses 1 data line for sending (MOSI) and 1 for receiving (MISO).
  * **QSPI uses 4 bidirectional data lines** (`IO0`–`IO3`), transferring **4 bits per clock cycle** (4× the throughput of standard SPI).
  * Requires ~6 pins total (Clock, Chip Select, + 4 data lines).
* **OSPI (Octal SPI / Octo-SPI):**
  * Doubles QSPI by using **8 bidirectional data lines** (`IO0`–`IO7`), transferring **8 bits (1 byte) per clock cycle** (or 2 bytes per cycle in DDR/DTR mode, where data transfers on both rising and falling clock edges).
  * Requires ~10–11 pins (Clock, Chip Select, + 8 data lines, often plus a Data Strobe `DQS` pin for high speeds).

Both QSPI and OSPI controllers on modern MCUs typically support **XIP (eXecute In Place)** and **memory-mapped mode**, meaning the MCU can read external Flash or PSRAM as if it were part of its normal internal address space.

| Term | Meaning | Key Idea |
| :--- | :--- | :--- |
| **RAM** | Random Access Memory | General term for volatile working memory |
| **SRAM** | Static RAM | Fast, no refresh needed, expensive/leaky; used *inside* MCUs |
| **SDRAM** | Synchronous DRAM | Dense, cheap external RAM; needs many pins (FMC) + refresh controller |
| **PSRAM** | Pseudo-SRAM | DRAM inside, acts like SRAM outside (self-refreshes); few pins |
| **QSPI** | Quad SPI | 4-bit-wide serial interface (~6 pins) for external Flash/PSRAM |
| **OSPI** | Octal SPI | 8-bit-wide serial interface (~11 pins), much faster than QSPI |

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

* **Fixed Array (`[T; N]`):** Size `N` is part of the type (`let pkt: [u8; 4] = [0xAA, 0x55, 0x01, 0xFF];`). `[u8; 4]` and `[u8; 5]` are incompatible types. Note that `[u8; N]` is **not** a pointer—it is the actual `N` bytes sitting directly in memory, which you own and can mutate (`let mut`).
* **Byte Slice (`&[u8]`):** A borrowed, read-only view into a contiguous sequence of bytes (in Flash, Stack, or SRAM). Lets one function handle variable-length packets without copying.

> [!NOTE] Why `&` Appears on Both Sides (`let buf: &[u8] = &[0xFF, 0xFE, 0x01];`)
> * **Left side (`: &[u8]`):** Type annotation—declares `buf` as a slice reference (fat pointer), not an owned `[u8; 3]` array.
> * **Right side (`= &[...]`):** `[0xFF, 0xFE, 0x01]` by itself has type `[u8; 3]`. Adding `&` creates a reference `&[u8; 3]`, which Rust coerces to `&[u8]` so both sides match.
> * **Who owns the array?** When the elements are compile-time constants (`&[0xFF, 0xFE, 0x01]`), Rust uses **static promotion** and bakes them into read-only Flash/ROM (`.rodata`) for the lifetime of the program (`'static`). If the elements are computed at runtime (`&[read_uart(), 0x01]`), Rust stores an anonymous temporary `[u8; N]` on the stack for the current scope and borrows it.

* **What is `usize`?** An unsigned integer whose width matches the CPU's pointer size (**32 bits / 4 bytes** on ARM Cortex-M; **64 bits / 8 bytes** on 64-bit CPUs). Rust requires `usize` for all slice lengths and indices (`packet.len()`, `packet[idx]`), preventing `u8` (`0..=255`) overflow when indexing buffers.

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

#### Code Walkthrough: Syntax & Design Details

1. **Why Two Length Checks (`< 5` and `< 4 + payload_len + 1`)?**
   * **Static minimum (`packet.len() < 5`):** Guarantees indices `0..4` (header + ID + length) and at least 1 CRC byte exist before we dare read `packet[0..2]` or `packet[3]`.
   * **Dynamic frame check (`packet.len() < 4 + payload_len + 1`):** `packet[3]` (cast `as usize` for indexing) tells us how many payload bytes the sender *claims* follow. If `payload_len` is `20`, a 7-byte buffer passes the `>= 5` check but would panic when slicing `&packet[4..24]` without this second guard.
2. **Why `&` in `&packet[0..2]` and `let payload_slice = &packet[4..4 + payload_len]`?**
   * Indexing a range (`packet[4..4 + payload_len]`) produces a raw slice **`[u8]`**—not a single `u8` primitive. Because `[u8]`'s length is only known at runtime (`!Sized`), Rust cannot store or compare `[u8]` directly by value.
   * Prefixing `&` produces **`&[u8]`** (a sized fat pointer: address + length), allowing `==` comparison and zero-copy return without copying a single payload byte.
3. **The XOR (`^=`) Checksum Loop & `for &byte`:**
   * **`^=` (Bitwise XOR Assignment):** `calculated_crc ^= byte` flips each bit of `calculated_crc` where `byte` has a `1` (`0 ^ 1 = 1`, `1 ^ 1 = 0`). Each bit of `calculated_crc` acts as a parity check across all bytes—any single-bit flip during UART transmission flips the corresponding bit in the checksum.
   * **Why loop over `&packet[0..4 + payload_len]` instead of `payload_slice`?** The checksum protects the **entire frame before the CRC byte** (header + ID + length + payload), not just the payload.
   * **Why `for &byte`?** Iterating over `&[u8]` yields `&u8` references; `&byte` pattern-matches and copies the `u8` value right in the loop header.
   * *(Note: On `rx_buffer`, `0xAA ^ 0x55 ^ 0x01 ^ 0x02 ^ 0x64 ^ 0xC8` equals `0x50`, so `0x33` intentionally triggers the `Err("CRC Checksum mismatch")` branch.)*
4. **Error Handling Without Exceptions: `Result`, `Ok`, `Err`, and `match`:**
   * Rust has no `try/catch` or `null`. Functions that can fail return **`Result<T, E>`**, an `enum` with two variants: `Ok(T)` (success wrapping `&[u8]`) and `Err(E)` (failure wrapping `&'static str`).
   * Notice `Ok(payload_slice)` has no `return` and no semicolon `;`—in Rust, the final expression is returned automatically.
   * **`match`** inspects the `Result` and unwraps the inner value into `motors` or `_err`. Unlike `if/else` or C `switch`, **`match` is compiler-enforced exhaustive**: you cannot forget the `Err` case.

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

> [!NOTE] What Does `as i16` Actually Do? (Zero-Cost Bit Reinterpretation)
> * **At the CPU / bit level:** **Nothing.** `u16 as i16` emits zero CPU instructions and leaves all 16 bits untouched; it only satisfies Rust's strict type checker so a `u16` can be returned as an `i16`.
> * **At the value level:** It depends on the leftmost **sign bit (bit 15)**:
>   * **Bit 15 = `0`** (`0x0000`–`0x7FFF`): Same positive value in both `u16` and `i16` (e.g., `0x1AF4` = `6,900`).
>   * **Bit 15 = `1`** (`0x8000`–`0xFFFF`): Reinterpreted in **Two's Complement** as negative (`value - 65536`). For example, `0xFF9C` is `65,436` as `u16`, but **`-100`** as `i16`.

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

---

## 3.3 Hardware Pins & Peripherals: GPIO, PWM, UART, I2C, and SPI

In Sections 3.1 and 3.2, we saw memory-mapped addresses like `0x4002_0000 (GPIOA)` and `0x4000_4400 (USART2)`, and how bitmasks control hardware registers. Now let's connect those bits to the **physical metal pins** on the outside of the microcontroller.

---

### 1. GPIO (General-Purpose Input/Output)

A **GPIO** pin is a programmable physical pin on a microcontroller that has **no single fixed job**—your software decides what it does by writing bits to memory-mapped registers.

#### How GPIO Differs from Normal Switches and Fixed Pins
* **Normal Mechanical Switch:** Only connects or disconnects two wires manually. It cannot be controlled by software or read voltage levels.
* **Fixed-Function Pin:** Pins like `VCC` (power), `GND` (ground), `RESET`, or `XTAL` (crystal oscillator) have one permanent electrical role and cannot be repurposed in code.
* **GPIO Pin:** Connected to internal digital logic that your code can reconfigure on the fly into either **Output** or **Input** mode:
  1. **Digital Output:**
     * **Push-Pull:** Actively drives the pin to `VCC` (`3.3V` = `1`) or `GND` (`0V` = `0`). Used for LEDs, relays, and logic signals.
     * **Open-Drain:** Only pulls the pin to `GND` or leaves it floating (disconnected). Used when multiple devices share a single wire (like I2C).
  2. **Digital Input:**
     * Reads whether an external signal (like a button or sensor) is `HIGH` or `LOW`.
     * Includes optional internal **Pull-Up** (weakly tied to `3.3V`) or **Pull-Down** (weakly tied to `0V`) resistors so an open button doesn't "float" and read random electrical noise.

---

### 2. Why PWM, UART, I2C, and SPI Are Written Alongside GPIO

A microcontroller might have only **32 or 48 physical pins**, yet contain **dozens of internal hardware peripherals** (timers, serial ports, ADCs, buses). There aren't enough physical pins to give every peripheral its own dedicated pin.

To solve this, MCUs use **Pin Multiplexing (Alternate Functions)**:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                  PIN MULTIPLEXING (INSIDE THE MICROCONTROLLER)              │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   Internal Peripherals             MUX (Software-Controlled)   Physical Pin │
│   ────────────────────             ─────────────────────────   ──────────── │
│   GPIO Controller  ──────────────► │\                                       │
│   UART1_TX         ──────────────► │ \────────────────────────►  Pin PA9    │
│   TIM1_CH2 (PWM)   ──────────────► │ /                                      │
│   I2C1_SCL         ──────────────► │/                                       │
│                                                                             │
│   Writing to the Alternate Function (AF) register flips the internal MUX!   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

* By default, a pin connects to the **GPIO** controller.
* By writing to an **Alternate Function** register, your code flips the internal multiplexer (MUX) so that the *exact same physical pin* is driven by **UART**, **PWM**, **I2C**, or **SPI** hardware instead.
* That is why datasheets label a pin like `PA9 (GPIO / UART1_TX / TIM1_CH2)`.

---

### 3. UART (Universal Asynchronous Receiver-Transmitter)

**UART** is a **2-wire**, point-to-point serial communication protocol used to stream bytes between two devices (e.g., MCU ↔ PC, MCU ↔ GPS module, MCU ↔ Bluetooth module).

* **Wires:**
  * `TX` (Transmit): Sends data out.
  * `RX` (Receive): Reads data in (connect `TX` of one device to `RX` of the other, plus shared `GND`).
* **"Asynchronous":** There is **no shared clock wire**. Both devices must agree in advance on the exact bit rate—called the **baud rate** (e.g., `115200` bits/sec).
* **How UART Differs from GPIO:**
  * With **GPIO**, your CPU must manually toggle a pin `HIGH` and `LOW` one bit at a time.
  * With **UART**, your code writes a whole byte (e.g., `b'A'` = `0x41`) into a hardware data register, and the UART peripheral automatically frames it with a **Start bit**, **8 data bits**, and a **Stop bit**, shifting it out at the exact baud rate without CPU intervention.

---

### 4. PWM (Pulse Width Modulation)

**PWM** is a technique for creating an **analog-like output** using a **digital** pin by switching it `HIGH` and `LOW` thousands of times per second.

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                        PWM DUTY CYCLE EXAMPLES                              │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   25% Duty Cycle (Dim LED):     ┌──┐      ┌──┐      ┌──┐                    │
│                                 │  └──────┘  └──────┘  └──────  (Avg ~0.8V) │
│                                                                             │
│   50% Duty Cycle (Half Speed):  ┌─────┐   ┌─────┐   ┌─────┐                 │
│                                 │     └───┘     └───┘     └───  (Avg ~1.65V)│
│                                                                             │
│   75% Duty Cycle (Bright LED):  ┌────────┐┌────────┐┌────────┐              │
│                                 │        └┘        └┘        └  (Avg ~2.5V) │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

* **Duty Cycle:** The percentage of each period the signal stays `HIGH` (`0%` = always `0V`, `100%` = always `3.3V`).
* **Functions:** Dimming LEDs, controlling DC motor speed, positioning servo motors (via pulse width, e.g., `1 ms`–`2 ms`), and generating audio tones.
* **Why It's a Peripheral:** Hardware **Timers** generate PWM waveforms continuously in the background with zero CPU overhead.

---

### 5. I2C (Inter-Integrated Circuit)

**I2C** is a **2-wire**, **multi-device** synchronous bus designed for short-distance communication on a circuit board (e.g., IMUs, temperature sensors, OLED displays, EEPROMs).

* **Wires:**
  * `SDA` (Serial Data): Bidirectional data line (requires **Open-Drain** GPIO + pull-up resistors).
  * `SCL` (Serial Clock): Clock signal driven by the controller.
* **Addressing:** Every device on the bus has a unique **7-bit address** (e.g., `0x3C` for an OLED, `0x68` for an MPU-6050 IMU). Dozens of devices can share the **exact same 2 wires**; the MCU selects a target by sending its address first.
* **Speed:** Relatively slow (`100 kHz` standard, `400 kHz` fast), ideal for small register reads/writes.

---

### 6. SPI (Serial Peripheral Interface)

**SPI** is a **4-wire**, **high-speed**, full-duplex synchronous bus used when fast data transfer is required (e.g., SD cards, TFT color displays, external Flash memory).

* **Wires:**
  * `MOSI` (Main Out, Sub In): Data from MCU to peripheral.
  * `MISO` (Main In, Sub Out): Data from peripheral to MCU (simultaneous send + receive).
  * `SCLK` (Serial Clock): Clock signal driven by the MCU.
  * `CS` / `SS` (Chip Select): One dedicated pin per device. Pulling a device's `CS` pin `LOW` activates it on the bus.
* **SPI vs. I2C:**
  * **SPI** is much faster (`10–80 MHz`) and full-duplex, **but** requires more pins (`3 shared + 1 CS per device`).
  * **I2C** uses only `2 wires` total regardless of device count, **but** is slower and half-duplex.

---

### 7. Peripheral Comparison Matrix

| Peripheral | Purpose | Wires | Clock Wire? | Typical Use Cases |
| :--- | :--- | :--- | :--- | :--- |
| **GPIO** | Basic `HIGH`/`LOW` control & sensing | `1` per pin | No | Buttons, LEDs, relays |
| **PWM** | Rapid digital pulsing for analog-like control | `1` per channel | Internal timer | LED dimming, DC motors, servos |
| **UART** | Point-to-point byte streaming | `2` (`TX`, `RX`) | No (baud rate) | Debug console, GPS, Bluetooth |
| **I2C** | Multi-device addressable sensor bus | `2` (`SDA`, `SCL`) | Yes (`SCL`) | Sensors (IMU, temp), small OLEDs |
| **SPI** | High-speed full-duplex data bus | `4+` (`MOSI`, `MISO`, `SCLK`, `CS`) | Yes (`SCLK`) | SD cards, TFT displays, flash chips |

---

### 8. Section 3.3 Self-Check

1. **Why can a single physical pin (like `PA9`) be labeled `GPIO`, `UART1_TX`, and `TIM1_CH2`?**
   * *Answer:* An internal **multiplexer (MUX)** lets software switch that physical pin between the GPIO controller and internal hardware peripherals (Alternate Functions).
2. **Why does I2C need pull-up resistors and Open-Drain outputs, whereas SPI uses Push-Pull?**
   * *Answer:* Multiple I2C devices share the bidirectional `SDA` line; Open-Drain prevents two devices from short-circuiting `VCC` to `GND` by only pulling `LOW` and letting the pull-up resistor return the line `HIGH`.
3. **When should you choose SPI over I2C?**
   * *Answer:* Choose **SPI** when you need high-speed or full-duplex transfers (e.g., displays, SD cards) and have enough pins for `CS`; choose **I2C** when pin count is tight and you have multiple low-speed sensors.

---

## 3.4 Register Bitmasking: Setting, Clearing, and Toggling Individual Bits

In Sections 3.2 and 3.3, you learned the six bitwise operators and how a single microcontroller port (such as `GPIOA` at `0x4002_0000`) packs dozens of independent hardware switches—LEDs, motor `PWM` pins, `UART` lines, and interrupt flags—into **one shared 32-bit register**.

Because 16 or 32 pins share the exact same 32-bit word in silicon, writing a raw value directly with `=` is catastrophic:

```rust
// ❌ DISASTER: Writing directly wipes out all other 31 bits in the register!
gpioa_odr = 0b0010_0000; // Turns PA5 ON, but silently turns OFF PA0..PA4 & PA6..PA15!
```

On a drone, overwriting an entire port register to blink one status LED could instantaneously shut down a motor `ESC` enable pin or reset an `SPI` Chip Select line sharing that same port. Instead, firmware engineers perform surgical **Register Bitmasking**—modifying only the target bit(s) while leaving every neighboring bit untouched.

---

### 1. The Physical Intuition: The Shared 32-Switch Breaker Panel

Think of a 32-bit hardware register as a **factory breaker panel** with 32 switches wired to 32 different subsystems on your robot:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│             SHARED 32-BIT HARDWARE REGISTER (e.g., GPIOA_ODR)               │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  Bit:   31 ... 10    9        8        7     6    5      4    3   2   1   0 │
│  Role:  [Unused]  [PWM_CS] [GPS_EN] [BUZZ]  [-] [LED]   [-]  [-] [-] [-] [ARM]
│  State:  0 ...  0    1        1        0     0    0      0    0   0   0   1 │
│                                                   ▲                         │
│                                                   │                         │
│                     We want to turn ONLY Bit 5 (LED) ON,                    │
│                     without touching Bit 9 (PWM_CS) or Bit 0 (ARM)!         │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

A **Bitmask** is a 32-bit stencil that marks *which* switches in the panel we are targeting (`1` = target bit, `0` = ignore). Every single-bit and multi-bit register operation reduces to five canonical recipes:

| Operation | Formula | Effect on Target Bit(s) | Effect on All Other Bits |
| :--- | :--- | :--- | :--- |
| **Set Bit `n` (`1`)** | `reg \|= 1 << n;` | Forced to **`1`** | **Unchanged** (`x \| 0 = x`) |
| **Clear Bit `n` (`0`)** | `reg &= !(1 << n);` | Forced to **`0`** | **Unchanged** (`x & 1 = x`) |
| **Toggle Bit `n` (`0 ↔ 1`)** | `reg ^= 1 << n;` | Flipped (**`0→1`**, **`1→0`**) | **Unchanged** (`x ^ 0 = x`) |
| **Test Bit `n` (`bool`)** | `(reg & (1 << n)) != 0` | Returns `true` if `1`, `false` if `0` | Masked out to `0` |
| **Modify Multi-Bit Field** | `reg = (reg & !(MASK << shift)) \| ((val & MASK) << shift);` | Cleared first, then set to `val` | **Unchanged** |

#### Why Each Recipe Works at the Gate Level

1. **Setting a Bit (`|= (1 << n)`):**
   `1 << 5` places a single `1` at Bit 5 and `0`s everywhere else (`0b0010_0000`). Since `bit | 0 == bit` and `bit | 1 == 1`, Bit 5 becomes `1` regardless of its previous state, while all other bits survive intact.
2. **Clearing a Bit (`&= !(1 << n)`):**
   Inverting the mask with `!` flips Bit 5 to `0` and all 31 other bits to **`1`** (`0b1111_..._1101_1111`). Since `bit & 1 == bit` and `bit & 0 == 0`, Bit 5 is wiped to `0` while every other bit passes through the AND gate untouched.
3. **Toggling a Bit (`^= (1 << n)`):**
   Since `bit ^ 0 == bit` and `bit ^ 1 == !bit`, XOR flips Bit 5 every time the line runs—ideal for heartbeat LEDs without tracking a separate `led_is_on: bool` variable.
4. **Modifying Multi-Bit Fields (Clear-Then-Set):**
   Many peripheral registers pack **2-bit**, **3-bit**, or **4-bit** fields per pin (for example, STM32 `GPIOA_MODER` assigns **2 bits per pin**: `00` = Input, `01` = Output, `10` = Alternate Function, `11` = Analog). You **cannot** just OR the new pattern in—`|` can turn `0`s into `1`s, never `1`s back into `0`s. Think of the formula as **erasing a spot on a whiteboard before writing the new value**:
   ```rust
   reg = (reg & !(MASK << shift)) | ((val & MASK) << shift);
   //    └────── Part A: Erase ────┘   └─── Part B: Write ───┘
   ```
   Suppose `reg = 0b1010_1101` and we want to change **bits `3..=2`** (`MASK = 0b11`, `shift = 2`) from `11` to `val = 0b10`:
   * **Part A — Erase (`reg & !(MASK << shift)`):** `MASK << 2` slides `0b0000_0011` over bits `3..=2` (`0b0000_1100`); `!` flips it to `0b1111_0011` (`0` = erase, `1` = keep); `&` wipes bits `3..=2` to `00` → `0b1010_0001`.
   * **Part B — Clamp & Slide (`(val & MASK) << shift`):** `val & MASK` is a **safety clamp** ensuring `val` can't spill past 2 bits into neighboring flags (`0b10 & 0b11 = 0b10`), then `<< 2` slides it into position → `0b0000_1000`.
   * **Combine (`|`):** `0b1010_0001 | 0b0000_1000` = **`0b1010_1001`** (only bits `3..=2` changed: `11 → 10`).

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│        MODIFYING A 2-BIT FIELD SAFELY (e.g., PA9: Output 01 -> AF 10)       │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  Initial MODER Bits [19:18]:   ... [ 0 1 ] ...   (Currently Output = 01)    │
│                                                                             │
│  ❌ WRONG (OR without Clear):                                               │
│     01 | 10  ───────────────►  ... [ 1 1 ] ...   (Corrupted! Analog Mode!)  │
│                                                                             │
│  ✅ RIGHT (Step 1: Clear with `!(0b11 << 18)`):                             │
│     01 & 00  ───────────────►  ... [ 0 0 ] ...   (Slot cleanly zeroed)      │
│                                                                             │
│  ✅ RIGHT (Step 2: OR new value `(0b10 << 18)`):                            │
│     00 | 10  ───────────────►  ... [ 1 0 ] ...   (Exact Alternate Function) │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

---

### 2. Preemptive Syntax Training: Mask Building & Rust Bitmask Idioms

In production robotics firmware, never scatter bare bit numbers like `1 << 5` through control loops. Define named `const` masks once at compile time (zero RAM, inlined directly into immediate CPU instructions):

```rust
// 1. Define explicit unsigned single-bit masks with `_u32`
const LED_PIN_MASK: u32    = 1_u32 << 5; // Bit 5: 0x0000_0020
const BUZZER_PIN_MASK: u32 = 1_u32 << 7; // Bit 7: 0x0000_0080

let mut gpioa_odr: u32 = 0x0000_0201; // Bit 9 (PWM_CS) and Bit 0 (ARM) already HIGH

// 2. SET Bit 5 (turn LED ON without disturbing Bits 9 and 0)
gpioa_odr |= LED_PIN_MASK;            // 0x0000_0221

// 3. CLEAR Bit 5 (turn LED OFF using `!`, NOT `~`)
gpioa_odr &= !LED_PIN_MASK;           // 0x0000_0201

// 4. TOGGLE Bit 7 (flip Buzzer state)
gpioa_odr ^= BUZZER_PIN_MASK;         // 0x0000_0281

// 5. TEST Bit 9 (Rust `if` strictly requires a `bool`, so compare `!= 0`)
let pwm_cs_high: bool = (gpioa_odr & (1_u32 << 9)) != 0; // true

// 6. SET or CLEAR MULTIPLE bits at once by combining masks with `|`
const TELEM_PINS_MASK: u32 = LED_PIN_MASK | BUZZER_PIN_MASK;
gpioa_odr |= TELEM_PINS_MASK;         // Turns both LED and Buzzer ON
gpioa_odr &= !TELEM_PINS_MASK;        // Turns both LED and Buzzer OFF
```

> [!TIP] Why `1_u32 << n` Matters in Rust
> An unsuffixed `1` defaults to `i32` (signed 32-bit). Always write `1_u32 << n` (or `1_u8 << n`, `1_u16 << n`) when building hardware masks so bit 31 never triggers signed arithmetic quirks or type mismatches against `u32` registers.

#### Extracting and Writing Multi-Bit Fields

To **read** a multi-bit field (such as a 4-bit sensor gain or 2-bit pin mode), shift down first, then mask; to **write** it, mask and clear first, then OR:

```rust
const MODE_MASK: u32 = 0b11; // 2-bit width mask
let pin_shift: u32 = 9 * 2;  // PA9 owns bits [19:18]

// READ 2-bit field at bits [19:18]:
let current_mode: u32 = (moder >> pin_shift) & MODE_MASK;

// WRITE new 2-bit field (0b10 = Alternate Function):
let new_mode: u32 = 0b10;
moder = (moder & !(MODE_MASK << pin_shift)) | ((new_mode & MODE_MASK) << pin_shift);
```

Notice `(new_mode & MODE_MASK)`: masking the incoming value before shifting guarantees a buggy caller passing `0b110` cannot spill over and corrupt Pin 10's bits (`[21:20]`).

---

### 3. Silicon-Level Ground Truth: Read-Modify-Write (RMW), Interrupt Races & Atomic `BSRR` / `W1C` Registers

When you write `gpioa_odr |= (1_u32 << 5);`, the microcontroller **cannot** flip one bit directly inside peripheral silicon in a single step. The CPU executes a **3-step Read-Modify-Write (RMW)** sequence across the system bus:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│             THE 3-STEP READ-MODIFY-WRITE (RMW) SILICON SEQUENCE             │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   1. READ   (`LDR r0, [r1]`): CPU fetches all 32 bits of ODR into R0.       │
│   2. MODIFY (`ORR r0, #32`):  ALU turns ON Bit 5 inside R0.                 │
│   3. WRITE  (`STR r0, [r1]`): CPU stores all 32 bits of R0 back to ODR.     │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

#### The Interrupt Race Condition Hazard

Because RMW takes multiple clock cycles, a hardware **Interrupt Service Routine (ISR)** can strike right between Step 1 (`LDR`) and Step 3 (`STR`):

```text
Time ──►
Main Loop:  [1. LDR ODR -> 0x0000] ──► [2. ORR Bit 5] ──────────────────► [3. STR 0x0020]
                                            │                                  ▲
                   ⚡ Hardware Interrupt!   │                                  │
ISR:                                        └─► [LDR -> ORR Bit 0 -> STR 0x0001]│
                                                                               │
Result in Silicon:  Bit 0 (Motor Arm / CS) is SILENTLY ERASED by Main Loop! ◄──┘
```

#### Hardware Solution 1: Atomic Bit Set/Reset Registers (`BSRR` / `SET` & `CLR`)

Silicon designers solve RMW races by giving peripherals **write-only atomic action registers** where **`1` triggers an action and `0` means "do nothing"**:

* **STM32 `GPIOx_BSRR` (32-bit Bit Set/Reset Register):**
  * **Lower 16 bits (`0..=15`):** Writing `1` sets that pin `HIGH`. Writing `0` has **no effect**.
  * **Upper 16 bits (`16..=31`):** Writing `1` resets (clears) that pin `LOW`. Writing `0` has **no effect**.
* **RP2040 / nRF52:** Provide dedicated `REG_SET` and `REG_CLR` hardware alias addresses with the same "write `1` to act, `0` ignored" behavior.

Because you only write `gpioa_bsrr = 1_u32 << 5;` (a **single `STR` instruction**, no `LDR` read step!), an interrupt firing before or after cannot lose updates to any other pin!

#### Hardware Solution 2: Write-1-to-Clear (`W1C`) Status & Interrupt Registers

Many peripheral **Interrupt Flag / Status Registers** (like UART/Timer/DMA status flags) use **Write-1-to-Clear (`W1C`)** silicon latches:
* **Reading** the register returns `1` for every active fault/interrupt.
* **Writing `1`** to a bit **clears** that hardware flag; **writing `0` leaves it unchanged**!
* *(Caution: Writing `sr &= !(1_u32 << 5)` on a `W1C` register writes `1`s to all *other* active flags you didn't intend to touch—wiping out unrelated interrupt flags! Instead, write only the single mask directly: `sr = 1_u32 << 5;`.)*

---

### 4. Practical Robotics Case Study: Configuring Drone PWM (`PA9`), Arming LED (`PA5`) & Fault Flags

Putting Sections 3.3 and 3.4 together: below is pure, `#![no_std]`, `#![forbid(unsafe_code)]`, zero-panic Rust logic modeling an STM32-style `GPIOA` pin setup—switching `PA5` to Digital Output (`0b01`) for an arming LED, switching `PA9` to Alternate Function (`0b10`) for `TIM1_CH2` motor `PWM`, generating an atomic `BSRR` write value, and inspecting status flags safely:

```rust
#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]
#![deny(unused_must_use)]

// 2-bit GPIO mode values (STM32 MODER register convention)
const MODE_INPUT: u32 = 0b00;
const MODE_OUTPUT: u32 = 0b01;
const MODE_ALT_FUNC: u32 = 0b10;
const MODE_MASK_2BIT: u32 = 0b11;

// Pin positions
const LED_PIN: u8 = 5;   // PA5: Onboard arming status LED
const MOTOR_PIN: u8 = 9; // PA9: TIM1_CH2 PWM output

// Status register bit flags
const FLAG_OVER_TEMP: u32 = 1_u32 << 7;
const FLAG_MOTOR_ARMED: u32 = 1_u32 << 0;

/// Configures a pin's 2-bit mode inside a 32-bit MODER register
/// without disturbing the other 15 pins sharing the same register.
pub fn set_pin_mode(moder_reg: &mut u32, pin: u8, mode: u32) {
    if pin > 15 {
        return; // Bounds guard: 16 pins (0..=15) fit in one 32-bit MODER register
    }
    let shift = (pin as u32) * 2;
    let clear_mask = !(MODE_MASK_2BIT << shift);
    let new_bits = (mode & MODE_MASK_2BIT) << shift;

    // Safe 2-bit update: Clear old 2 bits first, then OR new 2 bits
    *moder_reg = (*moder_reg & clear_mask) | new_bits;
}

/// Computes an atomic BSRR write value (single-cycle store, no RMW race on hardware).
#[inline(always)]
pub const fn bsrr_mask(pin: u8, high: bool) -> u32 {
    if pin > 15 {
        return 0;
    }
    if high {
        1_u32 << (pin as u32)        // Bits 0..=15: Set pin HIGH
    } else {
        1_u32 << ((pin as u32) + 16) // Bits 16..=31: Reset pin LOW
    }
}

/// Checks whether the motor controller is safe to spin.
#[inline(always)]
pub const fn is_safe_to_arm(status_reg: u32) -> bool {
    let armed = (status_reg & FLAG_MOTOR_ARMED) != 0;
    let over_temp = (status_reg & FLAG_OVER_TEMP) != 0;
    armed && !over_temp
}

pub fn configure_flight_pins() -> (u32, u32, bool) {
    let mut gpioa_moder: u32 = 0xA800_0000; // Hardware reset value (debug pins reserved)

    // 1. Set PA5 as Digital Output (0b01) for LED, and PA9 as Alternate Function (0b10) for PWM
    set_pin_mode(&mut gpioa_moder, LED_PIN, MODE_OUTPUT);
    set_pin_mode(&mut gpioa_moder, MOTOR_PIN, MODE_ALT_FUNC);

    // 2. Reconfigure PA9 safely from Output (0b01) -> Alt Func (0b10) without creating 0b11
    let mut test_reg: u32 = MODE_OUTPUT << ((MOTOR_PIN as u32) * 2);
    set_pin_mode(&mut test_reg, MOTOR_PIN, MODE_ALT_FUNC);

    // 3. Build atomic BSRR value to pull PA5 HIGH
    let bsrr_write = bsrr_mask(LED_PIN, true);

    // 4. Inspect motor status flags
    let ok = is_safe_to_arm(FLAG_MOTOR_ARMED);
    let _ = (MODE_INPUT, test_reg);

    (gpioa_moder, bsrr_write, ok)
}
```

> [!NOTE] From `&mut u32` Now to Real Hardware Registers Later
> Notice how all bitmasking logic here is **100% pure Safe Rust** (`#![forbid(unsafe_code)]`) and completely testable on your laptop. In Chapters 10–11, you'll see how `PAC` crates (`svd2rust`) wrap raw hardware addresses into safe `.modify(|r, w| ...)` closures that compile down to these exact bitmask instructions.

---

### 5. Multi-Language Contrast Matrix: Register Bitmasking

| Feature | Rust (`no_std`) | C (Bare Metal) | Java | Python |
| :--- | :--- | :--- | :--- | :--- |
| **Clear Bit `n` Syntax** | `reg &= !(1_u32 << n)` | `reg &= ~(1U << n)` | `reg &= ~(1 << n)` | `reg &= ~(1 << n)` (infinite width!) |
| **Bit 31 Mask (`1 << 31`)** | ✅ **Safe:** `1_u32 << 31` is explicitly unsigned. | ❌ **Undefined Behavior:** `1 << 31` shifts into signed `int` sign bit! Must write `1U << 31`. | ⚠️ **Signed Only:** `1 << 31` yields negative `Integer.MIN_VALUE` (`-2147483648`). | ⚠️ **Unbounded:** `~mask` produces negative numbers (`~0xFF == -256`) due to infinite sign bits! |
| **Testing a Bit in `if`** | `if (reg & mask) != 0` (enforced `bool`) | `if (reg & mask)` (any non-zero int is truthy) | `if ((reg & mask) != 0)` (enforced `boolean`) | `if reg & mask:` (truthy integer) |
| **Safe Register Abstractions** | Zero-cost `PAC` closures (`r.bits()`, `w.set_bit()`) & `bitflags` | Error-prone `#define` macros or non-portable C bitfields | Not applicable (no bare-metal MMIO) | Not applicable (`ctypes` / slow runtime wrappers) |

---

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

#### Trap 1: Skipping the Clear Step on Multi-Bit Fields
If a 2-bit register field currently holds `0b01` (Output) and you execute `moder |= 0b10 << shift` without clearing first, you get `0b01 | 0b10 = 0b11` (Analog mode)—disabling the pin silently with zero compiler errors.
* **Fix:** Always clear the entire field width first: `(reg & !(FIELD_MASK << shift)) | ((val & FIELD_MASK) << shift)`.

#### Trap 2: Using RMW Clear (`&= !flag`) on a `W1C` Status Register
Suppose an interrupt status register (`SR`) has two pending flags (`Bit 0` UART RX Ready, `Bit 5` Timer Overflow), and `SR` is **Write-1-to-Clear**:
```rust
// Suppose sr currently reads 0b0010_0001 (Bits 0 and 5 are pending)
// ❌ BUG ON W1C REGISTERS:
// !(1_u32 << 5) = 0b1111_..._1101_1111, so sr & !(1 << 5) writes a `1` to Bit 0!
// Hardware sees `1` on Bit 0 and ACCIDENTALLY CLEARS the UART RX flag too!
```
* **Fix:** Read the datasheet carefully. On `W1C` registers, write **only** the bit you want to clear (`sr = 1_u32 << 5;`), never `&= !mask`.

#### Trap 3: Unsigned vs. Signed Mask Mismatch (`error[E0308]` / `error[E0277]`)
Forgetting `_u32` when declaring an independent mask variable causes Rust to infer `i32`, which cannot be combined with a `u32` hardware register:
```rust
let mut reg: u32 = 0;
let flag: i32 = 1 << 5;
reg |= flag; // ❌ COMPILATION FAILS!
```
```text
error[E0308]: mismatched types
 --> src/main.rs:3:12
  |
3 |     reg |= flag;
  |            ^^^^ expected `u32`, found `i32`

error[E0277]: no implementation for `u32 |= i32`
 --> src/main.rs:3:9
  |
3 |     reg |= flag;
  |         ^^ no implementation for `u32 |= i32`
```
* **Fix:** Always suffix mask constants with the exact register width: `const FLAG: u32 = 1_u32 << 5;`.

#### Trap 4: Treating a Masked Integer as a Boolean (`error[E0308]`)
In C, `if (reg & (1 << 5))` compiles because any non-zero integer is truthy. Rust strictly rejects integers in `if` conditions:
```rust
let reg: u32 = 0b0010_0000;
if reg & (1 << 5) { } // ❌ COMPILATION FAILS!
```
```text
error[E0308]: mismatched types
 --> src/main.rs:2:8
  |
2 |     if reg & (1 << 5) { }
  |        ^^^^^^^^^^^^^^ expected `bool`, found `u32`
```
* **Fix:** Always compare explicitly against zero: `if (reg & (1_u32 << 5)) != 0 { /* ... */ }`.

---

### 7. Section 3.4 Self-Check

1. **Why is `gpioa_odr = 1_u32 << 5;` dangerous when you only want to turn on an LED on Pin `PA5`?**
   * *Answer:* Direct assignment `=` overwrites all 32 bits of the port register, forcing the other 31 bits to `0` and disabling unrelated pins sharing `GPIOA`. Use `gpioa_odr |= 1_u32 << 5;` (or an atomic `BSRR` write).
2. **A 2-bit `MODER` field for `PA4` (bits `[9:8]`) currently holds `0b01`. What happens if you run `moder |= 0b10 << 8;` without clearing first?**
   * *Answer:* `0b01 | 0b10` evaluates to `0b11` (Analog mode) instead of `0b10` (Alternate Function). You must clear first: `moder = (moder & !(0b11_u32 << 8)) | (0b10_u32 << 8);`.
3. **Why do STM32 `BSRR` (Bit Set/Reset) registers eliminate Read-Modify-Write interrupt race conditions?**
   * *Answer:* `BSRR` acts on `1` bits and ignores `0` bits, so setting or clearing a pin compiles to a **single atomic `STR` write instruction** without reading the previous register value first.
4. **Why should you write `sr = 1_u32 << 5;` instead of `sr &= !(1_u32 << 5);` on a Write-1-to-Clear (`W1C`) interrupt flag register?**
   * *Answer:* On a `W1C` register, writing `1` clears a flag and writing `0` leaves it untouched. Using `&= !(1 << 5)` writes `1`s to *every other* active flag bit, accidentally wiping out unrelated pending interrupts.

---

## 3.5 Endianness: Little-Endian vs. Big-Endian Conversions (`to_le_bytes`, `from_be_bytes`)

In Section 3.2, we manually assembled a 16-bit sensor reading by shifting the High Byte left by 8 and OR-ing the Low Byte: `(msb as u16) << 8 | (lsb as u16)`. That worked because the sensor happened to send its **Most Significant Byte (MSB)** first.

In real robotics systems, a single drone talks to multiple chips and protocols at once—and **different chips disagree on which byte comes first**:
* Your **MPU-6050 IMU** sends 16-bit gyro values **High Byte first** (**Big-Endian**).
* Your **STM32 / ESP32 / RP2040 CPU** stores integers in SRAM **Low Byte first** (**Little-Endian**).
* Your **MAVLink / USB / BLE telemetry link** expects **Little-Endian**, while **UDP/IP network headers** and **CAN/SPI sensors** often expect **Big-Endian**.

Mixing up byte order doesn't crash the compiler—it silently turns a gentle `1` mm/s drift (`0x0001`) into `256` mm/s (`0x0100`), or turns a `1.5` m altitude into `38,400` m!

---

### 1. The Physical Intuition: Big-Endian vs. Little-Endian in SRAM Mailboxes

Remember from Chapter 2 that **every SRAM address holds exactly 1 byte (8 bits)**. Storing a multi-byte number like the 32-bit hex value `0x1234_5678` requires **4 consecutive byte mailboxes** (`0x2000_0000` through `0x2000_0003`):
* **`0x12`** = **MSB (Most Significant Byte)** — the "big end" (worth $0x12 \times 16^6$, like the thousands place in `1,234`).
* **`0x78`** = **LSB (Least Significant Byte)** — the "little end" (worth $0x78$, like the ones place in `1,234`).

There are two ways to line those 4 bytes up in memory or on a serial wire:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│        STORING `0x1234_5678` IN 4 CONSECUTIVE SRAM BYTES (OR ON UART)       │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  1. BIG-ENDIAN ("Big End First" — MSB at Lowest Address / Sent First)       │
│                                                                             │
│     Address:   0x2000_0000   0x2000_0001   0x2000_0002   0x2000_0003        │
│     Byte:       [ 0x12 ]      [ 0x34 ]      [ 0x56 ]      [ 0x78 ]          │
│                   ▲                                         ▲               │
│                  MSB                                       LSB              │
│     • Reads left-to-right just like human writing (`12 34 56 78`).          │
│     • Used by: Network protocols (TCP/IP), I2C/SPI IMUs, PNG/BMP headers.   │
│                                                                             │
│  ─────────────────────────────────────────────────────────────────────────  │
│                                                                             │
│  2. LITTLE-ENDIAN ("Little End First" — LSB at Lowest Address / Sent First) │
│                                                                             │
│     Address:   0x2000_0000   0x2000_0001   0x2000_0002   0x2000_0003        │
│     Byte:       [ 0x78 ]      [ 0x56 ]      [ 0x34 ]      [ 0x12 ]          │
│                   ▲                                         ▲               │
│                  LSB                                       MSB              │
│     • Looks "backwards" byte-by-byte, with the least significant byte first.│
│     • Used by: ARM Cortex-M (STM32/RP2040), RISC-V (ESP32-C3), x86, MAVLink.│
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

> [!IMPORTANT] Endianness Swaps **Bytes**, Not Bits Inside a Byte!
> Inside a single byte like `0x12` (`0b0001_0010`), the 8 bits stay in their normal order. Endianness only changes the order of **whole bytes** when a multi-byte value (`u16`, `u32`, `f32`, `u64`) is split across memory addresses or transmitted byte-by-byte over UART/SPI/I2C.

#### Where Each Byte Order Appears in Robotics

| System / Protocol | Byte Order | Common Robotics Examples |
| :--- | :--- | :--- |
| **ARM Cortex-M / RISC-V / x86 CPUs** | **Little-Endian** | STM32F4/H7, RP2040/RP2350, ESP32-C3/C6, laptop/Raspberry Pi |
| **I2C / SPI Sensor Datasheets** | **Usually Big-Endian** *(check datasheet!)* | MPU-6050 IMU, VL53L0X ToF, BMP280 *(some sensors like BNO055 use LE!)* |
| **Drone Telemetry & Buses** | **Mixed** | MAVLink (`LE`), USB/BLE (`LE`), Ethernet/UDP/IP (`BE`), CAN (`varies`) |

---

### 2. Preemptive Syntax Training: Rust's Built-in Endianness Methods

Instead of writing manual bit-shift pipelines (`(b[0] << 24) | (b[1] << 16) | ...`) every time you parse a sensor or serialize a float, every Rust numeric primitive (`u16`, `i16`, `u32`, `i32`, `f32`, `u64`, `f64`) provides built-in, zero-allocation **`const fn`** methods in `core`:

| Method | Direction | Meaning | Typical Robotics Use |
| :--- | :--- | :--- | :--- |
| `T::from_be_bytes([u8; N])` | Bytes $\rightarrow$ Number | Interpret bytes as **Big-Endian** | Decoding I2C/SPI sensor registers & IP packets |
| `T::from_le_bytes([u8; N])` | Bytes $\rightarrow$ Number | Interpret bytes as **Little-Endian** | Decoding MAVLink, USB, BLE, or DMA byte buffers |
| `val.to_be_bytes()` | Number $\rightarrow$ `[u8; N]` | Encode number as **Big-Endian** | Writing Big-Endian sensor config or network headers |
| `val.to_le_bytes()` | Number $\rightarrow$ `[u8; N]` | Encode number as **Little-Endian** | Serializing telemetry floats/ints for radio transmission |
| `from_ne_bytes` / `to_ne_bytes` | Native-Endian | Uses CPU's native order | **Avoid for wire protocols!** (Not portable across CPUs) |

```rust
// 1. Decoding Big-Endian sensor bytes (e.g., 0x1A, 0xF4 = 6,900 mm LiDAR reading)
let lidar_bytes: [u8; 2] = [0x1A, 0xF4];
let distance_mm: u16 = u16::from_be_bytes(lidar_bytes); // 0x1AF4 == 6900

// 2. Decoding Signed Negative Two's Complement sensor bytes (e.g., -250 = 0xFF06)
let gyro_bytes: [u8; 2] = [0xFF, 0x06];
let gyro_raw: i16 = i16::from_be_bytes(gyro_bytes); // -250

// 3. Encoding a 32-bit float (`f32`) into Little-Endian wire bytes (Zero `unsafe`!)
let altitude_m: f32 = 12.5;
let wire_bytes: [u8; 4] = altitude_m.to_le_bytes(); // [0x00, 0x00, 0x48, 0x41]

// 4. Reconstructing the `f32` back on the receiver:
let decoded_alt: f32 = f32::from_le_bytes(wire_bytes); // 12.5_f32
```

> [!TIP] Zero-Cost Float Serialization Without `unsafe`
> In C, converting `float` to raw bytes often tempts programmers into `uint8_t *p = (uint8_t*)&val` (risking strict-aliasing Undefined Behavior). In Rust, `f32::to_le_bytes()` and `f32::from_le_bytes()` are **100% pure Safe Rust**, work in `#![no_std]`, and are `const fn`!

---

### 3. Silicon-Level Ground Truth: Why ARM & RISC-V Prefer Little-Endian + Hardware `REV`

Why do modern microcontrollers (ARM Cortex-M, RISC-V, x86) store `0x1234_5678` as `[0x78, 0x56, 0x34, 0x12]` when humans find `[0x12, 0x34, 0x56, 0x78]` easier to read?

1. **Address Invariance Across Sizes:** If `0x0000_002A` (`42`) sits at `0x2000_0000` in Little-Endian (`[0x2A, 0x00, 0x00, 0x00]`), reading `0x2000_0000` as a `u8`, a `u16`, or a `u32` all read the **exact same base address** and return `42`! In Big-Endian (`[0x00, 0x00, 0x00, 0x2A]`), reading as a `u8` requires adding `+3` to the pointer (`0x2000_0003`).
2. **Hardware Byte-Swapping in 1 Clock Cycle (`REV`):** When you call `u32::from_be_bytes(...)` on a Little-Endian ARM Cortex-M4, LLVM does **not** emit slow bit-shift loops:
   * **`from_le_bytes`:** Compiles to a single **`LDR r0, [r1]`** (0 swap cost—it already matches SRAM!).
   * **`from_be_bytes`:** Compiles to **`LDR r0, [r1]`** followed by a dedicated silicon instruction **`REV r0, r0`** (or **`REV16`** / **`REVSH`** for 16-bit), which reverses the 4 bytes inside the 32-bit register in **1 single clock cycle** ($5.95\,\text{ns}$ at $168\,\text{MHz}$).

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│          ARM CORTEX-M `REV` SILICON INSTRUCTION (`from_be_bytes`)           │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│   SRAM Bytes (I2C Packet):  [ 0x12 ] [ 0x34 ] [ 0x56 ] [ 0x78 ]             │
│                                 │                                           │
│   1. `LDR r0, [r1]`  ──────►  R0 = 0x7856_3412  (CPU reads raw LE order)    │
│                                 │                                           │
│   2. `REV r0, r0`    ──────►  R0 = 0x1234_5678  (1-cycle hardware wire swap)│
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

---

### 4. Practical Robotics Case Study: Dual-Protocol Drone Bridge (Big-Endian IMU $\rightarrow$ Little-Endian Telemetry)

Here is a real-world flight-controller bridge in pure `#![no_std]` Safe Rust: it reads 4 raw **Big-Endian** bytes from an MPU-6050 IMU over I2C (`accel_z` and `gyro_z`), scales them into physical `f32` units, and packs a 10-byte **Little-Endian** telemetry packet for the ground-station radio:

```rust
#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]
#![deny(unused_must_use)]

const GYRO_SCALE_DPS_PER_LSB: f32 = 1.0 / 131.0;   // MPU-6050 +/-250 deg/s range
const ACCEL_SCALE_G_PER_LSB: f32 = 1.0 / 16384.0;  // MPU-6050 +/-2g range

/// Decodes Big-Endian I2C IMU bytes ([accel_z_msb, accel_z_lsb, gyro_z_msb, gyro_z_lsb])
/// and packs them into a 10-byte Little-Endian telemetry frame:
/// [seq_le (2B) | accel_z_g_le (4B) | gyro_z_dps_le (4B)].
pub fn encode_imu_telemetry(seq: u16, imu_bytes: &[u8]) -> Result<[u8; 10], &'static str> {
    // Upfront bounds guard: guarantees indices 0..=3 cannot panic (NASA Rule #5)
    if imu_bytes.len() < 4 {
        return Err("IMU buffer too short");
    }

    // 1. Parse Big-Endian signed 16-bit sensor readings from I2C bytes
    let raw_accel_z: i16 = i16::from_be_bytes([imu_bytes[0], imu_bytes[1]]);
    let raw_gyro_z: i16 = i16::from_be_bytes([imu_bytes[2], imu_bytes[3]]);

    // 2. Convert to f32 physical units (single-precision hardware FPU)
    let accel_z_g: f32 = (raw_accel_z as f32) * ACCEL_SCALE_G_PER_LSB;
    let gyro_z_dps: f32 = (raw_gyro_z as f32) * GYRO_SCALE_DPS_PER_LSB;

    // 3. Serialize to Little-Endian wire bytes with zero heap allocation
    let seq_bytes = seq.to_le_bytes();
    let accel_bytes = accel_z_g.to_le_bytes();
    let gyro_bytes = gyro_z_dps.to_le_bytes();

    Ok([
        seq_bytes[0], seq_bytes[1],
        accel_bytes[0], accel_bytes[1], accel_bytes[2], accel_bytes[3],
        gyro_bytes[0], gyro_bytes[1], gyro_bytes[2], gyro_bytes[3],
    ])
}
```

---

### 5. Multi-Language Contrast Matrix: Endianness & Byte Serialization

| Feature | Rust (`no_std`) | C (Bare Metal) | Java | Python |
| :--- | :--- | :--- | :--- | :--- |
| **Built-in Endian API** | `from_be_bytes`, `to_le_bytes` (`const fn` in `core`) | None standard (`ntohl` is POSIX/OS only; manual shifts or intrinsics) | `ByteBuffer.order(ByteOrder.LITTLE_ENDIAN)` | `int.from_bytes(..., "big")` / `struct.pack("<f", ...)` |
| **Float-to-Bytes Safety** | ✅ **Zero-UB Safe Rust:** `f32::to_le_bytes()` | ❌ **Pointer aliasing UB** if casting `float*` to `uint8_t*` without `memcpy` | Safe, but allocates/wraps `ByteBuffer` | Safe, but allocates `bytes` objects on Heap |
| **Byte Count Checking** | ✅ **Compile-time enforced:** `[u8; 2]` for `u16`, `[u8; 4]` for `u32` | ❌ Raw pointer `uint8_t*` has no length check (silent over-reads) | Runtime `BufferUnderflowException` | Runtime `struct.error` |
| **Execution Cost** | 0–1 clock cycle (`LDR` / `REV`) | 0–1 clock cycle (if written carefully) | JVM method & bounds overhead | Microseconds of CPython interpreter overhead |

---

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

#### Trap 1: Passing a Dynamic Slice `&[u8]` Directly to `from_be_bytes` (`error[E0308]`)
`u32::from_be_bytes` requires a fixed-length `[u8; 4]` array known at compile time—never a dynamically sized slice `&[u8]`:
```rust
pub fn bad_slice(pkt: &[u8]) -> u32 {
    u32::from_be_bytes(&pkt[0..4]) // ❌ COMPILATION FAILS!
}
```
```text
error[E0308]: mismatched types
 --> src/main.rs:2:24
  |
2 |     u32::from_be_bytes(&pkt[0..4])
  |     ------------------ ^^^^^^^^^^ expected `[u8; 4]`, found `&[u8]`
  |     |
  |     arguments to this function are incorrect
```
* **Fix:** Guard `pkt.len() >= 4` and construct `[pkt[0], pkt[1], pkt[2], pkt[3]]` explicitly (or use `TryInto`, covered in Chapter 5).

#### Trap 2: Using `from_ne_bytes` / `to_ne_bytes` on Communication Buses
`ne` stands for **Native Endian**—meaning it silently changes behavior depending on which CPU compiles the code. Your UART packet works between two Little-Endian chips (STM32 $\leftrightarrow$ x86 laptop), then corrupts every number the day you connect a Big-Endian peripheral or network stack.
* **Fix:** Always pick `le` or `be` explicitly to match the protocol specification or sensor datasheet.

#### Trap 3: Unsigned vs. Signed Endian Decoding (`u16` vs. `i16`)
A gyroscope rotating slightly counterclockwise reports `-250` (`0xFF, 0x06` in Two's Complement). Calling `u16::from_be_bytes([0xFF, 0x06])` produces **`65286`** instead of **`-250`**—commanding the drone's PID controller to spin violently in the wrong direction!
* **Fix:** Check whether the datasheet specifies signed (`i16`) or unsigned (`u16`) data, and call `i16::from_be_bytes` directly for signed Two's Complement values.

---

### 7. Section 3.5 Self-Check

1. **In Little-Endian memory starting at `0x2000_0000`, in what byte order is `0xDEAD_BEEF` stored?**
   * *Answer:* `[0xEF, 0xBE, 0xAD, 0xDE]` (`0xEF` is the LSB at `0x2000_0000`; `0xDE` is the MSB at `0x2000_0003`).
2. **Why can `f32::to_le_bytes()` be used inside `#![forbid(unsafe_code)]` flight code?**
   * *Answer:* Rust's standard `core` library implements `to_le_bytes` / `from_le_bytes` directly as safe `const fn` primitives, preventing the strict-aliasing pointer bugs common in C.
3. **You receive a Big-Endian 2-byte Two's Complement reading `[0xFF, 0xFE]` from an accelerometer. Which method decodes it to `-2`?**
   * *Answer:* `i16::from_be_bytes([0xFF, 0xFE])` (`u16::from_be_bytes` would incorrectly yield `65534`).
4. **Why should `to_ne_bytes()` never appear in a UART or radio packet serializer?**
   * *Answer:* Native-Endian (`ne`) depends on the host CPU's architecture rather than the wire protocol specification, breaking cross-device compatibility.
