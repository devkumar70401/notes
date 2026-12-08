# Chapter 3: Low-Level Types, Bit Manipulation & Hardware Registers

> [!NOTE] Chapter Roadmap
> Microcontrollers speak in voltages, bit flags, byte streams, and fixed-address hardware buffers. In this chapter, you will follow a uniform **7-step hardware-to-Rust flow** across every section:
> * **3.1** Hexadecimal & binary literals, memory maps, and zero-copy byte slices (`&[u8]`)
> * **3.2** Bitwise operators (`&`, `|`, `^`, `!`, `<<`, `>>`) and ALU shift mechanics
> * **3.3** Hardware pin multiplexing (`GPIO`, `PWM`, `UART`, `I2C`, `SPI`) and surgical Register Bitmasking (`MODER`, `ODR`, `BSRR`, `W1C`)
> * **3.4** Endianness conversions (`to_le_bytes`, `from_be_bytes`) and ARM's 1-cycle `REV` instruction
> * **3.5** Struct memory layouts, alignment, padding, and `#[repr(C)]` / `#[repr(packed)]` for DMA and hardware buffers
>
> Standalone robotics case studies follow `#![no_std]` and `#![forbid(unsafe_code)]` conventions; where an example previews `Result`, `Option`, `match` (**Chapters 4–5**), `PAC`/`svd2rust` (**Chapters 10–11**), or peripheral details (**Chapters 15–19**), it is explicitly tagged.

---

## 3.1 Hexadecimal, Binary Literals, and Byte Slices (`&[u8]`)

Microcontrollers don't understand high-level objects or JSON strings. At the copper level, wires carry electrical voltages:
* **`0 V`** = logic `0`
* **`3.3 V`** = logic `1`

To command motors, read gyroscopes, and send telemetry, we speak in raw bits, hexadecimal addresses, and byte slices—with **zero runtime overhead** and **compile-time memory safety**.

### 1. The Physical Intuition: Light Switches, Hexadecimal & The Byte Slice Window

#### Part A: The 8 Toggle Switches & Hexadecimal
Imagine a wall of **8 toggle switches**:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                   THE 8 TOGGLE SWITCHES (1 BYTE = 8 BITS)                   │
├─────────────────────────────────────────────────────────────────────────────┤
│     Switch 7   Switch 6   Switch 5   Switch 4   Switch 3   Switch 2   Switch 1   Switch 0 │
│       [▲]        [▼]        [▲]        [▲]        [▼]        [▼]        [▼]        [▲]    │
│        1          0          1          1          0          0          0          1     │
│       ON         OFF        ON         ON         OFF        OFF        OFF        ON     │
│     (3.3V)      (0V)      (3.3V)     (3.3V)       (0V)       (0V)       (0V)     (3.3V)   │
└─────────────────────────────────────────────────────────────────────────────┘
```

* **Bit:** A single switch—**UP (`1`)** or **DOWN (`0`)**.
* **Byte (Octet):** A group of **8 switches**, yielding $2^8 = 256$ unique patterns (`0` to `255`).
* **Why Decimal Fails:** Saying *"the board is set to decimal 177"* hides which physical switches are ON. Instead, **Binary Literals (`0b...`)** show every wire directly (`let motor_control_byte = 0b1011_0001;`).
* **The Hexadecimal Shortcut (4-Bit Nibbles):** Modern MCUs (ARM Cortex-M4, ESP32) use **32-bit registers**. Writing `0b01000000000000100000000000000000` by hand invites typos. Splitting a byte into two 4-bit **Nibbles** ($2^4 = 16$ values, `0`–`F`) solves this:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                      FROM BINARY SWITCHES TO HEXADECIMAL                    │
├─────────────────────────────────────────────────────────────────────────────┤
│   Full 8-Bit Byte:               1   0   1   1   0   0   0   1              │
│                                 └───┬───┘   └───┬───┘                       │
│   Split into 4-bit Nibbles:     [ 1 0 1 1 ] [ 0 0 0 1 ]                     │
│   Each 4-bit value (0 to 15):       11           1                          │
│   Single Hexadecimal Digit:          B           1     ──► Hex: 0xB1        │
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

> [!NOTE] What Is Hexadecimal?
> Hexadecimal (base-16) is a compact human shorthand for binary. **Two hex characters = one 8-bit byte** (`0x00` = `0`, `0xFF` = `255`), with zero runtime cost.

#### Part B: Fixed Arrays vs. Byte Slices (The Bread Loaf & The Magnifying Glass)

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                   THE BREAD LOAF VS. THE SLICING FRAME                      │
├─────────────────────────────────────────────────────────────────────────────┤
│  1. THE FIXED ARRAY: `[u8; 6]` (The Entire Baked Loaf)                      │
│     [ Byte 0 ] [ Byte 1 ] [ Byte 2 ] [ Byte 3 ] [ Byte 4 ] [ Byte 5 ]       │
│     • Owns all 6 bytes; size is fixed forever at compile time.              │
│                                                                             │
│  2. THE BYTE SLICE: `&[u8]` (The Magnifying Glass / Window)                 │
│                       ┌───────────────────────┐                             │
│     [ Byte 0 ] [ Byte 1 ] [ Byte 2 ] [ Byte 3 ] [ Byte 4 ] [ Byte 5 ]       │
│                       └───────────────────────┘                             │
│                       ▲                       ▲                             │
│            Slice starts here (ptr)    Slice length = 3 bytes                │
│     • Does NOT own the bread! Lightweight viewing window into existing RAM. │
│     • Creating a slice copies ZERO bytes of payload data!                   │
└─────────────────────────────────────────────────────────────────────────────┘
```

* **Fixed Array (`[T; N]`):** Size `N` is part of the type (`let pkt: [u8; 4] = [0xAA, 0x55, 0x01, 0xFF];`). `[u8; 4]` and `[u8; 5]` are incompatible types. `[u8; N]` is **not** a pointer—it is the actual `N` bytes sitting in memory.
* **Byte Slice (`&[u8]`):** A borrowed, read-only view into contiguous bytes (in Flash, Stack, or SRAM), letting one function accept variable-length packets without copying.
* **`usize` Indexing:** An unsigned integer matching the CPU's pointer width (**32 bits / 4 bytes** on ARM Cortex-M; **64 bits / 8 bytes** on 64-bit CPUs). Rust requires `usize` for all slice lengths and indices (`packet.len()`, `packet[idx]`), preventing `u8` (`0..=255`) overflow when indexing buffers.

### 2. Preemptive Syntax Training: Low-Level Literals & Slicing Ranges

#### Low-Level Literals in Rust
1. **Number Prefixes (`0b`, `0x`, `0o`):** All four below compile to the exact same byte (`240`):
   ```rust
   let binary_val  = 0b1111_0000; // Binary (Base 2)
   let hex_val     = 0xF0;        // Hexadecimal (Base 16)
   let octal_val   = 0o360;       // Octal (Base 8)
   let decimal_val = 240;         // Decimal (Base 10)
   ```
2. **Visual Digit Separator (`_`):** Group nibbles or 16-bit halves anywhere (`let mask = 0b1100_1010_1111_0000_u16;`, `let gpio_base = 0x4002_0000_u32;`)—stripped during parsing at zero runtime cost.
3. **Explicit Type Suffixes (`_u8`, `_u16`, `_u32`, `_usize`):** Rust defaults unsuffixed integers to `i32`, whereas hardware registers and buffers expect unsigned widths:
   ```rust
   let small_reg: u8 = 0xFF_u8;    // 8 bits (1 byte)
   let bus_addr: u32 = 0x4000_u32; // 32 bits (4 bytes)
   let array_idx     = 12_usize;   // Pointer-sized index
   ```
4. **Byte Literals (`b'...'`) & Byte String Literals (`b"..."`):** `'A'` is a 4-byte Unicode `char`; `b'A'` is a 1-byte ASCII `u8`, and `b"PING"` creates `&'static [u8; 4]` stored in Flash ROM (`.rodata`):
   ```rust
   let ascii_char: char = 'A';  // ❌ 4 BYTES (Unicode: U+0041)
   let ascii_byte: u8   = b'A'; // ✅ 1 BYTE (Decimal 65, Hex 0x41)
   let handshake        = b"PING"; // &'static [u8; 4] -> [0x50, 0x49, 0x4E, 0x47]
   ```

> [!NOTE] Why `&` Appears on Both Sides (`let buf: &[u8] = &[0xFF, 0xFE, 0x01];`)
> * **Left side (`: &[u8]`):** Declares `buf` as a slice reference (fat pointer), not an owned `[u8; 3]` array.
> * **Right side (`= &[...]`):** `[0xFF, 0xFE, 0x01]` has type `[u8; 3]`; `&` borrows it as `&[u8; 3]`, which coerces to `&[u8]`.
> * **Who owns the array?** Compile-time constants (`&[0xFF, 0xFE, 0x01]`) use **static promotion** into Flash/ROM (`.rodata`, `'static`); runtime elements (`&[read_uart(), 0x01]`) live in a temporary stack `[u8; N]` for the current scope.

#### Slicing Ranges (`..` and `..=`)
```rust
let raw_data: [u8; 6] = [0x10, 0x20, 0x30, 0x40, 0x50, 0x60];

let middle_slice: &[u8]    = &raw_data[1..4];  // [0x20, 0x30, 0x40] (len = 3, excludes 4)
let start_slice: &[u8]     = &raw_data[..3];   // [0x10, 0x20, 0x30] (len = 3, from 0)
let tail_slice: &[u8]      = &raw_data[3..];   // [0x40, 0x50, 0x60] (len = 3, to end)
let all_slice: &[u8]       = &raw_data[..];    // All 6 bytes (len = 6)
let inclusive_slice: &[u8] = &raw_data[1..=3]; // [0x20, 0x30, 0x40] (len = 3, includes 3)
```

### 3. Silicon-Level Ground Truth: 32-Bit Hex Memory Maps, SRAM Hardware & Fat Pointers

#### Why Microcontrollers Live in Hex

| Memory Boundary | Address in Hex | Address in Decimal |
| :--- | :--- | :--- |
| **Top of Memory** | `0xFFFF_FFFF` | `4,294,967,295` (4 GB limit) |
| **System Control (`NVIC`)** | `0xE000_E000` | `3,758,153,728` |
| **Peripherals (`AHB1` / `GPIOA`)** | `0x4002_0000` | `1,073,872,896` |
| **Peripherals (`APB1` / `USART2`)** | `0x4000_4400` | `1,073,759,232` |
| **Internal `SRAM` (RAM)** | `0x2000_0000` | `536,870,912` |
| **Flash Memory (ROM)** | `0x0800_0000` | `134,217,728` |
| **Bottom of Memory** | `0x0000_0000` | `0` |

**1 Hex Digit = 4 Copper Bus Wires:** A 32-bit ARM address bus has **32 physical copper traces**. Reading `0x4002_0000`, the first digit `4` (`0100`) immediately tells you trace #30 is at `3.3 V` and traces #31, #29, #28 are at `0 V`. Decimal (`1,073,872,896`) hides the wire states.

#### Silicon Memory Hardware: Internal SRAM vs. External PSRAM/SDRAM (Preview: Chapter 9)
* **Why "SRAM" Instead of Just "RAM"?**
  * **SRAM (Static RAM):** Uses 6-transistor flip-flops—very fast with no refresh cycles, but consumes large die area and **leaks static current** during sleep modes, keeping internal MCU SRAM small (KB to a few MB).
  * **DRAM (Dynamic RAM):** Uses 1 transistor + 1 capacitor per bit—much denser and cheaper per MB, but capacitors leak charge and require constant **refresh** cycles and a different silicon process from MCU logic/Flash.
* **External Memory Options (`SDRAM` & `PSRAM`):**
  * **SDRAM (Synchronous DRAM):** High capacity (tens–hundreds of MB), but requires 30–50+ parallel pins via an **FMC** (*Flexible Memory Controller*) plus active refresh management.
  * **PSRAM (Pseudo-SRAM):** Physically DRAM inside **with a built-in refresh controller**, so externally it behaves like SRAM over low-pin-count **SPI/QSPI/OSPI** (~2 MB–64 MB).
* **Serial Memory Interfaces (`QSPI` & `OSPI`):**
  * **QSPI (Quad SPI):** 4 bidirectional data lines (`IO0`–`IO3`, ~6 pins total) transferring **4 bits per clock** (4× standard SPI).
  * **OSPI (Octal SPI):** 8 bidirectional data lines (`IO0`–`IO7`, ~10–11 pins total + optional `DQS`) transferring **8 bits (1 byte) per clock** (or 2 bytes/cycle in DDR/DTR mode). Both typically support **XIP** (*eXecute In Place*) and memory-mapped mode.

| Term | Meaning | Key Idea |
| :--- | :--- | :--- |
| **RAM** | Random Access Memory | General term for volatile working memory |
| **SRAM** | Static RAM | Fast, no refresh, expensive/leaky; used *inside* MCUs |
| **SDRAM** | Synchronous DRAM | Dense external RAM; needs many FMC pins + refresh controller |
| **PSRAM** | Pseudo-SRAM | DRAM inside, self-refreshes like SRAM outside; few pins |
| **QSPI / OSPI** | Quad / Octal SPI | 4-bit (~6 pins) or 8-bit (~11 pins) serial interfaces for external Flash/PSRAM |

#### Anatomy of a Fat Pointer (`&[u8]`)
A C pointer (`uint8_t*`) is just a 32-bit address with **no length**, causing silent buffer over-reads. A Rust slice `&[u8]` is a **Fat Pointer** carrying both address and length:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                 ANATOMY OF A FAT POINTER IN CPU REGISTERS                   │
├─────────────────────────────────────────────────────────────────────────────┤
│   Register R0 (Pointer):  0x2000_0104 ──► Points to base address in SRAM    │
│   Register R1 (Length):   3           ──► Count of valid bytes              │
│                                                                             │
│   32-bit ARM size: 4 B (ptr) + 4 B (len) = 8 bytes total                    │
│   64-bit CPU size: 8 B (ptr) + 8 B (len) = 16 bytes total                   │
└─────────────────────────────────────────────────────────────────────────────┘
```

Passing `&[u8]` loads the pointer into `R0` and length into `R1`, enabling instant bounds checks with zero heap allocation.

### 4. Practical Robotics Case Study: Zero-Copy UART Telemetry Framing

A UART telemetry frame contains: **Preamble** (`0xAA`, `0x55`), **Packet ID** (`0x01` Motor Command / `0x02` Sensor Request), **Payload Length** ($N$), **Payload** ($N$ bytes), and **XOR Checksum** (1 byte).

```text
Offset:      0x00     0x01     0x02     0x03     0x04     0x05     0x06
Field:     [ 0xAA ] [ 0x55 ] [ 0x01 ] [ 0x02 ] [ 0x64 ] [ 0xC8 ] [ 0x50 ]
           └───────┬───────┘    │        │     └───────┬───────┘    │
                Header          ID      Len         Payload     Checksum
              (Preamble)               (2 bytes)  (Left/Right)
```

```rust
#![no_std]

/// Parses an incoming telemetry frame using zero-copy byte slicing.
/// Previews `^=` (§3.2) and `Result`/`match` (Chapters 4–5).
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

    // 5. Verify XOR checksum (detailed in §3.2)
    let mut calculated_checksum: u8 = 0;
    for &byte in &packet[0..4 + payload_len] {
        calculated_checksum ^= byte;
    }

    if calculated_checksum != packet[4 + payload_len] {
        return Err("Checksum mismatch");
    }

    Ok(payload_slice)
}

pub fn process_incoming_buffer() {
    let rx_buffer: [u8; 7] = [0xAA, 0x55, 0x01, 0x02, 0x64, 0xC8, 0x50];

    match parse_robot_telemetry(&rx_buffer) {
        Ok(motors) => {
            if let (Some(&left_speed), Some(&right_speed)) = (motors.first(), motors.get(1)) {
                let _left_speed  = left_speed;  // +100 RPM
                let _right_speed = right_speed; // +200 RPM
            }
        }
        Err(_err) => {
            // Drop corrupted packet and reset UART receiver
        }
    }
}
```

#### Code Walkthrough: Syntax & Design Details
1. **Why Two Length Checks (`< 5` and `< 4 + payload_len + 1`)?**
   * **Static minimum (`packet.len() < 5`):** Guarantees indices `0..4` (header + ID + length) and at least 1 CRC byte exist before reading `packet[0..2]` or `packet[3]`.
   * **Dynamic frame check (`packet.len() < 4 + payload_len + 1`):** `packet[3]` (cast `as usize` for indexing) claims how many payload bytes follow; if `payload_len` is `20`, a 7-byte buffer would panic on `&packet[4..24]` without this second guard.
2. **Why `&` in `&packet[0..2]` and `let payload_slice = &packet[4..4 + payload_len]`?**
   * Indexing a range yields an unsized `[u8]` (`!Sized`); prefixing `&` creates a sized `&[u8]` fat pointer (address + length) for `==` comparison and zero-copy return.
3. **The XOR (`^=`) Checksum Loop & `for &byte` (Preview: §3.2):**
   * `calculated_checksum ^= byte` computes longitudinal parity across `&packet[0..4 + payload_len]` (protecting header + ID + length + payload); `0xAA ^ 0x55 ^ 0x01 ^ 0x02 ^ 0x64 ^ 0xC8 == 0x50`.
   * Iterating `&[u8]` yields `&u8`; `&byte` destructures and copies the `u8` directly in the loop header.
   * *(XOR Checksum vs. Real CRC: XOR parity catches any single-bit flip, **but** misses swapped byte order (`0x64 ^ 0xC8 == 0xC8 ^ 0x64`) and paired bit errors in the same bit column—production flight links like MAVLink, CRSF, DShot, and CAN use polynomial **CRC-8 / CRC-16**.)*
4. **Error Handling Without Exceptions (`Result`, `Ok`, `Err`, `match` — Preview: Chapters 4–5):**
   * Instead of `try/catch` or `null`, fallible functions return `Result<T, E>` (`Ok(&[u8])` or `Err(&'static str)`). Notice `Ok(payload_slice)` omits `return` and `;` as a tail expression, and `match` forces you to handle both `Ok` and `Err` exhaustively.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Direct `buf[i]` indexing after assuming a fixed payload length, and using XOR parity for RF/telemetry links.
> * **Senior Production Standard:** Enforce **NASA Rule #5** with upfront length guards + `.get()` / `.first()` on slices, pass zero-copy `&[u8]` views instead of copying arrays, and use **CRC-8/CRC-16** (or hardware CAN CRC) instead of XOR parity for noisy RF/motor links.

### 5. Multi-Language Contrast Matrix: Literals, Raw Buffers & Slices

| Language | Literals & Byte Strings | Slice / Buffer Representation | Footprint & Bounds Safety |
| :--- | :--- | :--- | :--- |
| **C (Bare Metal)** | `0x`, `0b` (GCC/C23); `"CMD"` is `char*` | Raw pointer + separate size (`uint8_t *buf, size_t len`) | `8 B` (32-bit); ❌ **Silent UB** on out-of-bounds |
| **C++ (`std::span`)** | `0x`, `0b`, `'` separator | `std::span<const uint8_t>` | `8 B`; ⚠️ `operator[]` unchecked by default |
| **Java** | `0x`, `0b`, `_` separator | `ByteBuffer` / `byte[]` | `16+ B` heap header; throws runtime exception (GC/jitter) |
| **Python** | `0x`, `0b`, `_`; `b"CMD"` (`bytes`) | `memoryview` / `bytes` | `56+ B` PyObject header + GC; raises `IndexError` |
| **Rust (`#![no_std]`)** | **`0x`, `0b`, `0o`, `_`, `b'A'`, `b"CMD"` (`&'static [u8; N]`)** | **Fat Pointer `&[u8]` (`ptr` + `len`)** | **8 B (32-bit) / 16 B (64-bit); guaranteed bounds check, zero heap** |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

#### Trap 1: Out-of-Bounds Direct Indexing (`panic!`)
In flight controllers, a `panic!` halts the motor loop (`panic-halt` / `panic-probe`). Direct `[]` indexing on untrusted indices panics:
```rust
let buffer: &[u8] = &[0x10, 0x20];
let byte = buffer[5]; // ❌ RUNTIME PANIC!
```
* **NASA JPL Rule #5 Fix:** Use `.get()`, which returns `Option<&u8>`:
  ```rust
  match buffer.get(5) {
      Some(&byte) => { /* Process valid byte */ }
      None => { /* Gracefully handle missing data */ }
  }
  ```

#### Trap 2: Constant Literal Overflow (`overflowing_literals`)
Assigning `0x100` (`256`) to a `u8` fails at compile time because `256` needs 9 bits:
```rust
let bad_byte: u8 = 0x100;
```
```text
error: literal out of range for `u8`
 --> src/main.rs:2:24
  |
2 |     let bad_byte: u8 = 0x100;
  |                        ^^^^^
  = note: the literal `0x100` (decimal `256`) does not fit into the type `u8` and will become `0u8`
```
* **Fix:** Keep within `0x00`–`0xFF` or widen to `u16` (`0x100_u16`).

#### Trap 3: Returning a Slice of a Local Stack Buffer (`error[E0515]`)
```rust
fn get_sensor_packet(_rx: &[u8]) -> &[u8] {
    let local_data = [0xAA, 0x55, 0x01]; // Lives on stack
    &local_data[..] // ❌ COMPILATION FAILS!
}
```
```text
error[E0515]: cannot return value referencing local variable `local_data`
 --> src/main.rs:3:5
  |
3 |     &local_data[..]
  |     ^----------^^^^
  |     |`local_data` is borrowed here
  |     returns a value referencing data owned by the current function
```
*(Without an input slice parameter or explicit `<'a>`, `rustc` rejects it even earlier with `error[E0106]: missing lifetime specifier`.)*
* **Silicon Ground Truth:** When the function returns, `SP` (`R13`) unwinds, destroying `local_data`.
* **Fix:** Return an owned `[u8; 3]`, write into a caller's `&mut [u8]`, or return a `&'static [u8]` from Flash.

#### Trap 4: Confusing `&str` with `&[u8]`
`&str` must be valid **UTF-8**, whereas `&[u8]` holds raw bytes (`0`–`255`); bytes like `0xFF` or `0xFE` are invalid UTF-8:
```rust
let raw_uart_bytes: &[u8] = &[0xFF, 0xFE, 0x01];
// let text: &str = core::str::from_utf8(raw_uart_bytes).unwrap(); // 💥 PANIC!

let command_header: &[u8] = b"CMD"; // ✅ Keep hardware bytes as &[u8]
if &raw_uart_bytes[0..3] == command_header { /* ... */ }
```

### 7. Section 3.1 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **Why is `0x4002_0000` preferred over decimal `1,073,872,896` for hardware registers?**
   * *Answer:* Each hex digit maps 1-to-1 to 4 physical address bus wires (`0x4` = lines `31..28` are `0100`); decimal hides wire states.
2. **What are the two parts of a Fat Pointer `&[u8]` on a 32-bit MCU?**
   * *Answer:* A 32-bit pointer address in `R0` and a 32-bit length in `R1` (8 bytes total).
3. **Why does `&buffer[2..6]` copy zero bytes?**
   * *Answer:* It only constructs a new `(ptr + 2, len = 4)` fat pointer; the underlying SRAM/Flash bytes stay untouched.
4. **How does `PSRAM` differ from `SDRAM` and internal `SRAM`?**
   * *Answer:* Internal `SRAM` uses fast, leaky 6T flip-flops on-die; `SDRAM` is dense external DRAM requiring 30–50+ FMC pins and external refresh; `PSRAM` is external DRAM with an internal refresh controller exposed over low-pin `QSPI`/`OSPI`.

#### Tier B — Predict Compiler Output & Checksum Math
1. **What error does `rustc --edition 2024` emit for `let bad_byte: u8 = 0x100;`?**
   * *Answer:* `error: literal out of range for \`u8\`` (`#[deny(overflowing_literals)]`), noting `0x100` (`256`) does not fit in `u8`.
2. **Given `[0xAA, 0x55, 0x01, 0x02, 0x64, 0xC8]`, what is the XOR checksum, and why would `[0xAA, 0x55, 0x01, 0x02, 0xC8, 0x64]` still pass?**
   * *Answer:* `0x50`. Because XOR is commutative (`0x64 ^ 0xC8 == 0xC8 ^ 0x64`), swapped bytes yield the exact same checksum—requiring polynomial CRC in production.

#### Tier C — Spot the Hardware Bug in Production Code
```rust
pub fn read_motor_cmds(payload: &[u8]) -> (u8, u8) {
    (payload[0], payload[1]) // Called directly after `parse_robot_telemetry`!
}
```
* *Bug & Fix:* A valid telemetry frame with `payload_len == 0` (`[0xAA, 0x55, 0x01, 0x00, 0xFE]`) returns `Ok(&[])`, causing `payload[0]` to **panic**! Guard with `payload.get(0)` / `payload.get(1)` (or check `payload.len() >= 2`) and return `Option` or `Result`.

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 3.1 (`parse_robot_telemetry` & `crc8_ccitt`)** in [ch03_registers_and_framing_labs.rs](file:///home/dev/notes/rust/excercises/ch03_registers_and_framing_labs.rs), testing `0`-byte payloads, truncated frames, swapped bytes against CRC-8, and bad preambles.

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

### 1. The Physical Intuition: Stories of the 6 Silicon Tools

| Operator | Name | Everyday Intuition | Hardware Role |
| :---: | :--- | :--- | :--- |
| **`&`** | **Bitwise AND** | **Two-Key Bank Vault:** Opens (`1`) only if *both* keys turn (`1`) | **Filter / Stencil:** Isolate target bits and zero the rest |
| **`\|`** | **Bitwise OR** | **Emergency Exit Door:** Opens (`1`) if *either* push bar is pressed | **Activator / Combiner:** Turn bits ON without disturbing others |
| **`^`** | **Bitwise XOR** | **Staircase Two-Way Switch:** `1` only when inputs differ | **Toggle / Diff Detector:** Flip selected bits or compute checksums |
| **`!`** | **Bitwise NOT** | **Opposite Day:** Flips every `1` to `0` and `0` to `1` | **Mask Inverter:** Build clear masks (`!(1 << n)`) |
| **`<<`** | **Left Shift** | **Assembly Conveyor Belt:** Pushes bits $N$ slots left | Multiply by $2^N$ or position bit fields |
| **`>>`** | **Right Shift** | **Drop Chute Conveyor:** Pushes bits $N$ slots right | Divide by $2^N$ or extract high bytes/fields |

> [!WARNING] The C vs. Rust Syntax Trap!
> C, C++, Java, and Python use `~x` for bitwise NOT. **Rust uses `!x`** (for both `bool` and integers like `u8`/`u32`).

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

### 3. Silicon-Level Ground Truth: Inside the ALU & Logical vs. Arithmetic Right Shift

#### Inside the ALU (1-Cycle Parallel Logic Gates)
```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                 ALU (ARITHMETIC LOGIC UNIT) SILICON PIPELINE                │
├─────────────────────────────────────────────────────────────────────────────┤
│   Register R0: [ 1 1 0 0 1 0 1 0 ] ───┐                                     │
│                                       ├──► [ 8 Microscopic Parallel ] ────►  Register R2:
│   Register R1: [ 1 1 1 1 0 0 0 0 ] ───┘    [    AND Logic Gates     ]        [ 1 1 0 0 0 0 0 0 ]
│                                                                             │
│   Execution Time: Exactly 1 CPU Clock Cycle!                                │
│   At 168 MHz (STM32F4): 1 cycle = 1 / 168,000,000 = 5.95 nanoseconds!       │
└─────────────────────────────────────────────────────────────────────────────┘
```

* **Parallel Silicon Gates:** A 32-bit ARM Cortex-M has **32 physical logic gates side-by-side**. `ands r2, r0, r1` evaluates all 32 bits simultaneously in **1 clock cycle** ($5.95\text{ ns}$ at $168\text{ MHz}$).
* **Shifts as Fast Math:** `x << N` multiplies by $2^N$; `x >> N` divides by $2^N$ (`0b0011 << 1 = 6`, `<< 2 = 12`, `<< 3 = 24`).
  > [!TIP] Why Roboticists Love Shifts
  > Hardware division takes **2 to 12 clock cycles** (if the MCU even has a divider). A shift (`lsl` / `lsr`) takes **1 cycle**.

#### Logical vs. Arithmetic Right Shift
What enters on the left during `>>` depends on whether the type is **unsigned (`u8`, `u16`, `u32`)** or **signed (`i8`, `i16`, `i32`)**:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                 LOGICAL SHIFT VS. ARITHMETIC RIGHT SHIFT                    │
├─────────────────────────────────────────────────────────────────────────────┤
│  CASE 1: LOGICAL RIGHT SHIFT (Unsigned Types: `u8`, `u16`, `u32` -> `lsr`)  │
│  The CPU always injects ZEROES from the left:                               │
│  Initial `u8`:  [ 1 1 0 1 0 0 0 0 ] (208) ──► `>> 2` ──► [ 0 0 1 1 0 1 0 0 ] (52) │
│                                                            ▲ ▲ fresh 0s!    │
│                                                                             │
│  CASE 2: ARITHMETIC RIGHT SHIFT (Signed Types: `i8`, `i16`, `i32` -> `asr`) │
│  MSB is the SIGN BIT (1 = negative). The CPU REPLICATES the sign bit:       │
│  Initial `i8`:  [ 1 1 0 1 0 0 0 0 ] (-48) ──► `>> 2` ──► [ 1 1 1 1 0 1 0 0 ] (-12) │
│                                                            ▲ ▲ sign bit copied! │
└─────────────────────────────────────────────────────────────────────────────┘
```

> [!CAUTION] Hardware Driver Warning
> For register masks, raw packets, and I2C/SPI bytes, **ALWAYS use unsigned types (`u8`, `u16`, `u32`)**. Right-shifting a signed integer duplicates the sign bit `1` and corrupts bitmasks.

#### Sub-Byte Sign Extension (20-Bit / 24-Bit Signed Sensors) & Hardware Bit Intrinsics
* **Sign-Extending Sub-Byte Sensors:** Many precision sensors (e.g., 24-bit HX711 load cells, 20-bit BMP280 pressure) pack signed Two's Complement data into `u32` where Bit 23—not Bit 31—is the sign bit (`0x00FF_FFFE` reads `+16,777,214` instead of `-2`!). Shift left to push the sensor's sign bit up to Bit 31, cast to `i32`, then arithmetic-shift right (`asr`) to smear the sign bit across the unused upper bits:
  ```rust
  let raw_24bit: u32 = 0x00FF_FFFE;                     // 24-bit Two's Complement -2
  let signed_val: i32 = ((raw_24bit << 8) as i32) >> 8; // -2_i32 (0xFFFF_FFFE)!
  ```
* **Fast Silicon Intrinsics in `core`:** `flags.trailing_zeros()` finds the lowest pending interrupt bit in 1 cycle (`RBIT`+`CLZ`), and `byte.reverse_bits()` flips bit order (`MSB↔LSB`) for LSB-first serial buses.

### 4. Practical Robotics Case Study: Combining Two 8-Bit Sensor Bytes into 16 Bits

16-bit sensors (MPU-6050 IMU, VL53L0X LiDAR, magnetic encoders) transmit over 8-bit I2C/SPI buses as a **High Byte (`msb`, bits 15..8)** and **Low Byte (`lsb`, bits 7..0)**:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                 ASSEMBLING A 16-BIT SENSOR VALUE FROM TWO BYTES             │
├─────────────────────────────────────────────────────────────────────────────┤
│   Step 1: Read 8-bit Bytes:     msb = [ 0x3F ] (0b0011_1111)                │
│                                 lsb = [ 0x9A ] (0b1001_1010)                │
│   Step 2: Widen `msb as u16`:   0b0000_0000_0011_1111                       │
│   Step 3: Shift Left `<< 8`:    0b0011_1111_0000_0000                       │
│   Step 4: OR (`|`) with `lsb`:  0b0011_1111_0000_0000 | 0b0000_0000_1001_1010│
│   Final 16-Bit Reading:         0b0011_1111_1001_1010  (Hex: 0x3F9A)        │
└─────────────────────────────────────────────────────────────────────────────┘
```

```rust
#![no_std]

#[inline(always)]
pub fn combine_sensor_bytes(msb: u8, lsb: u8) -> u16 {
    let high_part = (msb as u16) << 8; // Widen first so << 8 doesn't overflow u8
    let low_part  = lsb as u16;
    high_part | low_part
}

/// Decodes Two's Complement negative/positive accelerometer readings.
pub fn parse_accelerometer_axis(msb: u8, lsb: u8) -> i16 {
    combine_sensor_bytes(msb, lsb) as i16 // Zero-cost bit reinterpretation
}

pub fn read_lidar_mm() -> u16 {
    combine_sensor_bytes(0x1A, 0xF4) // 0x1AF4 = 6,900 mm
}
```

#### Code Walkthrough: MSB/LSB Assembly & Sign Reinterpretation
1. **Why `(msb as u16) << 8` Widens First:** Shifting a `u8` by `8` overflows its 8-bit container (`Trap 3` below). Casting `msb as u16` creates 8 empty high bits so `<< 8` slides `msb` cleanly into bits `15..=8`.
2. **Combining with `|`:** Because `high_part`'s lower 8 bits are `0` and `low_part`'s upper 8 bits are `0`, `high_part | low_part` stitches both halves together in 1 cycle. *(In **§3.4**, you'll see Rust's built-in shortcut `u16::from_be_bytes([msb, lsb])`.)*
3. **What `as i16` Actually Does (Zero-Cost Bit Reinterpretation):**
   * **At the CPU / bit level:** **Nothing**—emits zero instructions and leaves all 16 bits identical, satisfying Rust's type system to return `i16`.
   * **At the value level:** Bit 15 = `0` (`0x0000`–`0x7FFF`) keeps the same positive value (`0x1AF4` = `6,900`); Bit 15 = `1` (`0x8000`–`0xFFFF`) is interpreted in **Two's Complement** as negative (`value - 65536`, e.g., `0xFF9C` = `65,436` in `u16` = **`-100`** in `i16`).

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Using `i32` for bitmasks, unguarded `1_u32 << n` on runtime shift counts, and manual bit-scan loops to find active IRQ flags.
> * **Senior Production Standard:** Always use unsigned types (`u8`/`u16`/`u32`) for bit-ops, guard dynamic shifts with `.checked_shl(n)` / `.wrapping_shl(n)`, use `((raw << 8) as i32) >> 8` for 24-bit sign extension, and use 1-cycle `core` intrinsics (`.trailing_zeros()`, `.reverse_bits()`).

### 5. Multi-Language Contrast Matrix: Bitwise Operations

| Feature | Rust (`#![no_std]`) | C (Bare Metal) | Java | Python |
| :--- | :--- | :--- | :--- | :--- |
| **Bitwise NOT** | **`!val`** | `~val` | `~val` | `~val` |
| **Shift Overflow ($\ge$ width)** | ✅ **Caught!** Panics in debug; masks in release | ❌ **Undefined Behavior** | ⚠️ Silent masking (`& 31` / `& 63`) | ⚠️ Auto-expands on heap |
| **Logical Right Shift on Signed** | Explicit cast (`x as u32 >> n`) | Manual cast `((uint32_t)x) >> n` | Dedicated `>>>` | ❌ Complex masking needed |
| **Type Strictness** | 🛡️ **Absolute:** Cannot mix `u8` and `u16` silently | ⚠️ Weak (promotes `uint8_t` to signed `int`) | ⚠️ Promotes `byte` to `int` | ⚠️ Dynamic (no fixed register widths) |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

#### Trap 1: Invalid Unary Operator `~`
```rust
let mask: u8 = 0b0000_1111;
let inverted = ~mask; // ❌ COMPILATION FAILS!
```
```text
error: `~` cannot be used as a unary operator
 --> src/main.rs:3:20
  |
3 |     let inverted = ~mask;
  |                    ^
help: use `!` to perform bitwise not
```
* **Fix:** Always use `!mask`.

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
let broken = byte << 8; // ❌ error: attempt to shift left by `8_i32`, which would overflow
```
* **Fix:** Widen before shifting: `(byte as u16) << 8`. When a shift amount `n` comes from a variable at runtime (`1_u32 << n`), `n >= 32` panics in debug and silently masks (`n & 31`) in `--release`—use **`1_u32.checked_shl(n)`** (`Option<u32>`) or **`.wrapping_shl(n)`** for untrusted inputs. (In C, shifting $\ge \text{width}$ is Undefined Behavior.)

#### Trap 4: Boolean `&&` vs. Bitwise `&` (`error[E0308]`)
`&&`, `||`, and `if` strictly require `bool` (`true`/`false`), never integers:
```rust
let status: u8 = 0b0000_0010;
if status && 0b0000_0010 { } // ❌ error[E0308]: expected `bool`, found `u8`
```
```text
error[E0308]: mismatched types
 --> src/main.rs:2:8
  |
2 |     if status && 0b0000_0010 { }
  |        ^^^^^^ expected `bool`, found `u8`
```
* **Fix:** Mask with `&` and compare explicitly against zero: `if (status & 0b0000_0010) != 0 { /* ... */ }`.

### 7. Section 3.2 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **Why does Rust use `!x` instead of `~x` for bitwise NOT?**
   * *Answer:* Rust unified logical and bitwise negation into `!`, removing `~` from the grammar.
2. **What is the silicon difference between right-shifting a `u8` vs. an `i8`?**
   * *Answer:* `u8` uses Logical Shift Right (`lsr`, injects `0`s); `i8` uses Arithmetic Shift Right (`asr`, replicates the sign bit).
3. **What is `(0x0F as u16) << 8 | 0xAA`?**
   * *Answer:* `0x0FAA` (`0b0000_1111_1010_1010`).
4. **How do you sign-extend a 24-bit Two's Complement sensor reading held in the low 24 bits of a `u32`?**
   * *Answer:* `((raw_24bit << 8) as i32) >> 8`—pushes Bit 23 into Bit 31 (the `i32` sign bit), then arithmetic-shifts right to smear the sign bit across bits `31..=24`.

#### Tier B — Predict Compiler Output & Bit Patterns
1. **What is the result of `1 << 2 + 1` in Rust, and why?**
   * *Answer:* `8`—because `+` binds tighter than `<<`, evaluating `1 << (2 + 1)`.
2. **What does `rustc` emit for `let b: u8 = 1; let x = b << 8;`, and what happens at runtime for `1_u32 << n` when `n = 32`?**
   * *Answer:* Compile error `attempt to shift left by 8_i32, which would overflow` (`#[deny(arithmetic_overflow)]`); dynamic `1_u32 << 32` panics in debug and silently masks `32 & 31 = 0` (`1_u32 << 0 = 1`) in `--release` unless `.checked_shl(n)` is used.

#### Tier C — Spot the Hardware Bug in Production Code
```rust
pub fn decode_hx711_24bit(b2: u8, b1: u8, b0: u8) -> i32 {
    (((b2 as u32) << 16) | ((b1 as u32) << 8) | (b0 as u32)) as i32
}
```
* *Bug & Fix:* Negative 24-bit readings (e.g., `0xFF_FF_FE` = `-2`) keep bits `31..=24` as `0`, returning `+16_777_214` instead of `-2`! Fix: `let raw = ((b2 as u32) << 16) | ((b1 as u32) << 8) | (b0 as u32); ((raw << 8) as i32) >> 8`.

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 3.2 (`sign_extend_24bit`, `lowest_pending_irq`, & `safe_shift_mask`)** in [ch03_registers_and_framing_labs.rs](file:///home/dev/notes/rust/excercises/ch03_registers_and_framing_labs.rs), testing `0x00FF_FFFE` (`-2`), `0x0080_0000` (`-8_388_608`), and `n >= 32` shifts.

---

## 3.3 Register Bitmasking: Setting, Clearing, and Toggling Individual Bits

In `§3.1` and `§3.2`, we saw memory-mapped addresses like `0x4002_0000 (GPIOA)` and `0x4000_4400 (USART2)` alongside the six bitwise operators. Before writing bitmasks, let's connect those register bits to the **physical metal pins** outside the microcontroller—then manipulate them surgically.

### 1. The Physical Intuition: Hardware Pins & The 32-Switch Breaker Panel

#### Hardware Context: GPIO, Pin Multiplexing, PWM, UART, I2C & SPI (Preview: Unit 4, Chapters 15–19)
A **GPIO (General-Purpose Input/Output)** pin is a programmable physical pin with **no single fixed job**—your software picks its electrical role by writing bits to memory-mapped registers:
* **Normal Mechanical Switch:** Manually connects two wires; cannot be controlled by software or sense voltage.
* **Fixed-Function Pin:** `VCC` (power), `GND` (ground), `RESET`, or `XTAL` (crystal) have one permanent electrical role.
* **GPIO Pin:** Reconfigurable on the fly into **Digital Output** or **Digital Input**:
  1. **Digital Output:** **Push-Pull** actively drives `VCC` (`3.3 V` = `1`) or `GND` (`0 V` = `0`) for LEDs and logic signals; **Open-Drain** only pulls to `GND` or floats (preventing shorts when devices share a wire like I2C).
  2. **Digital Input:** Reads `HIGH` or `LOW`, using optional internal **Pull-Up** (weakly tied to `3.3 V`) or **Pull-Down** (weakly tied to `0 V`) resistors so an open button doesn't float and read noise.

**Why PWM, UART, I2C, and SPI Share GPIO Pins (Pin Multiplexing):** An MCU may have only 32–48 physical pins yet contain dozens of internal peripherals. It solves this with an internal **Multiplexer (MUX)** controlled by an **Alternate Function (`AF`)** register—explaining why datasheets label one pin `PA9 (GPIO / UART1_TX / TIM1_CH2)`:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                  PIN MULTIPLEXING (INSIDE THE MICROCONTROLLER)              │
├─────────────────────────────────────────────────────────────────────────────┤
│   Internal Peripherals             MUX (Software-Controlled)   Physical Pin │
│   ────────────────────             ─────────────────────────   ──────────── │
│   GPIO Controller  ──────────────► │\                                       │
│   UART1_TX         ──────────────► │ \────────────────────────►  Pin PA9    │
│   TIM1_CH2 (PWM)   ──────────────► │ /                                      │
│   Other Alt Func   ──────────────► │/                                       │
│   Writing to the Alternate Function / MODER register flips the MUX!         │
└─────────────────────────────────────────────────────────────────────────────┘
```

* **UART:** 2-wire (`TX`↔`RX` + `GND`), **asynchronous** (no clock wire; agrees on **baud rate** like `115200`). Writing a byte (e.g., `b'A'`) to a data register lets hardware automatically frame Start + 8 Data + Stop bits without CPU toggling.
* **PWM (Pulse Width Modulation):** Creates an analog-like average voltage (`25%` dim ~`0.8 V`, `50%` half ~`1.65 V`, `75%` bright ~`2.5 V`) by switching a pin `HIGH`/`LOW` via hardware **Timers** in the background (LED dimming, DC motors, `1 ms–2 ms` RC servos).
* **I2C:** 2-wire (`SDA` bidirectional **Open-Drain** + pull-ups, `SCL` clock), multi-device bus (`100 kHz` / `400 kHz`) where every sensor has a 7-bit address (`0x3C` OLED, `0x68` MPU-6050).
* **SPI:** 4-wire (`MOSI`, `MISO`, `SCLK`, plus 1 `CS`/`SS` per device), **high-speed (`10–80 MHz`) full-duplex** bus for SD cards, TFT displays, and Flash.
* **CAN / CAN-FD:** Differential 2-wire (`CANH`, `CANL`) bus immune to high-current brushless motor EMI, with built-in hardware arbitration and CRC—standard for **DroneCAN ESCs**, flight avionics, and rovers (`CAN 2.0B` up to `1 Mbps`; `CAN-FD` up to `5–8 Mbps`).

| Peripheral | Purpose | Wires | Clock Wire? | Typical Use Cases |
| :--- | :--- | :--- | :--- | :--- |
| **GPIO** | Basic `HIGH`/`LOW` control & sensing | `1` per pin | No | Buttons, LEDs, relays |
| **PWM** | Rapid pulsing for analog-like control | `1` per channel | Internal timer | LED dimming, DC motors, servos |
| **UART** | Point-to-point byte streaming | `2` (`TX`, `RX`) | No (baud rate) | Debug console, GPS, Bluetooth |
| **I2C** | Multi-device addressable sensor bus | `2` (`SDA`, `SCL`) | Yes (`SCL`) | IMUs, temp sensors, small OLEDs |
| **SPI** | High-speed full-duplex bus | `4+` (`MOSI`, `MISO`, `SCLK`, `CS`) | Yes (`SCLK`) | SD cards, TFT displays, flash chips |
| **CAN / CAN-FD** | Noise-immune multi-node fieldbus | `2` diff (`CANH`, `CANL`) | No (bit timing) | DroneCAN ESCs, motor controllers, rovers |

#### The Shared 32-Switch Breaker Panel (`GPIOA_ODR`)
Because 16 or 32 pins share **one 32-bit hardware register** (like STM32's **`GPIOA_ODR`** — *Port A Output Data Register*, where bits `0..=15` map 1-to-1 to `PA0`–`PA15` and `16..=31` are reserved), writing directly with `=` (`gpioa_odr = 0b0010_0000;`) is catastrophic—it turns `PA5` ON while silently turning `PA0..PA4` and `PA6..PA15` (motors, `SPI` CS lines) OFF!

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│             SHARED 32-BIT HARDWARE REGISTER (e.g., GPIOA_ODR)               │
├─────────────────────────────────────────────────────────────────────────────┤
│  Bit:   31 ... 10    9        8        7     6    5      4    3   2   1   0 │
│  Role:  [Unused]  [PWM_CS] [GPS_EN] [BUZZ]  [-] [LED]   [-]  [-] [-] [-] [ARM]
│  State:  0 ...  0    1        1        0     0    0      0    0   0   0   1 │
│                                                   ▲                         │
│                     We want ONLY Bit 5 (LED) ON, leaving Bit 9 & Bit 0 safe!│
└─────────────────────────────────────────────────────────────────────────────┘
```

A **Bitmask** is a 32-bit stencil (`1` = target bit, `0` = ignore). Every register operation reduces to five canonical recipes:

| Operation | Formula | Effect on Target Bit(s) | Effect on All Other Bits |
| :--- | :--- | :--- | :--- |
| **Set Bit `n` (`1`)** | `reg \|= 1 << n;` | Forced to **`1`** | **Unchanged** (`x \| 0 = x`) |
| **Clear Bit `n` (`0`)** | `reg &= !(1 << n);` | Forced to **`0`** | **Unchanged** (`x & 1 = x`) |
| **Toggle Bit `n` (`0 ↔ 1`)** | `reg ^= 1 << n;` | Flipped (**`0→1`**, **`1→0`**) | **Unchanged** (`x ^ 0 = x`) |
| **Test Bit `n` (`bool`)** | `(reg & (1 << n)) != 0` | Returns `true` if `1`, `false` if `0` | Masked out to `0` |
| **Modify Multi-Bit Field** | `reg = (reg & !(MASK << shift)) \| ((val & MASK) << shift);` | Cleared first, then set to `val` | **Unchanged** |

#### Why Each Recipe Works at the Gate Level
1. **Setting (`|= (1 << n)`):** `1 << 5` puts `1` at Bit 5 and `0`s elsewhere; `bit | 0 == bit`, so other pins survive intact.
2. **Clearing (`&= !(1 << n)`):** `!` flips Bit 5 to `0` and all 31 other bits to `1`; `bit & 1 == bit`, wiping only Bit 5.
3. **Toggling (`^= (1 << n)`):** `bit ^ 0 == bit` and `bit ^ 1 == !bit`—perfect for heartbeat LEDs without a `led_on: bool` variable.
4. **Modifying Multi-Bit Fields (Clear-Then-Set):** Registers like `GPIOA_MODER` pack **2 bits per pin** (`00` Input, `01` Output, `10` Alternate Function, `11` Analog). Since `|` cannot turn `1`s into `0`s, you must erase first:
   ```rust
   reg = (reg & !(MASK << shift)) | ((val & MASK) << shift);
   //    └────── Part A: Erase ────┘   └─── Part B: Write ───┘
   ```
   Suppose `reg = 0b1010_1101` and we change **bits `3..=2`** (`MASK = 0b11`, `shift = 2`) from `11` to `val = 0b10`:
   * **Part A — Erase:** `!(0b11 << 2)` = `0b1111_0011`; `reg & 0b1111_0011` = `0b1010_0001`.
   * **Part B — Clamp & Slide:** `(val & MASK)` clamps out-of-range bits; `<< 2` gives `0b0000_1000`.
   * **Combine (`|`):** `0b1010_0001 | 0b0000_1000` = **`0b1010_1001`** (`11 → 10` safely).

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│        MODIFYING A 2-BIT FIELD SAFELY (e.g., PA9: Output 01 -> AF 10)       │
├─────────────────────────────────────────────────────────────────────────────┤
│  Initial MODER Bits [19:18]:   ... [ 0 1 ] ...   (Output = 01)              │
│  ❌ WRONG (OR without Clear):  01 | 10 ──────►  ... [ 1 1 ] ... (Analog!)   │
│  ✅ RIGHT Step 1 (Clear):      01 & 00 ──────►  ... [ 0 0 ] ... (Zeroed)    │
│  ✅ RIGHT Step 2 (OR value):   00 | 10 ──────►  ... [ 1 0 ] ... (Alt Func!) │
└─────────────────────────────────────────────────────────────────────────────┘
```

### 2. Preemptive Syntax Training: Mask Building & Rust Bitmask Idioms

Define named `const` masks once at compile time (zero RAM, inlined into CPU instructions):

```rust
// 1. Explicit unsigned single-bit masks with `_u32` (never unsuffixed `1`, which defaults to `i32`!)
const LED_PIN_MASK: u32    = 1_u32 << 5; // Bit 5: 0x0000_0020
const BUZZER_PIN_MASK: u32 = 1_u32 << 7; // Bit 7: 0x0000_0080

let mut gpioa_odr: u32 = 0x0000_0201; // Bit 9 (PWM_CS) & Bit 0 (ARM) HIGH

gpioa_odr |= LED_PIN_MASK;            // SET Bit 5    -> 0x0000_0221
gpioa_odr &= !LED_PIN_MASK;           // CLEAR Bit 5  -> 0x0000_0201 (`!`, NOT `~`)
gpioa_odr ^= BUZZER_PIN_MASK;         // TOGGLE Bit 7 -> 0x0000_0281

let pwm_cs_high: bool = (gpioa_odr & (1_u32 << 9)) != 0; // TEST Bit 9 -> true

// Combine masks with `|` to set or clear multiple pins simultaneously:
const TELEM_PINS_MASK: u32 = LED_PIN_MASK | BUZZER_PIN_MASK;
gpioa_odr |= TELEM_PINS_MASK;
gpioa_odr &= !TELEM_PINS_MASK;
```

#### Extracting and Writing Multi-Bit Fields
```rust
const MODE_MASK: u32 = 0b11; // 2-bit width mask
let pin_shift: u32 = 9 * 2;  // PA9 owns bits [19:18]

// READ 2-bit field at bits [19:18]: shift down first, then mask
let current_mode: u32 = (moder >> pin_shift) & MODE_MASK;

// WRITE 2-bit field (0b10 = Alternate Function): clamp value with `& MODE_MASK` so it can't spill into PA10!
let new_mode: u32 = 0b10;
moder = (moder & !(MODE_MASK << pin_shift)) | ((new_mode & MODE_MASK) << pin_shift);
```

### 3. Silicon-Level Ground Truth: Read-Modify-Write (RMW), Interrupt Races & Atomic `BSRR` / `W1C`

Writing `gpioa_odr |= (1_u32 << 5);` cannot flip one bit inside peripheral silicon directly—the CPU runs a **3-step Read-Modify-Write (RMW)** sequence across the bus:
1. **READ (`LDR r0, [r1]`):** Fetches all 32 bits of `ODR` into `R0`.
2. **MODIFY (`ORR r0, #32`):** Turns ON Bit 5 in `R0`.
3. **WRITE (`STR r0, [r1]`):** Writes all 32 bits back to `ODR`.

#### The Interrupt Race Condition Hazard (Preview: Chapter 14)
An **Interrupt Service Routine (ISR)** can preempt between Step 1 (`LDR`) and Step 3 (`STR`):
```text
Time ──►
Main Loop:  [1. LDR ODR -> 0x0000] ──► [2. ORR Bit 5] ──────────────────► [3. STR 0x0020]
                                            │                                  ▲
                   ⚡ Hardware Interrupt!   │                                  │
ISR:                                        └─► [LDR -> ORR Bit 0 -> STR 0x0001]│
Result in Silicon:  Bit 0 (Motor Arm / CS) is SILENTLY ERASED by Main Loop! ◄──┘
```

#### Hardware Solutions: Atomic `BSRR` (`SET`/`CLR`) & `W1C` Status Registers
* **Atomic Bit Set/Reset (`STM32 GPIOx_BSRR` / `RP2040` `SET` & `CLR`):** Write-only action registers where **`1` acts and `0` is ignored**:
  * **Bits `0..=15`:** Writing `1` sets `PAn` **HIGH (`3.3 V`)**.
  * **Bits `16..=31`:** Writing `1` at `pin + 16` resets `PAn` **LOW (`0 V`)**.
  Writing `gpioa_bsrr = 1_u32 << 5;` compiles to a **single atomic `STR` instruction**—zero `LDR` read, zero interrupt race!
* **Write-1-to-Clear (`W1C`) Status & Interrupt Registers:** Reading returns `1` for pending flags; **writing `1` clears that flag** while **writing `0` leaves it untouched**.

### 4. Practical Robotics Case Study: Configuring Drone PWM (`PA9`), Arming LED (`PA5`) & Fault Flags

Pure `#![no_std]`, `#![forbid(unsafe_code)]`, zero-panic Rust modeling an STM32 `GPIOA` setup (`PA5` Output `0b01`, `PA9` Alternate Function `0b10` for `TIM1_CH2`, atomic `BSRR`, and fault-flag inspection):

```rust
#![no_std]
#![forbid(unsafe_code)]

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

    // 1. Reset PA9 to Input (0b00), then set PA5 Output (0b01) & PA9 Alt Func (0b10)
    set_pin_mode(&mut gpioa_moder, MOTOR_PIN, MODE_INPUT);
    set_pin_mode(&mut gpioa_moder, LED_PIN, MODE_OUTPUT);
    set_pin_mode(&mut gpioa_moder, MOTOR_PIN, MODE_ALT_FUNC);

    // 2. Build atomic BSRR value to pull PA5 HIGH
    let bsrr_write = bsrr_mask(LED_PIN, true);

    // 3. Inspect motor status flags
    let ok = is_safe_to_arm(FLAG_MOTOR_ARMED);

    (gpioa_moder, bsrr_write, ok)
}
```

#### Code Walkthrough: Hardware Registers & Rust Syntax
1. **`GPIOA_MODER`:** 16 pins (`PA0`–`PA15`) × 2 bits each = 32 bits (`shift = pin * 2` places `PA5` at bits `11:10`, `PA9` at bits `19:18`).
2. **Why `&mut u32` and `*moder_reg`?** `moder_reg: &mut u32` borrows exclusive edit permission; `*moder_reg` dereferences to overwrite the caller's `u32`.
3. **`bsrr_mask`:** Places `1` in bits `0..=15` to set HIGH or `16..=31` to reset LOW, ignoring all `0` bits.
4. **`is_safe_to_arm`:** Tests `FLAG_MOTOR_ARMED` (bit `0`) and `FLAG_OVER_TEMP` (bit `7`) with `!= 0`.

> [!NOTE] From `&mut u32` Now to Real Hardware Registers Later (Chapters 10–11)
> All bitmasking logic here is **100% pure Safe Rust** (`#![forbid(unsafe_code)]`) testable on your laptop. In **Chapters 10–11**, `PAC` crates (`svd2rust`) wrap raw hardware addresses into safe `.modify(|r, w| ...)` closures compiling to these exact bitmask instructions.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Using `odr |= mask` / `odr &= !mask` in main-thread code while ISRs also toggle pins, and using `&= !flag` to clear interrupt status bits.
> * **Senior Production Standard:** Use **atomic `BSRR`** (`SET`/`CLR`) single-`STR` writes for pin toggling whenever ISRs share a GPIO port; always clear multi-bit fields (`MODER`, `AF`) before `|`-ing; and write **`1_u32 << bit`** directly (never `&= !mask`) on `W1C` status registers.

### 5. Multi-Language Contrast Matrix: Register Bitmasking

| Feature | Rust (`#![no_std]`) | C (Bare Metal) | Java | Python |
| :--- | :--- | :--- | :--- | :--- |
| **Clear Bit `n`** | `reg &= !(1_u32 << n)` | `reg &= ~(1U << n)` | `reg &= ~(1 << n)` | `reg &= ~(1 << n)` (infinite width!) |
| **Bit 31 Mask (`1 << 31`)** | ✅ **Safe:** `1_u32 << 31` is unsigned | ❌ **UB:** `1 << 31` shifts into signed `int` (must use `1U << 31`) | ⚠️ Signed `Integer.MIN_VALUE` | ⚠️ `~0xFF == -256` (infinite sign bits!) |
| **Testing Bit in `if`** | `if (reg & mask) != 0` (enforced `bool`) | `if (reg & mask)` (non-zero is truthy) | `if ((reg & mask) != 0)` | `if reg & mask:` |
| **Register Abstractions** | Zero-cost `PAC` closures & `bitflags` | `#define` macros / non-portable bitfields | No bare-metal MMIO | `ctypes` / slow wrappers |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

#### Trap 1: Skipping the Clear Step on Multi-Bit Fields
If a 2-bit field holds `0b01` (Output) and you run `moder |= 0b10 << shift` without clearing first, `0b01 | 0b10 = 0b11` (Analog mode)—silently disabling the pin. Always clear first: `(reg & !(MASK << shift)) | ((val & MASK) << shift)`.

#### Trap 2: Using RMW Clear (`&= !flag`) on a `W1C` Status Register
Suppose an interrupt status register `SR` reads `0b0010_0001` (`Bit 0` UART RX Ready, `Bit 5` Timer Overflow) and uses **Write-1-to-Clear**:
```rust
// ❌ BUG ON W1C REGISTERS:
// !(1_u32 << 5) = 0b1111_..._1101_1111, so `sr & !(1_u32 << 5)` yields `0b0000_0001`!
// Writing that back sends `1` to Bit 0 (ACCIDENTALLY CLEARING UART RX!)
// and `0` to Bit 5 (FAILING TO CLEAR Bit 5)!
```
* **Fix:** On `W1C` registers, write **only** the bit you want to clear: `sr = 1_u32 << 5;`.

#### Trap 3: Unsigned vs. Signed Mask Mismatch (`error[E0308]` / `error[E0277]`)
Forgetting `_u32` on an independent mask variable causes Rust to infer `i32`, which cannot combine with a `u32` hardware register:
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
```
* **Fix:** Always suffix mask constants with the exact register width: `const FLAG: u32 = 1_u32 << 5;`.

#### Trap 4: Treating a Masked Integer as a Boolean (`error[E0308]`)
Unlike C's `if (reg & (1 << 5))`, Rust strictly rejects `u32` in `if` conditions (just like `§3.2` Trap 4). Always write `if (reg & (1_u32 << 5)) != 0 { /* ... */ }`.

### 7. Section 3.3 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **Why can one physical pin (`PA9`) carry `GPIO`, `UART1_TX`, and `TIM1_CH2` labels, and why does I2C need Open-Drain + pull-ups?**
   * *Answer:* An internal multiplexer (`MUX`) switches `PA9` between GPIO and Alternate Function peripherals; I2C shares a bidirectional `SDA` wire across devices, so Open-Drain prevents `VCC`-to-`GND` short circuits.
2. **A 2-bit `MODER` field (`PA4`, bits `[9:8]`) holds `0b01`. What happens if you run `moder |= 0b10 << 8;` without clearing first?**
   * *Answer:* `0b01 | 0b10` evaluates to `0b11` (Analog mode) instead of `0b10` (Alternate Function). Clear first: `moder = (moder & !(0b11_u32 << 8)) | (0b10_u32 << 8);`.
3. **Why do STM32 `BSRR` registers prevent RMW interrupt races, and why must `W1C` registers never use `&= !mask`?**
   * *Answer:* `BSRR` executes a single atomic `STR` write (`1` acts, `0` ignored) with no prior `LDR` read; on `W1C` registers, `&= !mask` writes `1`s to *every other* active flag, wiping out unrelated pending interrupts.

#### Tier B — Predict Compiler Output & Register State
1. **Starting from `gpioa_moder = 0xA800_0000`, what exact hex value does `configure_flight_pins()` return after setting `PA5` to `0b01` and `PA9` to `0b10`?**
   * *Answer:* `PA5` sets bit `10` (`0x0400`); `PA9` sets bit `19` (`0x0008_0000`) -> `0xA808_0400`.
2. **What two error codes does `rustc` emit for `let mut reg: u32 = 0; let flag: i32 = 1 << 5; reg |= flag;`?**
   * *Answer:* `error[E0308]: mismatched types` (`expected u32, found i32`) and `error[E0277]: no implementation for u32 |= i32`.

#### Tier C — Spot the Hardware Bug in Production Code
```rust
// Inside TIM2 ISR clearing Flag 5 on a W1C Status Register (currently 0b0010_0001):
pub fn clear_timer_irq(sr: &mut u32) {
    *sr &= !(1_u32 << 5); // Clears Bit 5... right?
}
```
* *Bug & Fix:* `*sr &= !(1_u32 << 5)` writes `0b0000_0001` back to `SR`: in `W1C` silicon, writing `0` to Bit 5 leaves it stuck pending (infinite re-entering ISR!), while writing `1` to Bit 0 **erases** the unrelated UART RX pending interrupt! Fix: `*sr = 1_u32 << 5;` (write ONLY the bit to clear).

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 3.3 (`set_pin_mode`, `bsrr_mask`, & `w1c_clear_flag`)** in [ch03_registers_and_framing_labs.rs](file:///home/dev/notes/rust/excercises/ch03_registers_and_framing_labs.rs), verifying SWD pin preservation (`0xA800_0000`), `pin > 15` bounds guards, and `W1C` behavior.

---

## 3.4 Endianness: Little-Endian vs. Big-Endian Conversions (`to_le_bytes`, `from_be_bytes`)

In `§3.2`, we assembled a 16-bit sensor reading manually: `(msb as u16) << 8 | (lsb as u16)`. In real robotics systems, a drone talks to multiple chips that **disagree on which byte comes first**—turning `1 mm/s` (`0x0001`) into `256 mm/s` (`0x0100`) if swapped silently!

### 1. The Physical Intuition: Big-Endian vs. Little-Endian in SRAM Mailboxes

Every SRAM address holds **1 byte (8 bits)** (`Chapter 2`). Storing `0x1234_5678` takes **4 consecutive byte mailboxes** (`0x2000_0000`–`0x2000_0003`):
* **`0x12`** = **MSB (Most Significant Byte)** — the "big end" (worth $0x12 \times 16^6$, like thousands in `1,234`).
* **`0x78`** = **LSB (Least Significant Byte)** — the "little end" (like ones in `1,234`).

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│        STORING `0x1234_5678` IN 4 CONSECUTIVE SRAM BYTES (OR ON UART)       │
├─────────────────────────────────────────────────────────────────────────────┤
│  1. BIG-ENDIAN ("Big End First" — MSB at Lowest Address / Sent First)       │
│     Address:   0x2000_0000   0x2000_0001   0x2000_0002   0x2000_0003        │
│     Byte:       [ 0x12 ]      [ 0x34 ]      [ 0x56 ]      [ 0x78 ]          │
│                   ▲ MSB                                     ▲ LSB           │
│                                                                             │
│  2. LITTLE-ENDIAN ("Little End First" — LSB at Lowest Address / Sent First) │
│     Address:   0x2000_0000   0x2000_0001   0x2000_0002   0x2000_0003        │
│     Byte:       [ 0x78 ]      [ 0x56 ]      [ 0x34 ]      [ 0x12 ]          │
│                   ▲ LSB                                     ▲ MSB           │
└─────────────────────────────────────────────────────────────────────────────┘
```

> [!IMPORTANT] Endianness Swaps **Bytes**, Not Bits Inside a Byte!
> Inside a single byte like `0x12` (`0b0001_0010`), the 8 bits keep their normal order. Endianness only changes the order of **whole bytes** when multi-byte values (`u16`, `u32`, `f32`, `u64`) span SRAM addresses or serial wires.

#### Where Each Byte Order Appears in Robotics

| System / Protocol | Byte Order | Common Robotics Examples |
| :--- | :--- | :--- |
| **ARM Cortex-M / RISC-V / x86 CPUs** | **Little-Endian** | STM32F4/H7, RP2040/RP2350, ESP32-C3/C6, laptop/Raspberry Pi |
| **I2C / SPI Sensor Datasheets** | **Usually Big-Endian** *(verify datasheet!)* | MPU-6050 IMU, VL53L0X ToF, BMP280 data *(BMP280 calib regs & BNO055 use LE!)* |
| **Drone Telemetry & Network Buses** | **Mixed** | MAVLink (`LE`), USB/BLE (`LE`), Ethernet/UDP/IP (`BE`), CAN (`varies`) |

### 2. Preemptive Syntax Training: Rust's Built-in Endianness Methods

Every Rust numeric primitive (`u16`, `i16`, `u32`, `i32`, `f32`, `u64`, `f64`) provides built-in, zero-allocation **`const fn`** conversion methods in `core`:

| Method | Direction | Meaning | Typical Robotics Use |
| :--- | :--- | :--- | :--- |
| `T::from_be_bytes([u8; N])` | Bytes $\rightarrow$ Number | Interpret as **Big-Endian** | Decoding I2C/SPI sensor registers & IP packets |
| `T::from_le_bytes([u8; N])` | Bytes $\rightarrow$ Number | Interpret as **Little-Endian** | Decoding MAVLink, USB, BLE, or DMA buffers |
| `val.to_be_bytes()` | Number $\rightarrow$ `[u8; N]` | Encode as **Big-Endian** | Writing Big-Endian sensor configs or network headers |
| `val.to_le_bytes()` | Number $\rightarrow$ `[u8; N]` | Encode as **Little-Endian** | Serializing telemetry floats/ints for radio links |
| `from_ne_bytes` / `to_ne_bytes` | Native-Endian | CPU's native order | **Avoid on wire protocols!** (Not portable across CPUs) |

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
> In C, casting `float*` to `uint8_t*` risks strict-aliasing Undefined Behavior. In Rust, `f32::to_le_bytes()` and `f32::from_le_bytes()` are **100% pure Safe Rust**, `#![no_std]`, and `const fn`. Byte array size is fixed by bit width (`u8/i8` → `[u8; 1]`, `u16/i16` → `[u8; 2]`, `u32/i32/f32` → `[u8; 4]`, `u64/i64/f64` → `[u8; 8]`).

### 3. Silicon-Level Ground Truth: Why ARM & RISC-V Prefer Little-Endian + Hardware `REV`

1. **Address Invariance Across Sizes:** If `0x0000_002A` (`42`) sits at `0x2000_0000` in Little-Endian (`[0x2A, 0x00, 0x00, 0x00]`), reading `0x2000_0000` as `u8`, `u16`, or `u32` all read the **exact same base address** and return `42` (in Big-Endian `[0x00, 0x00, 0x00, 0x2A]`, reading `u8` requires adding `+3`).
2. **Hardware Byte-Swapping in 1 Clock Cycle (`REV`):**
   * **`from_le_bytes`:** Compiles to a single **`LDR r0, [r1]`** (0 swap cost).
   * **`from_be_bytes`:** Compiles to **`LDR r0, [r1]`** + **`REV r0, r0`** (or **`REV16`** / **`REVSH`** for 16-bit), reversing bytes inside the register in **1 clock cycle** ($5.95\text{ ns}$ at $168\text{ MHz}$):

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│          ARM CORTEX-M `REV` SILICON INSTRUCTION (`from_be_bytes`)           │
├─────────────────────────────────────────────────────────────────────────────┤
│   SRAM Bytes (I2C Packet):  [ 0x12 ] [ 0x34 ] [ 0x56 ] [ 0x78 ]             │
│   1. `LDR r0, [r1]`  ──────►  R0 = 0x7856_3412  (CPU reads raw LE order)    │
│   2. `REV r0, r0`    ──────►  R0 = 0x1234_5678  (1-cycle hardware wire swap)│
└─────────────────────────────────────────────────────────────────────────────┘
```

### 4. Practical Robotics Case Study: Dual-Protocol Drone Bridge (Big-Endian IMU $\rightarrow$ Little-Endian Telemetry)

Reads 4 **Big-Endian** bytes from an MPU-6050 IMU over I2C (`accel_z`, `gyro_z`), scales into `f32` physical units, and packs a 10-byte **Little-Endian** telemetry frame:

```rust
#![no_std]
#![forbid(unsafe_code)]

const GYRO_SCALE_DPS_PER_LSB: f32 = 1.0 / 131.0;   // MPU-6050 +/-250 deg/s range
const ACCEL_SCALE_G_PER_LSB: f32 = 1.0 / 16384.0;  // MPU-6050 +/-2g range

/// Decodes Big-Endian I2C IMU bytes ([accel_z_msb, accel_z_lsb, gyro_z_msb, gyro_z_lsb])
/// and packs a 10-byte Little-Endian telemetry frame:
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

#### Code Walkthrough: Sensor-to-Radio Pipeline
1. **`i16::from_be_bytes([msb, lsb])`:** Replaces manual `((msb as u16) << 8 | lsb as u16) as i16` and handles Two's Complement sign bits cleanly.
2. **Reciprocal FPU Multiply (`* (1.0 / scale)`):** `rustc` precomputes the constant reciprocal at compile time, turning slow division into a single-cycle `f32` multiply.
3. **Zero-Heap Frame (`[u8; 10]`):** Returns `[ seq (2B) | accel_z_g (4B) | gyro_z_dps (4B) ]` directly on the stack.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Using `to_ne_bytes()` / `from_ne_bytes()` or C-style `(float*)buf` pointer casts, and decoding signed sensor registers as `u16`.
> * **Senior Production Standard:** Always lock wire byte order explicitly (`from_be_bytes` / `to_le_bytes`), match datasheet signedness (`i16` vs. `u16`), and serialize `f32` via `core`'s `const fn` `to_le_bytes()` inside `#![forbid(unsafe_code)]`.

### 5. Multi-Language Contrast Matrix: Endianness & Byte Serialization

| Feature | Rust (`#![no_std]`) | C (Bare Metal) | Java | Python |
| :--- | :--- | :--- | :--- | :--- |
| **Built-in Endian API** | `from_be_bytes`, `to_le_bytes` (`const fn` in `core`) | Manual shifts / intrinsics (`ntohl` is OS/POSIX) | `ByteBuffer.order(...)` | `int.from_bytes` / `struct.pack("<f", ...)` |
| **Float Serialization** | ✅ **Zero-UB Safe Rust:** `f32::to_le_bytes()` | ❌ Pointer aliasing UB on `(uint8_t*)&val` | Allocates/wraps `ByteBuffer` | Allocates `bytes` on heap |
| **Byte Count Safety** | ✅ **Compile-time enforced** (`[u8; 2]`, `[u8; 4]`) | ❌ Raw pointer has no length check | Runtime `BufferUnderflowException` | Runtime `struct.error` |
| **Execution Cost** | **0–1 clock cycle** (`LDR` / `REV`) | 0–1 clock cycle | JVM method/bounds overhead | Microseconds of interpreter overhead |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

#### Trap 1: Passing a Dynamic Slice `&[u8]` Directly to `from_be_bytes` (`error[E0308]`)
`u32::from_be_bytes` requires a fixed `[u8; 4]` array known at compile time—never `&[u8]`:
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
```
* **Fix:** Guard `pkt.len() >= 4` and construct `[pkt[0], pkt[1], pkt[2], pkt[3]]` (or use `TryInto`, covered in Chapter 5).

#### Trap 2: Using `from_ne_bytes` / `to_ne_bytes` on Communication Buses
`ne` (**Native Endian**) silently changes with CPU architecture—working between STM32 $\leftrightarrow$ x86 laptop, then failing with Big-Endian sensors or IP headers. Always specify `le` or `be` explicitly.

#### Trap 3: Unsigned vs. Signed Endian Decoding (`u16` vs. `i16`)
`-250` arrives as `[0xFF, 0x06]`. Decoding with `u16::from_be_bytes` produces **`65,286`** instead of **`-250`**, spinning the drone violently in the wrong direction. Match the datasheet's signedness (`i16::from_be_bytes`).

### 7. Section 3.4 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **In Little-Endian memory at `0x2000_0000`, in what byte order is `0xDEAD_BEEF` stored?**
   * *Answer:* `[0xEF, 0xBE, 0xAD, 0xDE]` (`0xEF` LSB at `0x2000_0000`, `0xDE` MSB at `0x2000_0003`).
2. **Why can `f32::to_le_bytes()` run inside `#![forbid(unsafe_code)]` flight code?**
   * *Answer:* `core` provides it as a safe `const fn` primitive, avoiding C's pointer-aliasing Undefined Behavior.
3. **Why must `to_ne_bytes()` never be used in UART or radio protocols?**
   * *Answer:* Native-Endian follows the compiling CPU rather than the wire protocol specification.

#### Tier B — Predict Compiler Output & Silicon Cost
1. **What error code does `rustc` emit for `u32::from_be_bytes(&pkt[0..4])`?**
   * *Answer:* `error[E0308]: mismatched types` (`expected [u8; 4], found &[u8]`).
2. **On ARM Cortex-M4, what instruction(s) does `u32::from_be_bytes` emit compared to `u32::from_le_bytes`?**
   * *Answer:* `from_le_bytes` emits a single `LDR`; `from_be_bytes` emits `LDR` + a 1-cycle **`REV`** instruction.

#### Tier C — Spot the Hardware Bug in Production Code
```rust
// MPU-6050 sends Big-Endian signed 16-bit gyro rate: [0xFF, 0x06] (-250)
pub fn read_gyro_raw(buf: &[u8; 2]) -> i32 {
    u16::from_be_bytes(*buf) as i32
}
```
* *Bug & Fix:* Decoding a signed `i16` Two's Complement sensor with `u16::from_be_bytes` produces `+65,286` instead of `-250`, causing a violent yaw spin! Fix: `i16::from_be_bytes(*buf) as i32`.

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 3.4 (`encode_imu_telemetry` & `decode_imu_telemetry`)** in [ch03_registers_and_framing_labs.rs](file:///home/dev/notes/rust/excercises/ch03_registers_and_framing_labs.rs), testing negative `i16` values (`0xFF06`), truncated `< 4`-byte buffers, and round-trip `f32` LE encoding.

---

## 3.5 Memory Layouts and Alignment: `#[repr(C)]` and `#[repr(packed)]` for Hardware Buffers

*(Note: `struct` syntax was previewed in Chapter 2.2 and is covered in full in **Chapter 4.1**; here we focus on how Rust arranges struct bytes in silicon RAM.)*

When you send a packet over DMA, share a buffer with C firmware, or map a struct onto an MMIO register bank, **every single byte offset must match the hardware datasheet exactly**. By default, Rust does **not** guarantee the order of fields inside a struct!

### 1. The Physical Intuition: Bus Alignment & Invisible Padding Bytes

Imagine a **4-ton cargo loader** (a 32-bit ARM memory bus) that only picks up crates parked in **4-meter numbered bays** (`0, 4, 8, 12`):
* A **1-byte `u8` crate** fits in any 1-meter spot (`align = 1`).
* A **2-byte `u16` crate** wants an even address (`0, 2, 4, 6`, `align = 2`).
* A **4-byte `u32` crate** wants an address divisible by 4 (`0, 4, 8, 12`, `align = 4`).

If you park a `u8` (1 byte) at offset `0` followed by a `u32` (4 bytes), the CPU inserts **3 empty invisible padding bytes** (`[1..=3]`) so the `u32` lands cleanly on bay `4`!

To save RAM automatically, Rust's default **`#[repr(Rust)]`** gives the compiler permission to **silently reorder your struct fields** (putting large `u32` fields first and small `u8` fields at the end) to minimize wasted padding. That is awesome for internal logic—and **disastrous** if you assume the bytes sit in written order for DMA or radio packets!

### 2. Preemptive Syntax Training: `#[repr(C)]`, `#[repr(packed)]`, `#[repr(align(N))]`, and `size_of`

| Attribute | Layout Guarantee | Use Case in Embedded Robotics |
| :--- | :--- | :--- |
| *(None / `#[repr(Rust)]`)* | Compiler may **reorder fields** and insert padding freely | Normal application structs (smallest RAM automatically) |
| **`#[repr(C)]`** | Preserves **exact written field order**, inserting standard C alignment padding | **MMIO register blocks**, C FFI, naturally aligned DMA buffers |
| **`#[repr(C, packed)]`** | Preserves field order AND **removes all padding bytes** (`align = 1`) | Compact unaligned wire headers (⚠️ always pair with `C`!) |
| **`#[repr(align(N))]`** | Forces minimum struct start alignment to `N` bytes (power of 2) | **DMA descriptors** & cache-line (`32 B` / `64 B`) aligned buffers |
| **`#[repr(transparent)]`** | Guarantees single-field wrapper has the **exact ABI/layout** of its inner type | Zero-cost unit/register newtypes (`struct Millivolts(u16);`) |
| **`#[repr(u8)]` / `#[repr(u32)]`** | Locks an `enum`'s discriminant width to an exact byte/register size (**Ch 4**) | Binary packet IDs & hardware register state enums |

```rust
use core::mem::{align_of, offset_of, size_of};

#[repr(C)]
pub struct AlignedSensorHeader {
    pub sync: u8,          // Offset 0 (1 B)
    pub _pad0: u8,         // Offset 1 (1 B explicit pad — matches C implicit pad!)
    pub sequence: u16,     // Offset 2..3 (2 B, aligned to 2)
    pub timestamp_us: u32, // Offset 4..7 (4 B, aligned to 4)
} // Total: 8 bytes, alignment = 4

#[repr(C, packed)]
pub struct PackedWireFrame {
    pub sync: u8,          // Offset 0 (1 B)
    pub timestamp_us: u32, // Offset 1..4 (UNALIGNED! Zero padding!)
    pub flags: u8,         // Offset 5 (1 B)
} // Total: 6 bytes, alignment = 1

#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Millivolts(pub u16); // Exact 2-byte ABI of u16, zero wrapper cost!

#[repr(u8)]
#[derive(Clone, Copy)]
pub enum PacketId {
    MotorCmd = 0x01, // Guaranteed 1 byte on the wire!
    SensorReq = 0x02,
}
```

Inspect exact sizes at compile time using `size_of::<T>()`, `align_of::<T>()`, and `core::mem::offset_of!(Struct, field)` (with `const` assertions!).

### 3. Silicon-Level Ground Truth: Field Reordering & Unaligned Bus Faults

Compare how the exact same three fields (`a: u8`, `b: u32`, `c: u8`) sit in SRAM under all three representations:

```text
Fields written in Rust: { a: u8 (1B), b: u32 (4B), c: u8 (1B) }

1. Default `#[repr(Rust)]` (Compiler reorders largest-first: `b`, `a`, `c` -> 8 bytes!):
   Offset:   0   1   2   3   4   5   6   7
           [    b (u32)    ] [a] [c] [pad][pad]   ──► Order changed! Never send raw!

2. `#[repr(C)]` (Exact written order + alignment padding -> 12 bytes!):
   Offset:   0   1   2   3   4   5   6   7   8   9  10  11
           [a] [pad][pad][pad][    b (u32)    ] [c] [pad][pad][pad]

3. `#[repr(C, packed)]` (Exact written order, zero padding -> 6 bytes!):
   Offset:   0   1   2   3   4   5
           [a] [    b (u32)    ] [c]               ──► `b` sits at odd address 1!
```

* **What Happens in ARM Silicon on Unaligned Access?**
  * **ARM Cortex-M0 / M0+ (`thumbv6m`):** Hardware **cannot** execute an unaligned `LDR` from address `0x2000_0001`—it triggers an immediate **CPU HardFault crash**! The compiler must emit 4 separate byte loads (`LDRB`) + shifts to reconstruct `b`.
  * **ARM Cortex-M4 / M7 (`thumbv7em`):** Supports unaligned normal `LDR`, **but splits it into 2 bus transactions** (losing atomicity and adding cycles), and still **HardFaults** on `LDM`/`STM`/`LDRD` multi-word or exclusive atomic instructions!

### 4. Practical Robotics Case Study: Zero-Copy DMA Telemetry Frame & MMIO Block

In safety-critical robotics, prefer **`#[repr(C)]` with natural field alignment and explicit `_reserved` padding bytes** for DMA and MMIO registers (zero unaligned faults, zero uninitialized stack padding leaks!):

```rust
#![no_std]
#![forbid(unsafe_code)]

use core::mem::{align_of, offset_of, size_of};

/// Naturally aligned 12-byte DMA/Telemetry packet:
/// 100% predictable layout with ZERO hidden compiler padding!
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DroneTelemetryFrame {
    pub sync_magic: [u8; 2], // Offset 0..=1  (0xAA, 0x55)
    pub packet_id: u8,       // Offset 2
    pub flags: u8,           // Offset 3      (Naturally aligns next u32 to offset 4!)
    pub timestamp_ms: u32,   // Offset 4..=7  (Aligned on 4-byte boundary)
    pub pitch_mdeg: i16,     // Offset 8..=9  (Aligned on 2-byte boundary)
    pub roll_mdeg: i16,      // Offset 10..=11(Aligned on 2-byte boundary)
}

// Compile-time guarantees: build FAILS if layout or field offsets ever drift!
const _: () = assert!(size_of::<DroneTelemetryFrame>() == 12);
const _: () = assert!(align_of::<DroneTelemetryFrame>() == 4);
const _: () = assert!(offset_of!(DroneTelemetryFrame, timestamp_ms) == 4);
const _: () = assert!(offset_of!(DroneTelemetryFrame, pitch_mdeg) == 8);

/// Packed external protocol frame: copy fields by value instead of taking `&`!
#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct CompactGpsHeader {
    pub sync: u8,
    pub latitude_e7: i32, // Sits at unaligned offset 1!
}

pub fn read_gps_lat_safely(hdr: CompactGpsHeader) -> i32 {
    // Copying a Copy field out by value emits safe byte-wise loads:
    let lat: i32 = hdr.latitude_e7;
    lat
}
```

#### Code Walkthrough
1. **Natural Alignment (`DroneTelemetryFrame`):** Placing `sync_magic` (2 B) + `packet_id` (1 B) + `flags` (1 B) = `4 B` puts `timestamp_ms: u32` cleanly at offset `4`, and two `i16` fields at `8` and `10`—**zero wasted padding, zero unaligned reads, 12 bytes exact**.
2. **Compile-Time Layout Assertion (`const _: () = assert!(...);`):** Catches accidental field changes at compile time on your laptop before flashing silicon.
3. **Safe Packed Access (`let lat = hdr.latitude_e7;`):** Copies `i32` by value so `rustc` handles unaligned byte assembly automatically without creating an illegal unaligned pointer.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Sending default `#[repr(Rust)]` structs over UART/DMA, using bare `#[repr(packed)]` (missing `C` field ordering), or assuming `#[repr(C)]` alone makes MMIO polling safe.
> * **Senior Production Standard:** Design DMA/wire structs with **naturally aligned `#[repr(C)]`** + explicit zeroed `_pad` fields + `const` `size_of`/`align_of`/`offset_of!` assertions; reserve `#[repr(C, packed)]` strictly for fixed unaligned external protocols (copying fields by value); and pair `#[repr(C)]` MMIO banks with `volatile` (`read_volatile`/`write_volatile` or `PAC` crates).

> [!WARNING] Why `#[repr(C)]` Alone Is Not Enough for Real MMIO (Preview: Chapters 10–11)
> `#[repr(C)]` fixes **where** register fields live in memory, **but** plain struct field reads/writes (`while (regs.sr & TXE) == 0 {}`) can still be deleted or hoisted into an infinite loop by LLVM because it assumes normal RAM never changes behind the CPU's back! Real MMIO wrappers pair `#[repr(C)]` with **volatile** reads/writes (`read_volatile` / `write_volatile`, covered in **Chapter 10** and `svd2rust` PACs in **Chapter 11**). Also never mark an MMIO block `#[repr(packed)]`: forcing byte-by-byte (`STRB`) bus writes instead of 32-bit `STR` writes can fault the peripheral.

### 5. Multi-Language Contrast Matrix: Struct Layout & Alignment

| Feature | Rust (`#![no_std]`) | C / C++ | Java / Python |
| :--- | :--- | :--- | :--- |
| **Default Struct Layout** | Reorders fields freely (`#[repr(Rust)]`) | Preserves declaration order | JVM/CPython object headers + arbitrary layout |
| **Fixed C-Compatible Layout** | Explicit **`#[repr(C)]`** | Default behavior | Not native (`struct.pack` / `ByteBuffer` copies) |
| **Packed Unaligned Layout** | **`#[repr(C, packed)]`** (safe value copy; `&` banned!) | `__attribute__((packed))` (silent UB on `&s.field`!) | Manual byte packing only |
| **Compile-Time Size Guard** | `const _: () = assert!(size_of::<T>() == N);` | `static_assert(sizeof(T) == N)` | Runtime only |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

#### Trap 1: Taking a Reference to a `#[repr(packed)]` Field (`error[E0793]`)
In C, `&pkt.latitude_e7` silently creates an unaligned `int32_t*` pointer that crashes ARM Cortex-M0 or causes Undefined Behavior. Rust **refuses to compile it**:
```rust
#[repr(C, packed)]
struct Packed { sync: u8, val: u32 }

fn bad_borrow(p: &Packed) -> &u32 {
    &p.val // ❌ COMPILATION FAILS!
}
```
```text
error[E0793]: reference to field of packed struct is unaligned
 --> src/main.rs:5:5
  |
5 |     &p.val
  |     ^^^^^^
  |
  = note: this struct is 1-byte aligned, but the type of this field may require higher alignment
  = note: creating a misaligned reference is undefined behavior (even if that reference is never dereferenced)
  = help: copy the field contents to a local variable, or replace the reference with a raw pointer and use `read_unaligned`/`write_unaligned`
```
* **Fix:** Copy the field out by value (`let v = p.val;`) or use `{p.val}` in formatting—never borrow a packed field by reference. Also always pair `C` with `packed` (`#[repr(C, packed)]`): bare `#[repr(packed)]` uses `#[repr(Rust)]` and does not guarantee field order.

#### Trap 2: Sending Default `#[repr(Rust)]` Over DMA / UART
Without `#[repr(C)]`, `rustc` can reorder fields differently across compiler versions or builds, scrambling wire protocols and MMIO register offsets (`MODER`, `ODR`, `BSRR`). Always annotate hardware/protocol structs with `#[repr(C)]`.

#### Trap 3: Hidden Padding Leaks & Tail Bytes
If a `#[repr(C)]` struct has implicit compiler padding (e.g., `u8` + `u32` has 3 invisible padding bytes), transmitting its raw memory can leak stale stack bits and change `size_of`. Always add explicit `_reserved: u8` fields initialized to `0` so **every byte is deterministic**.

### 7. Section 3.5 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **Why can't you send a default `#[repr(Rust)]` struct directly over UART or map it to MMIO registers?**
   * *Answer:* `#[repr(Rust)]` gives the compiler permission to reorder struct fields freely to save RAM, breaking fixed hardware offsets.
2. **Why does Rust reject `&packed.val` with `error[E0793]`?**
   * *Answer:* References `&u32` require 4-byte alignment; a `#[repr(packed)]` field may sit on an odd byte address, causing ARM HardFaults or Undefined Behavior. Copy the field by value instead (`let v = packed.val;`).
3. **How do you eliminate hidden uninitialized padding bytes in a `#[repr(C)]` DMA buffer?**
   * *Answer:* Order fields to align naturally (or insert explicit zeroed `_pad: u8` fields) and verify with `const _: () = assert!(size_of::<T>() == ...);` and `offset_of!`.
4. **Why is `#[repr(C)]` alone insufficient for polling a real hardware status register (`while (regs.sr & TXE) == 0 {}`)?**
   * *Answer:* LLVM assumes normal RAM never changes externally and can hoist or delete non-volatile reads; real MMIO requires `read_volatile`/`write_volatile` (or PAC `Reg`).

#### Tier B — Predict Compiler Output & Struct Layout
1. **Given `#[repr(C)] struct S { a: u8, b: u32, c: u8 }`, what are `size_of::<S>()`, `align_of::<S>()`, and `offset_of!(S, b)`?**
   * *Answer:* `size_of::<S>() == 12`, `align_of::<S>() == 4`, `offset_of!(S, b) == 4` (`3` pad bytes after `a`, `3` tail pad bytes after `c`).
2. **Why does `#[repr(packed)]` without `C` violate wire-protocol determinism?**
   * *Answer:* Bare `#[repr(packed)]` uses `#[repr(Rust)]`, so `rustc` is still free to reorder fields; always write `#[repr(C, packed)]`.

#### Tier C — Spot the Hardware Bug in Production Code
```rust
#[repr(C, packed)]
pub struct UartMmioRegs {
    pub sr: u32,
    pub dr: u32,
}
```
* *Bug & Fix:* Two hardware killers: (1) marking an MMIO register bank `packed` forces byte-by-byte (`STRB`) bus transactions that can fault 32-bit peripheral buses; (2) plain `u32` fields lack `volatile` semantics, allowing LLVM to optimize away polling loops! Use aligned `#[repr(C)]` wrapped in `volatile` / PAC `Reg` (`Chapters 10–11`).

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 3.5 (`DroneTelemetryFrame` Layout Asserts, `Millivolts`, & `CompactGpsHeader`)** in [ch03_registers_and_framing_labs.rs](file:///home/dev/notes/rust/excercises/ch03_registers_and_framing_labs.rs), verifying `size_of`, `align_of`, and `offset_of!` at compile time.

---

## Chapter 3 Summary & Synthesis

| Section | Core Concept | Key Hardware / Rust Takeaway |
| :--- | :--- | :--- |
| **3.1 Literals & `&[u8]`** | Hex (`0x`), Binary (`0b`), Fat Pointers (`ptr` + `len`) | 1 hex digit = 4 address wires; `&[u8]` prevents C buffer over-reads with zero copies |
| **3.2 Bitwise Ops** | `&`, `\|`, `^`, `!`, `<<`, `>>` | Single-cycle parallel ALU gates; `!x` not `~x`; always use unsigned types for `>>` |
| **3.3 Register Bitmasking** | Clear-then-set multi-bit fields, `BSRR`, `W1C` | Pin MUX drives `GPIO`/`PWM`/`UART`/`I2C`/`SPI`/`CAN`; `BSRR` avoids RMW ISR races |
| **3.4 Endianness** | `from_be_bytes`, `to_le_bytes` | Swaps *bytes*, not bits; compiles to `LDR` or 1-cycle ARM `REV`; avoid `ne_bytes` |
| **3.5 Memory Layouts** | `#[repr(C)]`, `#[repr(C, packed)]`, `#[repr(transparent)]` | Prevents field reordering for DMA/MMIO; never take `&` to packed fields (`E0793`) |

**Next:** Continue to **Chapter 4: Data Modeling for Robotics: Structs & Enums** to build rich Algebraic Data Types, pattern matching, and Finite State Machines for mini-robots.
