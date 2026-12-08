# Chapter 2: The Core Mental Model: Ownership & Borrowing

> [!NOTE] Chapter Roadmap
> This chapter builds Rust's zero-overhead memory and hardware safety model from silicon physics upward:
> * **2.1** Why Garbage Collection and manual `malloc`/`free` break real-time microcontrollers
> * **2.2** Ownership rules & Move Semantics (single owner at compile time)
> * **2.3** References & Borrowing (`&T` shared readers vs. `&mut T` exclusive writer)
> * **2.4** Aliasing XOR Mutability (preventing short-circuited pins and data races)
> * **2.5** Lifetimes (`'a`, `'static`, elision rules, and DMA safety)
> * **2.6** `Copy` vs. `Clone` (implicit register duplication vs. explicit replication)
>
> Where an example previews a later-chapter feature (`struct`/`impl`, `Option`/`Result`, `Drop`, `unsafe`, `PAC`, `defmt`), it is explicitly tagged so you can follow the intuition without losing track of the roadmap.

---

## 2.1 The Problem with Garbage Collection in Real-Time & Microcontrollers

Every program must allocate physical RAM for sensor readings, radio packets, and navigation math, then reclaim that memory when finished. Historically, languages used two extremes:
* **Manual Memory Management (C, C++):** Fast and deterministic, but relies on human `malloc()` / `free()` discipline—leading to use-after-free, double-free, buffer overflows, and memory leaks (~70% of high-severity CVEs per Microsoft/Google research).
* **Automatic Garbage Collection (Java, Python, Go, C#):** Safe from manual free bugs, but adds heavy RAM metadata overhead and unpredictable **"Stop-the-World"** pauses.

To understand why Rust invented **Ownership & Borrowing** instead, we start with how physical RAM behaves inside a microcontroller.

### 1. The Physical Intuition

#### Core Mental Model & Intuition: The Physics of Silicon RAM

#### RAM as a Street of Mailboxes
Think of microcontroller **SRAM** as a street of houses. Every house has a unique house number (**memory address**) and holds exactly **1 byte (8 bits)**:

```text
Physical RAM (64 KB on a Microcontroller):

Address            Memory Slot (1 Byte)
0x2000_0000  ───►  [ 0b00000000 ]  (Bottom of RAM)
0x2000_0001  ───►  [ 0b11010100 ]
0x2000_0002  ───►  [ 0b00101111 ]
...                 ...
0x2000_FFFE  ───►  [ 0b11111111 ]
0x2000_FFFF  ───►  [ 0b00000000 ]  (Last byte of RAM: 65,536 bytes total)
```

> [!IMPORTANT] Common Beginner Trap: Bits vs. Bytes
> The prefix **`0b`** in `[ 0b00000000 ]` means **binary**:
> * Each `0` or `1` is 1 **BIT** (a single transistor switch).
> * **8 BITS = 1 BYTE**. Each memory address holds **1 byte**, not 8 bytes.

* **Calculating RAM Size from Hex:** Addresses `0x2000_0000` to `0x2000_FFFF` span 4 hex digits (`0000`–`FFFF`), giving $16^4 = 65,536$ unique byte addresses $= 64\text{ KB}$. A 4 GB laptop spans `0x0000_0000` to `0xFFFF_FFFF` ($2^{32} = 4,294,967,296\text{ bytes}$).
* **Logical Addressing vs. Physical Hardware Bus:** Every byte has its own address, even though a 32-bit MCU transfers 4 bytes (32 copper wires) per clock cycle and a 64-bit CPU transfers 8 bytes per cycle.

| System Architecture | Total RAM | Addressable Bytes | Bits Per Address | Hardware Bus Width (Physical Transfer) |
| :--- | :--- | :--- | :--- | :--- |
| **Microcontroller (Cortex-M4)** | `64 KB` | `65,536` | 8 bits (1 byte) | 32 bits (4 bytes at a time) |
| **Smartphone / Laptop** | `4 GB` | `4,294,967,296` | 8 bits (1 byte) | 64 bits (8 bytes at a time) |
| **High-End Workstation** | `16 GB` | `17,179,869,184` | 8 bits (1 byte) | 64 bits (8 bytes at a time) |

#### Hardware Demystified: What Is a "Buffer" in RAM? (Preview: Chapter 3.1)
Like spring buffers on a train, a **Buffer** in silicon is a **temporary waiting room in RAM between two devices working at different speeds**:

```text
FAST DEVICE (e.g., CPU Core)  ◄──── [ BUFFER IN RAM ] ────►  SLOW DEVICE (e.g., Wi-Fi / Radio / UART)
                                     (The Waiting Room)
```

On a microcontroller, a UART or radio peripheral streams incoming bytes at 115,200 baud into a waiting room while the CPU finishes its motor PID loop. In Rust, a buffer is simply a fixed array in RAM:

```rust
let mut rx_buffer: [u8; 64] = [0; 64]; // 64-byte waiting room in SRAM
```

If bytes arrive faster than software drains the buffer, new bytes spill over and are permanently lost (**Buffer Overrun**):

```text
Arriving Bytes:   [ Byte 1 ] [ Byte 2 ] [ Byte 3 ] [ Byte 4 ] ...
                         │
                         ▼
Fixed Buffer (3 slots): [ Slot 0 ] [ Slot 1 ] [ Slot 2 ]
                                                  💥 Byte 4 has nowhere to go and is lost!
```

| Buffer Name | Physical Location | What Is Waiting Inside It? |
| :--- | :--- | :--- |
| **`UART RX / TX Buffer`** | Microcontroller SRAM | Incoming or outgoing serial/radio bytes waiting for the CPU or antenna wire |
| **`Frame Buffer`** | Video / Display RAM | Raw RGB pixel values waiting to refresh physical OLED/LCD glass |
| **`Audio Buffer`** | Audio DAC RAM | PCM sound wave samples waiting to pulse a speaker coil |
| **`DMA Buffer`** | System SRAM | Memory blocks transferred directly by hardware chips without CPU involvement |

### 2. Preemptive Syntax Training

#### Memory & GC Mechanics: Stack vs. Heap, Garbage Collection, and `heapless`

#### How Physical RAM Is Partitioned: Stack vs. Heap
The chip divides physical SRAM into dedicated regions:

```text
HIGH MEMORY ADDRESS (One past top of 64 KB RAM: 0x2001_0000 / 65,536)
┌─────────────────────────────────────────────────────────────┐
│  v  THE STACK (Starts at top and GROWS DOWNWARD)            │
│     • Fast LIFO frames via `SUB SP` / `ADD SP`              │
├─────────────────────────────────────────────────────────────┤
│                       FREE RAM GAP                          │
│          💥 COLLISION POINT (Stack Overflow Crash!)         │
├─────────────────────────────────────────────────────────────┤
│  ^  THE HEAP (Optional; starts lower and GROWS UPWARD)      │
│     • Managed by an allocator free-list ledger:             │
│       [ Chunk 1: In Use ] [ Free: 120 B ] [ Free: 500 B ]   │
├─────────────────────────────────────────────────────────────┤
│ 0x2000_0400 : .bss Segment     ──► Zero-initialized globals │
├─────────────────────────────────────────────────────────────┤
│ 0x2000_0000 : .data Segment    ──► Initialized globals      │
└─────────────────────────────────────────────────────────────┘
LOW MEMORY ADDRESS (Bottom of RAM: 0x2000_0000)
```

#### The Stack: The Silicon Speed Demon
On ARM Cortex-M, CPU register `R13` is the **Stack Pointer (`SP`)**—a 32-bit register holding a word-aligned RAM address (`SP[1:0]` are hardwired `00`). At power-on, `SP` starts one byte past the end of 64 KB RAM (`0x2001_0000` / `65,536`).

Suppose your code calls:
```rust
fn calculate_motor_power() {
    let speed: u32 = 100;    // u32 = 4 bytes
    let voltage: f32 = 11.1; // f32 = 4 bytes
    // (Total frame requirement including saved registers: 64 bytes)
}
```

1. **Allocation (1 CPU clock cycle $\approx$ 10 ns):** The CPU executes `SUB SP, #64` (`65,536` $\rightarrow$ `65,472`). No searching, no OS—just one subtraction:
   ```text
   Address 65,535 ──────► ┌────────────────────────────────────────┐
                          │ speed = 100 (4 bytes at SP + 0)        │
                          │ voltage = 11.1 (4 bytes at SP + 4)     │
                          │ [ other local variables / registers ]  │
   Address 65,472 ──────► └────────────────────────────────────────┘ ◄─── SP points here (65,472)
   ```
2. **Nested Call:** Calling `read_sensor()` (16 bytes) executes `SUB SP, #16` (`65,472` $\rightarrow$ `65,456`), stacking its frame directly below:
   ```text
   Address 65,535 ──► ┌──────────────────────────────────────┐
                      │ calculate_motor_power() Stack Frame  │
   Address 65,472 ──► ├──────────────────────────────────────┤
                      │ read_sensor() Stack Frame            │
   Address 65,456 ──► └──────────────────────────────────────┘ ◄─── SP is here!
   ```
3. **Deallocation (1 CPU clock cycle):** When `read_sensor()` hits `}`, the CPU executes `ADD SP, #16` (`65,456` $\rightarrow$ `65,472`). The old bits are **not erased**—they are simply abandoned and overwritten by the next call.

Because the Stack follows strict **LIFO** (*Last-In, First-Out*, like a stack of cafeteria dinner plates), you can never pull a plate from the middle, so **fragmentation is physically impossible**.

#### The Heap: The Flexible Dynamic Pool
The Stack enforces **two strict laws**:
1. **Compile-Time Size:** The CPU must know the exact byte count at compile time.
2. **LIFO Lifetime (Death at `}`):** Local data cannot survive after its function returns (`ADD SP`).

Four robotics scenarios break those two laws and normally motivate a Heap:
1. **Variable Packet Sizes:** A command may be `20` bytes or `150` GPS waypoints (`4,800` bytes). Sizing every stack frame for the worst case overflows an `8 KB` stack.
2. **Dynamic Pathfinding / SLAM:** A* search trees grow dynamically from `10` nodes to `5,000` nodes (`Box<Node>`).
3. **Memory Time-Sharing:** On `64 KB` RAM, an OTA Firmware Update (`32 KB`) and Flight Navigation (`32 KB`) cannot both be static; each allocates and frees `32 KB` in turn.
4. **Decoupled Lifetimes (RTOS Queues):** A Sensor Task creates a reading (`Box::new(...)`) that a Motor Task consumes `50 ms` later, long after `read_sensor()` returned.

* **Why Can't the Stack Just Reuse Memory?** For sequential single-thread calls (`do_firmware_update(); run_flight_loop();`), the stack *does* reuse the exact same `32 KB`. That breaks down under:
  1. **Multi-Tasking RTOS Stacks:** Each RTOS task gets a tiny fixed stack (e.g., `2 KB`), whereas a shared Heap acts as a central pool.
  2. **Arbitrary Lifetime Order:** Unlike LIFO cafeteria plates, a Heap is a **Parking Lot**—Car B can leave while Cars A and C stay parked.
  3. **Dynamic Resizing:** Stack arrays (`[u8; 1000]`) cannot grow; `Vec<u8>` can reallocate.

> [!IMPORTANT] Flash vs. RAM: Where Does Freed Heap Data Go?
> **Freed Heap data does NOT go to Flash.**
> * **FLASH (Non-Volatile ROM):** Like carving in **STONE**—slow (ms), ~10,000-write wear limit, survives power loss, stores code.
> * **SRAM (Volatile RAM):** Like a **WHITEBOARD**—nanosecond speed, infinite rewrites, wiped on power loss.
>
> **The Hotel Receptionist Analogy:** Freeing heap memory simply crosses out the room in the allocator's ledger ("VACANT"). The old electrical bits stay in SRAM until new data overwrites them.

* **How the Heap Works on Bare Metal (`#![no_std]`, Preview: Chapters 9 & 10):** Without an OS `malloc()`, a linker script (`memory.x`) reserves a RAM slice and an embedded allocator (`embedded-alloc`) walks a free-list ledger—costing **500 to 5,000 unpredictable clock cycles** per allocation:
  ```rust
  #![no_std]
  extern crate alloc; // Unlocks Vec, String, Box on bare metal

  use core::mem::MaybeUninit;
  use embedded_alloc::LlffHeap as Heap;

  #[global_allocator]
  static HEAP: Heap = Heap::empty();

  fn main() {
      unsafe {
          // Use MaybeUninit + `&raw mut` (required in Rust 2024: `static_mut_refs` bans `.as_ptr()`)
          static mut HEAP_MEM: [MaybeUninit<u8>; 16384] = [MaybeUninit::uninit(); 16384];
          HEAP.init((&raw mut HEAP_MEM) as usize, 16384);
      }

      use alloc::vec::Vec;
      let mut waypoints: Vec<(f32, f32)> = Vec::new();
      waypoints.push((12.5, 45.1)); // Expands dynamically on Heap
  }
  ```

#### How Garbage Collection Works
1. **Tracing GC (Java, C#, Go):** When heap space runs low, the JVM triggers a **Stop-the-World** pause freezing all threads, walks pointers from GC Roots (**Mark**), reclaims unreachable objects (**Sweep**), and shifts memory (**Compact**):
   ```text
   Time ──►
   [ Flight Loop Running ] ──► [ Flight Loop Running ] ──► [ 🛑 STOP-THE-WORLD ] ──► [ Flight Loop Resumes ]
                                                           ├── All CPU frozen!
                                                           ├── Scanning pointers
                                                           └── Latency: 15 ms!
   ```
2. **Reference Counting + Cyclic GC (Python / CPython):** Every object carries a metadata counter (`ob_refcnt`):
   ```python
   x = [1, 2, 3] # Reference count = 1
   y = x         # Reference count = 2
   del x         # Reference count drops to 1
   del y         # Reference count drops to 0 ──► Memory is freed!
   ```
   If A points to B and B points to A (`a.partner = b; b.partner = a`), counts never hit zero—so Python still needs a periodic **cyclic tracing GC** that pauses execution.

#### NASA Power of 10 Rule #3 & Embedded Rust's Solution
Per **NASA JPL Rule #3** ([README.md](file:///home/dev/notes/README.md#L227-L234)), **dynamic heap allocation (`malloc()`, `free()`) is permanently banned after boot initialization**:
* **Silicon Cost:** Stack allocation is `SUB SP, #64` (**1 cycle $\approx 10\text{ ns}$**). Heap allocation traverses free-lists, splits chunks, writes headers, and locks interrupts (**500–5,000 cycles**).
* **Three Reasons NASA Bans Flight Heap:**
  1. **Jitter:** Allocation fluctuates from `50` cycles at T+0h to `4,000` cycles at T+500h, causing thrusters to miss `2.000 ms` firing windows.
  2. **Fragmentation:** With `40 KB` free across `8–15 byte` slivers, a `1 KB` command crashes with OOM.
  3. **Landing Panic:** An OOM `panic!` during Mars Perseverance's descent triggers a 2-second reboot, skipping parachute deployment.
* **NASA's Boot Loophole (*"After Initialization"*):** Allocate fixed queues during **Bootup**, then **freeze the Heap** for the entire **Flight Phase**.

Embedded Rust enforces this cleanly with two patterns:
* **Pattern A (`heapless` Crate — Preview: Chapter 7.4 Const Generics):** Stack/static fixed-capacity collections:
  ```rust
  use heapless::Vec;
  let mut sensor_history: Vec<f32, 16> = Vec::new(); // Fixed compile-time capacity: 16
  let _ = sensor_history.push(1.23); // Zero Heap, Zero Fragmentation! (`push` returns Result)
  ```
  *Trade-off ("Worst-Case Tax"):* Must size for worst case (e.g., `10 × 1,500 B` Ethernet frames = `15 KB`).
* **Pattern B (Fixed-Block Memory Pools):** Pre-carve identical buckets (e.g., ten `256 B` slots) at boot for $O(1)$ speed and zero fragmentation.

| Tier | Hardware | Uses `heapless` & JPL Rule #3? | Engineering Reason |
| :--- | :--- | :--- | :--- |
| **The Reflexes & Muscles**<br>(Motor ESCs, Brakes, Gyroscope, Airbags) | **Microcontroller**<br>(`STM32`, `ESP32`, Cortex-M4) | **YES, 100%!**<br>Stack, `heapless`, or static pre-allocated pools | A single timing pause or OOM panic burns motors or crashes hardware; hard real-time determinism is mandatory. |
| **The Brain & Vision**<br>(LiDAR SLAM, AI Pathfinding, Cameras) | **Microprocessor**<br>(`Nvidia Jetson`, `Raspberry Pi`, `x86`) | **NO.**<br>Full Linux dynamic Heap with GBs of DDR RAM | Unpredictable 3D obstacle maps and neural tensors cannot be bounded at compile time. |

#### How Rust Solves the Dilemma: The Ownership Revolution (Preview of §2.2)
Rust uses **Affine Type Theory** (*"every resource can be used at most once"*): every value has **1 owner** (`let b = a;` moves ownership and invalidates `a`, catching double-frees with `error[E0382]`), and `rustc` injects `drop(...)` at the closing `}`—achieving C-level speed with zero GC and zero manual `free()`.

### 3. Silicon-Level Ground Truth: Why Managed Runtimes Break Bare Metal

> [!IMPORTANT] Hard Real-Time Definition
> A system is **Hard Real-Time** if missing a single timing deadline causes **catastrophic physical failure**. A correct calculation `5 ms` late is as useless as no calculation at all.

1. **Non-Deterministic Jitter:** A quadcopter PID loop runs at **1 kHz** ($\Delta t = 1,000\ \mu\text{s}$): SPI gyro read (`80 µs`) + PID math (`120 µs`) + PWM update (`20 µs`) = **`220 µs`** (`780 µs` margin). A `10 ms` GC pause freezes the CPU across 10 consecutive cycles while a wind gust tilts the drone 45 degrees—crashing it.
2. **The RAM Cliff & Object Metadata Overhead:** MCUs have tiny SRAM (`2 KB` Arduino Uno, `96 KB` STM32F401, `264 KB` RP2040).
   * **Rust `let x: u8 = 42;`:** `[ 0x2A ]` = **1 Byte**.
   * **Python `x = 42` (`PyLongObject`):** **28 Bytes** (28× more RAM: `ob_refcnt` 8B + `ob_type` 8B + `ob_size`/`lv_tag` 8B + `ob_digit[0]` 4B).
   * **Java `Point[]` (1,000 GPS points):** Rust `[(f32, f32); 1000]` takes **`8 KB`**; Java takes **`~28 KB`** (`4 KB` compressed-OOP reference array + `1,000 × [12B Mark/Klass header + 8B data + 4B padding]` + GC card tables).
3. **Memory Fragmentation ("Swiss Cheese" RAM):** Desktop CPUs have an **MMU** (*Memory Management Unit*) that maps scattered physical pages into contiguous virtual addresses. Microcontrollers have **no MMU**—addresses are raw physical copper traces:
   ```text
   Physical Microcontroller RAM Fragmentation (The Swiss Cheese Problem):
   ┌──────────┬──────────┬──────────┬──────────┬──────────┬──────────┬──────────┐
   │ In-Use   │ FREE HOLE│ In-Use   │ FREE HOLE│ In-Use   │ FREE HOLE│ In-Use   │
   │ (200 B)  │ (128 B)  │ (500 B)  │ (64 B)   │ (150 B)  │ (256 B)  │ (300 B)  │
   └──────────┴──────────┴──────────┴──────────┴──────────┴──────────┴──────────┘
   Total Free RAM = 128 B + 64 B + 256 B = 448 Bytes Free!
   Request `allocate(300)` ──► 💥 FAILS (Out of Memory)! Largest contiguous slot is 256 B!
   ```

### 4. Practical Robotics Case Study: 1 kHz Gyroscope Loop (Language Timing Comparison)

```text
TIMING & LATENCY JITTER COMPARISON (1,000 µs Loop Budget):

1. MicroPython on Microcontroller:
   Loop Time: ~650 µs ... ~700 µs ... 💥 12,000 µs (GC Cyclic Sweep!)
   Result   : Missed 12 deadlines. Drone flips upside down.

2. Embedded Java (Specialized Real-Time JVM):
   Loop Time: ~250 µs ... ~280 µs ... 💥  4,500 µs (Stop-the-World Minor GC!)
   Result   : Missed 4 deadlines. Balance loop stutters, motors overheat.

3. Bare-Metal Rust (`#![no_std]`):
   Loop Time: 184 µs ... 184 µs ... 184 µs ... 184 µs ... 184 µs (Flatline Determinism!)
   Result   : Perfect cycle-accurate timing. Zero GC pauses forever.
```

```rust
// Idiomatic Bare-Metal Rust: 100% Deterministic, Zero Allocator
pub fn balance_loop(sensor: &mut ImuDriver, motors: &mut MotorDriver) {
    // 1. Read hardware IMU into stack memory:
    let gyro_reading: [i16; 3] = sensor.read_raw_gyro();

    // 2. Calculate PID math (Registers only, zero heap):
    let motor_adjustment: i16 = calculate_pid(gyro_reading[0]);

    // 3. Write directly to timer PWM registers:
    motors.apply_trim(motor_adjustment);

    // End of function: `gyro_reading` stack memory instantly reclaimed
    // in 1 single CPU cycle: `ADD SP, #8`! Zero GC! Zero Fragmentation!
}
```

#### Code Walkthrough
* **`gyro_reading: [i16; 3]`:** Lives on the stack (6 bytes) and is reclaimed at `}` by a single `ADD SP` instruction.
* **Cycle-Accurate Budget:** No heap lookups, no reference counters, and no GC sweeps—every iteration executes in `184 µs`.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Using `extern crate alloc` with `Vec`/`Box` inside telemetry or PID loops because `heapless` feels unfamiliar.
> * **Senior Production Standard:** Enforce **NASA Rule #3**: keep flight loops 100% on the stack (`[T; N]`), `heapless::Vec<T, N>`, or fixed-block static pools. Reserve dynamic allocation strictly for boot-time setup or Linux MPUs (`Jetson`/`Pi`).

### 5. Multi-Language Contrast Matrix: Memory Management Paradigms

| Dimension | C / C++ (Manual) | Python / Java (Managed) | Rust (`#![no_std]` Ownership) |
| :--- | :--- | :--- | :--- |
| **Memory Safety** | ❌ Unsafe (Manual `malloc`/`free`) | ✅ Safe (Runtime GC) | ✅ **Safe (Compile-time)** |
| **Garbage Collector** | None | Cyclic RC / Tracing GC | **None (Zero GC)** |
| **Runtime Cost** | Zero overhead | High CPU & metadata overhead | **Zero overhead** |
| **Execution Latency** | Deterministic | Jittery (GC pauses) | **Cycle-accurate** |
| **When Checked** | Never (Crashes at runtime) | At runtime | **At compile time (on host PC)** |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

1. **The 4 Fatal C/C++ Memory Bugs Eliminated by Rust:**
   * **Use-After-Free (Dangling Pointers):** Freeing a sensor buffer (`free(buffer)`) while another thread/ISR still reads it corrupts data.
   * **Double Free:** Two error handlers freeing the same buffer corrupt the allocator's free-list and hard-fault the CPU.
   * **Memory Leaks:** An early return skips `free()`, draining `64 KB` RAM over 48 hours until the rover freezes.
   * **Buffer Overflow:** Writing `12` bytes into `char buf[8]` overwrites the saved Return Address on the stack.
2. **Hidden Heap Allocation in Flight Code:** Calling `alloc` inside a `1 kHz` control loop reintroduces `500–5,000` cycle jitter and Swiss-Cheese fragmentation—keep all flight-loop buffers on the stack or in `heapless` / static pools.

### 7. Section 2.1 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **Why can the Stack never suffer memory fragmentation, even after millions of calls?**
   * *Answer:* Strict LIFO `SUB SP` / `ADD SP` operations always push and pop from the top of the stack, leaving zero middle holes.
2. **If `448 bytes` of heap RAM are free in `128 B`, `64 B`, and `256 B` gaps, why does `allocate(300)` crash with OOM?**
   * *Answer:* Microcontrollers lack an MMU to stitch non-contiguous physical addresses together, so a `300`-byte object cannot fit into a `256`-byte max hole.
3. **Why does `heapless::Vec<f32, 16>` satisfy NASA Rule #3 while `alloc::vec::Vec` violates it?**
   * *Answer:* `heapless::Vec` reserves all `16` slots statically on the stack or in `.bss`/`.data` at compile time—zero free-list search, zero OOM fragmentation.

#### Tier B — Predict Silicon & Memory Output
1. **A `64 KB` RAM Cortex-M4 starts with `SP = 0x2001_0000` and enters a function needing `64` bytes of locals (`SUB SP, #64`). What is the new `SP` address in hex, and how many cycles did allocation take?**
   * *Answer:* `0x2000_FFC0` (`0x2001_0000 - 0x40`), taking **1 clock cycle**.
2. **How much RAM do `1,000` `(f32, f32)` waypoints occupy in Rust `[(f32, f32); 1000]` vs. Java `Point[]`?**
   * *Answer:* `8 KB` (`8 B × 1,000`) in Rust vs. `~28 KB` in Java (`4 KB` reference array + `24 B` per heap object + GC card tables).

#### Tier C — Spot the Hardware Bug in Production Code
```rust
extern crate alloc;
use alloc::vec::Vec;

pub fn pid_tick(history: &mut Vec<f32>, sample: f32) {
    history.push(sample); // Runs at 1 kHz on a 64 KB STM32F4!
}
```
* *Bug & Fix:* Unbounded `alloc::vec::Vec::push` inside a `1 kHz` loop violates **NASA Rule #3**: reallocations introduce `500–5,000`-cycle jitter, fragment SRAM, and trigger an OOM `panic!` mid-flight. Replace with a fixed ring buffer or `heapless::HistoryBuffer<f32, 16>` / `heapless::Vec<f32, 16>` (handling capacity cleanly without panicking).

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 2.1 (`BoundedTelemetryQueue`)** in [ch02_ownership_avionics_labs.rs](file:///home/dev/notes/rust/excercises/ch02_ownership_avionics_labs.rs) implementing a fixed-capacity stack queue with zero heap allocation and deterministic overflow rejection.

---

## 2.2 Ownership Rules & Move Semantics

### 1. The Physical Intuition

#### Core Mental Model & Intuition: Reference Copying vs. Move Semantics

In Python and Java, `b = a` copies a heap pointer so **both variables alias the exact same object** (requiring a Garbage Collector). In Rust, `let b = a;` **moves** ownership to `b` and **invalidates `a`** at compile time—requiring zero GC because `b` is the sole owner that drops the memory at `}`.

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│ WHAT HAPPENS WHEN YOU WRITE:  b = a  (OR  let b = a;)                       │
├─────────────────────────────────────────────────────────────────────────────┤
│ 1. PYTHON / JAVA (Aliased Reference Copy):                                  │
│     Variable `a` ──┐                                                        │
│                    ▼                                                        │
│                  [ Heap Object: 64-byte Buffer ]                            │
│                    ▲                                                        │
│     Variable `b` ──┘   ──► Requires GC when both refs drop to zero!         │
├─────────────────────────────────────────────────────────────────────────────┤
│ 2. RUST (Move Semantics):                                                   │
│     Variable `a` ──► [ INVALIDATED / DELETED FROM COMPILER SCOPE ]          │
│     Variable `b` ──► [ Sole Owner: 64-byte Buffer ]                         │
│     • Reading `a` afterward is a COMPILE-TIME ERROR (`E0382`).              │
│     • Memory is reclaimed cleanly when `b` leaves scope.                    │
└─────────────────────────────────────────────────────────────────────────────┘
```

#### The 3 Canonical Laws of Ownership
1. **Law 1:** Each value in Rust has an **owner** variable.
2. **Law 2:** There can only be **one owner** at any given moment.
3. **Law 3:** When the owner goes out of scope (`}`), the value is **dropped** (`rustc` automatically injects `drop(...)`).

#### What Does "Dropped" Mean in Bare-Metal Robotics? (RAII + Preview: Chapter 6 `Drop`)
In embedded Rust, `Drop` implements **RAII** (*Resource Acquisition Is Initialization*)—cleaning up **memory** *and* **physical hardware** when a variable leaves scope or panics:
1. **Memory:** Stack slots and buffers are reclaimed.
2. **Hardware Actuators:** Cutting PWM signals and grounding an H-Bridge.
3. **Hardware Buses & CS Pins:** Releasing SPI/I2C locks and pulling Chip Select HIGH.

```rust
struct MotorHBridge {
    pin_forward: u8,
    pin_reverse: u8,
}

impl Drop for MotorHBridge {
    fn drop(&mut self) {
        // When `motor` leaves scope, physically cut power to the pins!
        digital_write(self.pin_forward, false);
        digital_write(self.pin_reverse, false);
    }
}

fn test_actuator() {
    let motor = MotorHBridge { pin_forward: 9, pin_reverse: 10 };
    // Motor is armed and active...
} // ◄── `motor.drop()` runs automatically here! Voltage cuts to 0 V!
```

> [!WARNING] `panic = "abort"` Skips `Drop` Destructors!
> `Drop` runs on every normal scope exit and early `return`, **but** embedded builds set `panic = "abort"` (Chapter 1.2) to remove stack unwinding from Flash. If a panic happens, **local `Drop` destructors do NOT run** (and `core::mem::forget` / `ManuallyDrop` also skip `Drop`). Always shut down motor PWMs directly inside your `#[panic_handler]`! Also note drop order: locals drop in **reverse declaration order** (last created, first dropped), while struct fields drop in **declaration order**.

### 2. Preemptive Syntax Training

#### Syntax & Language Mechanics: `struct`/`impl`, Moves, Partial Moves, and State Transitions

#### Syntax Demystification Guide (`struct`, `impl`, `self`, `Self`, `&mut self` — Preview: Chapter 4)
In Python and Java, data and methods live inside one `class`. In Rust, they are separated: **`struct`** holds data fields, and **`impl`** holds methods:

```rust
struct DisarmedMotor {
    pwm_pin: u8,
}

impl DisarmedMotor {
    pub fn new(pin: u8) -> Self {
        DisarmedMotor { pwm_pin: pin } // No semicolon = tail return expression
    }
}
```

| Keyword | Plain English Meaning | Python / Java Equivalent |
| :--- | :--- | :--- |
| **`struct`** | Blueprint defining data fields | `class` attributes (without methods) |
| **`impl`** | Implementation block where methods live | The method body of a `class` |
| **`Self`** *(Capital S)* | Type alias for the enclosing struct (`DisarmedMotor`) | `DisarmedMotor` |
| **`self`** *(Lowercase s)* | Consuming parameter—takes ownership and destroys old instance | `self` (Python), except it **moves**! |
| **`&mut self`** | Temporarily borrows the instance mutably without consuming it | Mutable `self` reference |

#### Moves on Assignment, Function Calls, and Returns
1. **Assignment Move:**
   ```rust
   struct TelemetryPacket {
       payload: [u8; 64],
   }

   fn main() {
       let a = TelemetryPacket { payload: [0; 64] };
       let b = a; // Ownership MOVED from `a` to `b`

       // ❌ COMPILE ERROR!
       defmt::info!("Packet data: {}", a.payload[0]);
   }
   ```
   ```text
   error[E0382]: use of moved value: `a`
    --> src/main.rs:10:37
     |
   6 |     let a = TelemetryPacket { payload: [0; 64] };
     |         - move occurs because `a` has type `TelemetryPacket`, which does not implement `Copy`
   7 |     let b = a;
     |             - value moved here
   ...
   10|     defmt::info!("Packet data: {}", a.payload[0]);
     |                                     ^^^^^^^^^^^^ value used here after move
   ```

2. **Passing Ownership Into a Function (The One-Way Ticket):**
   ```rust
   struct GpsPacket {
       latitude: f32,
       longitude: f32,
   }

   fn transmit_radio(packet: GpsPacket) {
       // `packet` is now owned by `transmit_radio`
   } // ◄── `packet` is DROPPED here!

   fn send_gps() {
       let my_gps = GpsPacket { latitude: 28.6139, longitude: 77.2090 };
       transmit_radio(my_gps); // Ownership MOVES into `transmit_radio`
       // ❌ `my_gps` is dead here!
   }
   ```

3. **Returning Ownership Out of a Function (Factory Pattern):**
   ```rust
   fn init_gyroscope() -> ImuDriver {
       let driver = ImuDriver::new();
       driver // Tail expression: ownership moves OUT to the caller
   }

   fn setup() {
       let sensor = init_gyroscope(); // `sensor` becomes the sole owner
   }
   ```

4. **Partial Moves Out of a Struct:**
   If you move a single non-`Copy` field out of a struct (`let header_buf = packet.header;`), only that field is moved. You can still read any remaining untouched fields individually, but you can no longer move or borrow `packet` as a whole unless `packet.header` is reassigned.

*(Note: Why primitive numbers like `u32` copy instead of moving is explained in **§2.6 (`Copy` vs. `Clone`)**.)*

#### Hardware State Machines via Consuming `self` (Preview: Chapter 8 Typestate Pattern)
In C, tracking motor arming with `bool is_armed = true;` risks burning ESC MOSFETs if a check is forgotten. In Rust, `.arm(self)` turns a **caterpillar** (`DisarmedMotor`) into a **butterfly** (`ArmedMotor`)—once transformed, the caterpillar no longer exists:

```rust
// State 1: Uninitialized Motor (Safe, zero voltage)
struct DisarmedMotor {
    pwm_pin: u8,
}

// State 2: Armed Motor (Hot voltage! Propellers live!)
struct ArmedMotor {
    pwm_pin: u8,
}

impl DisarmedMotor {
    pub fn new(pin: u8) -> Self {
        DisarmedMotor { pwm_pin: pin }
    }

    /// Arming CONSUMES and MOVES `self`!
    pub fn arm(self) -> ArmedMotor {
        enable_pwm_hardware(self.pwm_pin);
        ArmedMotor { pwm_pin: self.pwm_pin }
    }
}

impl ArmedMotor {
    pub fn set_throttle(&mut self, duty: u8) {
        write_pwm_duty(self.pwm_pin, duty);
    }

    /// Disarming CONSUMES and MOVES `ArmedMotor` back to `DisarmedMotor`!
    pub fn disarm(self) -> DisarmedMotor {
        disable_pwm_hardware(self.pwm_pin);
        DisarmedMotor { pwm_pin: self.pwm_pin }
    }
}

fn run_motor() {
    let safe_motor = DisarmedMotor::new(5);

    // 1. Arm: `safe_motor` is MOVED and CONSUMED!
    let mut live_motor = safe_motor.arm();
    live_motor.set_throttle(180);
    // safe_motor.arm(); // ❌ COMPILE ERROR (E0382): `safe_motor` no longer exists!

    // 2. Disarm: `live_motor` is MOVED and CONSUMED!
    let _safe_motor = live_motor.disarm();
    // live_motor.set_throttle(200); // ❌ COMPILE ERROR (E0382): `live_motor` is dead!
}
```

```text
Compile-Time Hardware State Transition Pipeline:
┌───────────────────────┐   .arm(self)    ┌───────────────────────┐
│ safe_motor            │ ──────────────► │ live_motor            │ ──► .set_throttle(180) [OK]
│ (DisarmedMotor)       │  kills old var! │ (ArmedMotor)          │
└───────────────────────┘                 └───────────┬───────────┘
                                                      │ .disarm(self)
                                                      ▼
┌───────────────────────┐                 ┌───────────────────────┐
│ live_motor.set_...()  │ ◄─ COMPILE ERR! │ safe_motor            │
└───────────────────────┘                 │ (DisarmedMotor)       │
                                          └───────────────────────┘
```

Zero runtime `if (is_armed)` checks, zero wasted clock cycles, 100% compile-time safety.

### 3. Silicon-Level Ground Truth: What Physically Happens During a Move?

* **In Debug Mode (`cargo build`):** A shallow bitwise copy (`memcpy`) copies bytes from slot `a` to slot `b`, and `a` is marked invalidated in the compiler's symbol table.
* **In Release Mode (`cargo build --release`):** **Zero bytes move in silicon!** LLVM eliminates redundant copies and reuses the register or RAM slot directly—**0.00 CPU cycles**.

> [!NOTE] A Move Is a Compile-Time Permission Transfer
> Think of a Move as updating the compiler's ledger (*"Stack offset `+16` now belongs to `b`; `a` is dead"*). In optimized machine code, no data has to physically travel anywhere.

### 4. Practical Robotics Case Study: Secure Drone Radio Telemetry Pipeline

*(Previews **Chapter 3.1/3.2** `.to_le_bytes()` & XOR `^`, and **Chapter 8** Typestate stages.)* Each stage consumes the previous type by value, making it impossible to accidentally transmit unencrypted plaintext:

```rust
pub struct RawTelemetry {
    pub roll: f32,
    pub pitch: f32,
    pub battery_volts: f32,
}

pub struct SerializedPacket {
    pub bytes: [u8; 16],
}

pub struct EncryptedPacket {
    pub ciphertext: [u8; 16],
    pub mac_tag: u32,
}

/// Step 1: Serialize raw sensor telemetry into a 16-byte buffer (CONSUMES `raw`).
pub fn serialize(raw: RawTelemetry) -> SerializedPacket {
    let mut buf = [0_u8; 16];
    let roll_bytes = raw.roll.to_le_bytes();
    buf[0..4].copy_from_slice(&roll_bytes);
    SerializedPacket { bytes: buf }
} // `raw` is DROPPED here!

/// Step 2: Encrypt packet (CONSUMES `packet`).
pub fn encrypt(packet: SerializedPacket, _key: u32) -> EncryptedPacket {
    let mut cipher = [0_u8; 16];
    for i in 0..16 {
        cipher[i] = packet.bytes[i] ^ 0xAA;
    }
    EncryptedPacket {
        ciphertext: cipher,
        mac_tag: 0xDEAD_BEEF,
    }
} // `packet` (plaintext) is DROPPED here!

/// Step 3: Transmit encrypted bytes over RF (CONSUMES `packet`).
pub fn radio_transmit(packet: EncryptedPacket) {
    for byte in packet.ciphertext {
        transmit_spi_byte(byte);
    }
} // `packet` is DROPPED here!

pub fn run_telemetry_cycle() {
    let sensor_data = RawTelemetry { roll: 1.25, pitch: -0.45, battery_volts: 11.4 };

    let plain_packet = serialize(sensor_data);
    let secret_packet = encrypt(plain_packet, 0x1234_5678);
    radio_transmit(secret_packet);

    // ❌ COMPILER ERROR (`E0382`): `plain_packet` was already moved into `encrypt()`!
    // radio_transmit_raw(plain_packet);
}

fn transmit_spi_byte(_byte: u8) {}
```

#### Code Walkthrough
* **`serialize(raw)`:** Takes `RawTelemetry` by value, copies little-endian bytes into `[u8; 16]`, and returns `SerializedPacket`—consuming `sensor_data`.
* **`encrypt(plain_packet, ...)`:** Consumes `plain_packet` so unencrypted telemetry can never be reused or leaked to the radio driver.
* **`radio_transmit(secret_packet)`:** Streams encrypted bytes over SPI and drops the packet at `}`.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Tracking hardware armed/encrypted state with runtime flags (`is_armed: bool`, `is_encrypted: bool`) and relying solely on `Drop` to kill motors on faults.
> * **Senior Production Standard:** Encode state transitions into **consuming `self` moves** (`DisarmedMotor::arm(self) -> ArmedMotor`) so invalid calls fail to compile, **and** explicitly cut actuator PWMs inside `#[panic_handler]` because `panic = "abort"` bypasses all `Drop` destructors.

### 5. Multi-Language Contrast Matrix: Assignment (`b = a`)

| Language | Assignment Model | What Happens in Memory | Safety Risks |
| :--- | :--- | :--- | :--- |
| **Python** | Aliased Reference Copy | Both point to the same object on heap | Unintended mutation across threads |
| **Java** | Aliased Reference Copy | Both point to the same object on heap | Unintended mutation, GC tracing pauses |
| **C / C++** | Shallow Bitwise Copy | Duplicates stack bytes or raw pointers | Double-Free, Dangling Pointers |
| **Rust** | **Move Semantics (Default)** | **Ownership transferred; `a` invalidated** | **Zero! Compile-time enforced single owner** |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

1. **Moving a Variable Inside a Loop:**
   ```rust
   struct SensorPacket { data: [u8; 32] }
   fn transmit(packet: SensorPacket) { /* ... */ }

   fn send_three_times() {
       let packet = SensorPacket { data: [0; 32] };
       for _ in 0..3 {
           // ❌ COMPILE ERROR (`E0382`) on iteration 2! `packet` moved on iteration 1!
           transmit(packet);
       }
   }
   ```
   * **Fix:** Borrow `&SensorPacket` instead (**§2.3**).
2. **Passing Data You Still Need Afterward:**
   ```rust
   let my_data = read_sensor();
   calculate_average(my_data); // `my_data` MOVED here!
   // ❌ log_to_sd_card(my_data); // Cannot use `my_data`!
   ```
   * **Clumsy fix:** `let my_data = calculate_average(my_data);`
   * **Idiomatic fix:** Borrow with `&` (`calculate_average(&my_data); log_to_sd_card(&my_data);`).

### 7. Section 2.2 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **How many bytes are physically copied during a move in `--release` mode?**
   * *Answer:* Typically zero—LLVM treats a move as an ownership transfer and reuses the register or stack slot in place.
2. **Why can't `safe_motor.arm()` be called twice in the `DisarmedMotor` state machine?**
   * *Answer:* `arm(self)` takes `self` by value, moving and consuming `safe_motor` so any second call triggers `error[E0382]`.
3. **In what order are local variables vs. struct fields dropped, and when are `Drop` destructors skipped?**
   * *Answer:* Locals drop in **reverse declaration order**; struct fields drop in **declaration order**. `Drop` is skipped on `panic = "abort"`, `core::mem::forget`, and `ManuallyDrop`.

#### Tier B — Predict Compiler Output & Behavior
1. **What exact error code does `rustc` emit when `let b = a;` moves a non-`Copy` struct and the next line reads `a.payload[0]`?**
   * *Answer:* `error[E0382]: use of moved value: \`a\``.
2. **If `let m1 = MotorHBridge::new(1); let m2 = MotorHBridge::new(2);` are created in order, which motor's `Drop` runs first at `}`?**
   * *Answer:* `m2` drops first, then `m1` (reverse declaration order).

#### Tier C — Spot the Hardware Bug in Production Code
```rust
// Firmware compiled with `panic = "abort"` in Cargo.toml
pub fn hover_test() {
    let _motors = MotorHBridge { pin_forward: 9, pin_reverse: 10 };
    let idx = read_untrusted_index();
    let _x = [10_u8, 20][idx]; // Out-of-bounds panic if idx >= 2!
}
```
* *Bug & Fix:* Under `panic = "abort"`, the out-of-bounds panic skips `MotorHBridge::drop()`, leaving the H-bridge spinning at last PWM duty! Fix both: (1) use `.get(idx)` (NASA Rule #5) so indexing never panics, and (2) shut down motor PWMs directly inside `#[panic_handler]`.

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 2.2 (`DisarmedEsc` -> `ArmedEsc` & `TelemetryPipeline`)** in [ch02_ownership_avionics_labs.rs](file:///home/dev/notes/rust/excercises/ch02_ownership_avionics_labs.rs), proving compile-time state transitions without `bool` flags.

---

## 2.3 References and Borrowing: Immutable (`&T`) vs. Mutable (`&mut T`)

Passing ownership from function to function like a hot potato (`let d = f1(d); let d = f2(d);`) is clumsy, and copying buffers wastes RAM (violating NASA Rule #3). Instead, Rust lets subsystems **Borrow** temporary **References** using **`&`**.

### 1. The Physical Intuition

#### Core Mental Model & Intuition: Shared Readers vs. Exclusive Writer

| Borrowing Type | Syntax | Analogy | Allowed Count | Embedded Robotics Use |
| :--- | :--- | :--- | :--- | :--- |
| **Immutable / Shared** | `&T` | **Public Library Book:** Dozens of students read the same book; nobody edits it. | **Unlimited** concurrent `&T` | Telemetry logging, OLED rendering, PID inputs |
| **Mutable / Exclusive** | `&mut T` | **Workshop Wrench:** Only one technician turns the bolt at a time; everyone steps back. | **Exactly ONE** `&mut T` | Calibrating sensors, modifying PWM duty, writing buffers |

#### The Classroom Whiteboard & The Silicon Reality of a Torn Read

```text
┌─────────────────────────────────────────────────────────────┐
│ SCENARIO A: Many Readers (Allowed: `&T`)                    │
│ 5 engineers read numbers off the whiteboard simultaneously. │
├─────────────────────────────────────────────────────────────┤
│ SCENARIO B: One Writer (Allowed: `&mut T`)                  │
│ 1 engineer updates the whiteboard while everyone steps back.│
├─────────────────────────────────────────────────────────────┤
│ SCENARIO C: Reading & Writing Together (FORBIDDEN IN RUST)  │
│ 1 engineer erases/writes while 2 others read at the same    │
│ time — readers see half-erased, corrupted garbage!          │
└─────────────────────────────────────────────────────────────┘
```

In C/C++/Python, Scenario C causes a **Torn Read**: if a sensor thread is halfway through updating `altitude = 199.9_f32` to `200.0_f32` across bus cycles when the motor thread reads it, the motor thread sees a Frankenstein value like `200.9` or `NaN`, cuts throttle, and crashes the drone.

Rust's **Borrow Checker** enforces *"many `&T` OR one `&mut T`, never both"* **100% at compile time**—zero OS mutexes, zero runtime locks, zero CPU overhead.

### 2. Preemptive Syntax Training

#### Syntax & Language Mechanics: `&T`, `&mut T`, `*`, NLL, Reborrowing, and Field Splitting

#### Taking Turns Sequentially vs. Overlapping
You *can* read and write the same variable—just sequentially, never overlapping:

```rust
// ✅ 100% ALLOWED: Taking Turns Sequentially
let mut sensor_reading = 100;

let r1 = &sensor_reading;
defmt::info!("Current reading: {}", *r1); // Turn 1 finishes!

let w1 = &mut sensor_reading;
*w1 = 200; // Turn 2 finishes!

let r2 = &sensor_reading;
defmt::info!("New reading: {}", *r2); // Prints 200
```

```rust
// ❌ COMPILE ERROR: Overlapping at the Exact Same Instant
let mut sensor_reading = 100;
let r1 = &sensor_reading;     // Reader starts looking...
let w1 = &mut sensor_reading; // ❌ Error: cannot borrow as mutable while borrowed as immutable!
defmt::info!("Reading: {}", *r1); // Reader still active here!
```

#### Working with Shared (`&T`) & Mutable (`&mut T`) References
```rust
pub struct BatteryPack {
    pub millivolts: u16,
    pub temperature_celsius: i8,
}

pub fn check_failsafe(battery: &BatteryPack) -> bool {
    battery.millivolts < 3100 // Passes 4-byte address in R0 (`LDRH R1, [R0, #0]`)
}

pub struct ImuCalibration {
    pub gyro_offset_x: i16,
    pub gyro_offset_y: i16,
    pub gyro_offset_z: i16,
}

pub fn calibrate_sensor(cal: &mut ImuCalibration, raw_sample_x: i16) {
    cal.gyro_offset_x = raw_sample_x; // Mutates original SRAM in-place (`STRH R1, [R0, #0]`)
}

pub fn run_checks() {
    let flight_battery = BatteryPack { millivolts: 3850, temperature_celsius: 24 };
    let _is_emergency = check_failsafe(&flight_battery); // Borrowed, NOT moved!

    let mut my_cal = ImuCalibration { gyro_offset_x: 0, gyro_offset_y: 0, gyro_offset_z: 0 };
    calibrate_sensor(&mut my_cal, -14); // `my_cal` must be `mut` to lend `&mut`
}
```

#### Dereferencing: Explicit `*` vs. Auto-Dereferencing (`.`)
1. **Explicit Dereferencing (`*`):** Follows a primitive reference to read/write the underlying RAM cell:
   ```rust
   fn reset_pwm(duty_cycle: &mut u8) {
       let current_val: u8 = *duty_cycle; // Follow address and read value
       *duty_cycle = 0;                   // Write 0 into original RAM cell
   }
   ```
2. **Automatic Dereferencing (`.`):** Unlike C (`motor.speed` vs `motor_ptr->speed`), Rust's `.` operator automatically dereferences through any number of `&` layers:
   ```rust
   struct Motor { speed: u8 }
   let m = Motor { speed: 50 };
   let r1 = &m;
   let r2 = &r1;
   let s = r2.speed; // Auto-derefs `r2` -> `r1` -> `m`!
   ```

#### Non-Lexical Lifetimes (NLL) & Reborrowing (`&mut *`)
> [!IMPORTANT] The Modern NLL Rule
> A borrow does **NOT** last until the closing curly bracket `}`—it **terminates on the very last line where that reference is actually used**.

Because `&mut T` is **not `Copy`** (`§2.6`), assigning `let b = a;` on a `&mut` would move it unless you **reborrow** it (`&mut *` creates a temporary sub-borrow without consuming the original reference; function calls reborrow automatically):

```rust
pub fn configure_sensors(i2c_bus: &mut I2cDriver) {
    let gyro_ref = &mut *i2c_bus; // Reborrow 1: borrows target without moving `i2c_bus`
    gyro_ref.write_register(0x68, 0x1A, 0x03); // `gyro_ref` LAST USED HERE -> borrow ends (NLL)!

    let baro_ref = &mut *i2c_bus; // ✅ Reborrow 2 allowed in modern Rust!
    baro_ref.write_register(0x76, 0xF4, 0x2E);
}
```

#### Disjoint Struct-Field Borrows, `split_at_mut`, and `core::mem::{drop, replace, take}`
* **Disjoint Field & Slice Splitting:** The Borrow Checker tracks individual struct fields separately—borrowing `&mut state.roll` and `&mut state.pitch` simultaneously compiles because they sit at distinct memory offsets. For byte buffers (e.g., simultaneous TX and RX DMA halves), split one slice into two disjoint mutable halves with `let (tx_half, rx_half) = buf.split_at_mut(mid);`.
* **Ending a `Drop` Borrow Early (`core::mem::drop`):** If a driver holds `&mut timer` and implements `Drop`, NLL keeps the borrow alive until `}`. Call `drop(driver);` explicitly to run its destructor and release `timer` early.
* **Swapping Out of `&mut self` (`core::mem::replace` / `take`):** You cannot move a non-`Copy` value out of a `&mut` reference directly (leaving empty memory behind is illegal!). Instead, `core::mem::replace(&mut self.state, NewState)` (or `core::mem::take` when `Default` exists) swaps in a valid replacement and hands you back the old owned value in one safe move.

### 3. Silicon-Level Ground Truth: A Reference Is Simply a Memory Address

> [!NOTE] Hardware Size of `&T`
> * **32-bit MCU** (`STM32`, `RP2040`, `ESP32`): `core::mem::size_of::<&T>()` = **4 bytes**.
> * **64-bit PC** (`x86_64`, Apple Silicon): `core::mem::size_of::<&T>()` = **8 bytes**.

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│ PHYSICAL HARDWARE MEMORY LAYOUT OF A BORROW                                 │
│                                                                             │
│ 1. The Actual Value sits in RAM Stack:                                      │
│    Address: 0x2000_0100   Value: [ Raw IMU Telemetry Struct: 64 Bytes ]     │
│                                                                             │
│ 2. The Reference sits in CPU Register R0:                                   │
│    Register R0 Value: 0x2000_0100  (4-Byte Pointer!)                        │
│                                                                             │
│ Calling `log_sensor(&my_sensor)` executes `MOV R0, SP` (zero 64B copy!).   │
│ Reading through it runs `ADD R0, SP, #16` then `LDR R1, [R0]`.              │
└─────────────────────────────────────────────────────────────────────────────┘
```

### 4. Practical Robotics Case Study: Multi-Subsystem Autonomous Drone Avionics

```rust
pub struct DroneState {
    pub pitch_deg: f32,
    pub roll_deg: f32,
    pub altitude_m: f32,
    pub battery_volts: f32,
}

pub struct MotorThrottles {
    pub front_left: u8,
    pub front_right: u8,
    pub rear_left: u8,
    pub rear_right: u8,
}

pub fn log_blackbox(state: &DroneState) {
    let _alt = state.altitude_m;
    let _volts = state.battery_volts;
}

pub fn is_inverted(state: &DroneState) -> bool {
    // Reject NaN/Inf faults as unsafe alongside >80 deg inversion:
    !state.pitch_deg.is_finite()
        || !state.roll_deg.is_finite()
        || state.pitch_deg.abs() > 80.0_f32
        || state.roll_deg.abs() > 80.0_f32
}

pub fn calculate_flight_mix(state: &DroneState, motors: &mut MotorThrottles) {
    let pitch_trim: i16 = (state.pitch_deg * 2.0_f32) as i16;
    // Use saturating arithmetic so extreme i16::MIN cannot panic/wrap:
    motors.front_left = 150_i16.saturating_sub(pitch_trim).clamp(0, 255) as u8;
    motors.front_right = 150_i16.saturating_sub(pitch_trim).clamp(0, 255) as u8;
    motors.rear_left = 150_i16.saturating_add(pitch_trim).clamp(0, 255) as u8;
    motors.rear_right = 150_i16.saturating_add(pitch_trim).clamp(0, 255) as u8;
}

pub fn run_avionics_cycle() {
    let current_state = DroneState {
        pitch_deg: 5.2,
        roll_deg: -1.4,
        altitude_m: 12.8,
        battery_volts: 11.8,
    };

    let mut current_motors = MotorThrottles {
        front_left: 0,
        front_right: 0,
        rear_left: 0,
        rear_right: 0,
    };

    log_blackbox(&current_state);
    if is_inverted(&current_state) {
        return;
    }

    // Simultaneous read-only borrow of `current_state` + exclusive write borrow of `current_motors`
    calculate_flight_mix(&current_state, &mut current_motors);
}
```

#### Code Walkthrough
* **`DroneState` (16 B) & `MotorThrottles` (4 B):** Both stay on the stack ($4 \times 4\text{ B}$ and $4 \times 1\text{ B}$) with zero heap allocation.
* **`log_blackbox` & `is_inverted`:** Receive a 4-byte `&DroneState` address in `R0` without copying 16 bytes.
* **`calculate_flight_mix`:** Proves `&current_state` and `&mut current_motors` point to separate stack slots, mutating motor duties directly in RAM while guarding against `NaN` and `i16::MIN` overflow.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Passing structs by value (burning stack copies), cloning buffers to appease the borrow checker, or omitting `.is_finite()` / `.saturating_*` guards inside `&mut` updaters.
> * **Senior Production Standard:** Pass read-only telemetry as `&T` (4-byte register pointer), split DMA buffers with `.split_at_mut()`, swap non-`Copy` states with `core::mem::replace`/`take`, and use NLL + `.is_finite()`/`.saturating_*` in every flight mixer.

### 5. Multi-Language Contrast Matrix: Pointers and References

| Dimension | Python | Java | C / C++ | Rust |
| :--- | :--- | :--- | :--- | :--- |
| **Pointer Syntax** | Implicit (all objects are refs) | Implicit (all objects are refs) | Explicit (`int*`, `&x`) | **Explicit (`&x`, `&mut x`)** |
| **Can Reference Be Null?** | `None` can be passed | `null` (`NullPointerException`) | `NULL` / `nullptr` | **NEVER NULL** |
| **Can Reference Dangle?** | No (GC) | No (GC) | **YES! Constant danger** | **IMPOSSIBLE at compile time** |
| **Data Race Prevention** | Python GIL (slows CPU) | JVM monitors / locks | None (Undefined Behavior) | **Guaranteed at compile time** |
| **Memory Overhead** | 28+ bytes per object | 16+ bytes object header | 4 bytes (Raw Address) | **4 bytes (Raw Address, Zero Overhead)** |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics: The 5 Borrowing Landmines

#### Landmine 1: The Dangling Reference (`E0106` / `E0515`)
```rust
// ❌ COMPILE ERROR (`E0106` / `E0515`):
fn get_sensor_voltage() -> &f32 {
    let voltage: f32 = 3.3;
    &voltage // `voltage` dies at `}`!
}
```
* In C this compiles silently and points to dead stack memory; in Rust, **return `f32` by value**.

#### Landmine 2: Mutating While an Immutable Borrow Exists (`E0502`)
```rust
let mut packet_buffer: [u8; 4] = [1, 2, 3, 4];
let slice_ref = &packet_buffer[0..2];
packet_buffer[0] = 99; // ❌ COMPILE ERROR! Cannot mutate while borrowed!
defmt::info!("First byte: {}", slice_ref[0]);
```
* **Fix:** Finish using `slice_ref` before mutating `packet_buffer`.

#### Landmine 3: Two Simultaneous Mutable References (`E0499`)
```rust
let mut motor_timer = TimerPeripheral::new();
let driver_left = &mut motor_timer;
let driver_right = &mut motor_timer; // ❌ COMPILE ERROR (`E0499`)!
driver_left.set_frequency(20_000);
driver_right.set_frequency(10_000);
```
* **Fix (Sequential Borrows via NLL):** Finish `driver_left` before borrowing `driver_right`.
  > [!NOTE] Compiler Safety vs. Hardware Reality
  > Sequential borrows are **memory-safe**, but in hardware `driver_right` still overwrites the timer frequency to `10,000 Hz`! Track shared physical peripherals carefully.

#### Landmine 4: Moving Ownership While a Borrow Is Active (`E0505`)
```rust
let packet = TelemetryPacket { payload: [0; 64] };
let ref_inspect = &packet;
transmit_radio(packet); // ❌ COMPILE ERROR! Cannot move out while borrowed!
defmt::info!("Inspect: {}", ref_inspect.payload[0]);
```

#### Landmine 5: The Interrupt / ISR Concurrency Trap (Preview: Chapter 14)
```rust
static mut SENSOR_STATE: (u32, u32) = (0, 0);
#[unsafe(no_mangle)] // Rust 2024 requires `unsafe(...)` on `no_mangle`
pub extern "C" fn TIM2_IRQHandler() {
    // ⚠️ If main thread is mid-read when this fires, it reads torn/racy state!
}
```
* Regular `&` and `&mut` assume single-thread execution. Share data with ISRs using **Atomics (`core::sync::atomic`)** or **Critical Sections** (Chapter 14).

### 7. Section 2.3 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **On a 32-bit MCU, how many bytes travel in `R0` when calling `log_blackbox(&drone_state)` on a 64-byte struct?**
   * *Answer:* `4 bytes` (the stack address), avoiding a `64`-byte copy.
2. **Why does sequential `&r1` followed by `&mut w1` compile if `&T` and `&mut T` cannot coexist?**
   * *Answer:* Under **NLL**, `r1`'s borrow ends on the last line `r1` is used, before `w1` starts.
3. **Why does `core::mem::replace(&mut self.state, NewState)` succeed where `let old = self.state;` fails?**
   * *Answer:* Moving out of `&mut` would leave uninitialized memory behind; `replace` atomically swaps in a valid `NewState` and returns the old owned value.

#### Tier B — Predict Compiler Output & Behavior
1. **Why does `let (tx, rx) = dma_buf.split_at_mut(32);` allow simultaneous `&mut [u8]` access while `&mut dma_buf[0..32]` + `&mut dma_buf[32..64]` fails?**
   * *Answer:* The compiler cannot prove arbitrary slice index expressions are disjoint at compile time; `split_at_mut` encapsulates disjoint pointer arithmetic safely and returns two non-overlapping `&mut [u8]` slices.
2. **What happens in `calculate_flight_mix` if `pitch_deg = -20_000.0_f32` (`pitch_trim = i16::MIN`) and you write `150_i16 - pitch_trim` instead of `150_i16.saturating_sub(pitch_trim)`?**
   * *Answer:* `150_i16 - (-32_768)` overflows `i16` (`+32_918 > +32_767`), panicking in debug or wrapping negative in `--release`.

#### Tier C — Spot the Hardware Bug in Production Code
```rust
pub fn split_dma_halves(buf: &mut [u8; 64]) -> (&mut [u8], &mut [u8]) {
    let tx = &mut buf[0..32];
    let rx = &mut buf[32..64]; // ❌ Fails E0499!
    (tx, rx)
}
```
* *Bug & Fix:* `rustc` tracks borrows at the whole-slice level for `buf[..]`, triggering `error[E0499]` (cannot borrow `buf` as mutable more than once). Fix: `buf.split_at_mut(32)`.

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 2.3 (`is_inverted`, `calculate_flight_mix`, & `split_dma_packet`)** in [ch02_ownership_avionics_labs.rs](file:///home/dev/notes/rust/excercises/ch02_ownership_avionics_labs.rs), testing `f32::NAN`, `i16::MIN` saturation, and zero-copy `split_at_mut`.

---

## 2.4 Aliasing XOR Mutability: Guaranteeing Single Hardware Access

In systems engineering, **The Equation of Destruction** is:

$$\mathbf{Aliasing} + \mathbf{Mutability} = \mathbf{Catastrophe}$$

* **Aliasing:** Two or more pointers/names pointing to the same physical RAM or peripheral register.
* **Mutability:** Permission to overwrite that location.

Combined, they cause **data races**, **short-circuited GPIO pins**, and **iterator invalidation**. Rust prevents this with **The XOR Rule**.

### 1. The Physical Intuition

#### Core Mental Model & Intuition: The Digital Logic XOR Gate (`^`)

An **XOR** gate outputs `1` (TRUE) if and only if its two inputs differ:

| Aliasing (Shared?) | Mutability (Write?) | Result in Rust |
| :--- | :--- | :--- |
| **YES** (Multiple refs) | **NO** (Read-only) | ✅ **ALLOWED (`&T`)** |
| **NO** (Single ref) | **YES** (Read-Write) | ✅ **ALLOWED (`&mut T`)** |
| **NO** (Zero refs) | **NO** (Unused) | ✅ **ALLOWED (Dormant)** |
| **YES** (Multiple refs) | **YES** (Read-Write) | ❌ **FORBIDDEN AT COMPILE TIME** |

Many eyes looking (`&T`) $\rightarrow$ nobody touches. One pen writing (`&mut T`) $\rightarrow$ nobody else looks.

### 2. Preemptive Syntax Training

#### Syntax & Language Mechanics: Peripheral Singletons & Shared Buses (Preview: Chapters 11 & 14)

#### How Embedded Rust Prevents Pin Aliasing: The Peripheral Singleton (`Peripherals::take()`)
Embedded Rust wraps MMIO registers in a single-use **Singleton** (`Peripherals`) claimed once via `take()`, then destructures ports into independent pin owners via `.split()`:

```rust
use core::sync::atomic::{AtomicBool, Ordering};

pub struct Peripherals {
    pub GPIOA: GpioPortA,
    pub USART1: Usart1,
    pub TIM2: Timer2,
}

// AtomicBool avoids `static mut` ISR data races and Rust 2024 `static_mut_refs`:
static PERIPHERALS_TAKEN: AtomicBool = AtomicBool::new(false);

impl Peripherals {
    /// Hardware Gateway: Succeeds ONCE! (Zero `unsafe` — atomic swap across interrupts)
    pub fn take() -> Option<Self> {
        if PERIPHERALS_TAKEN.swap(true, Ordering::AcqRel) {
            None // Already claimed!
        } else {
            Some(Peripherals { /* ... */ })
        }
    }
}

fn init_hardware() {
    // NASA Rule #7: Avoid `.unwrap()` (panics on `None`); handle with `let ... else` or `match`:
    let Some(dp) = pac::Peripherals::take() else {
        return;
    };
    let gpioa = dp.GPIOA.split();

    // `gpioa.pa5` moves into `echo_pin` (exclusive owner of Pin 5):
    let echo_pin = gpioa.pa5.into_floating_input();

    // ❌ COMPILE ERROR (`E0382`): use of moved value: `gpioa.pa5`!
    // let motor_pin = gpioa.pa5.into_push_pull_output();
}
```

#### Syntax Demystification Guide: Deconstructing `Peripherals::take()` (Preview: Chapters 4, 5 & 11)
1. **Uppercase Struct Fields (`GPIOA`, `USART1`, `TIM2`):** Follow `pub field_name: DataType`; uppercase names match microcontroller datasheet acronyms (`GpioPortA`, `Usart1`, `Timer2`).
2. **`Option<Self>` & `Some()`:** Rust has **no `null`** (`NullPointerException`), using `pub enum Option<T> { Some(T), None }` instead. `Self` means `Peripherals`.
3. **`AtomicBool::swap` vs. `static mut`:** Legacy C-style examples used `static mut PERIPHERALS_TAKEN` inside `unsafe { ... }`, which is racy under interrupts and restricted by Rust 2024's `static_mut_refs` hard error; `AtomicBool` (or a `critical-section` on Cortex-M0 without hardware atomics) guarantees single-claim safety cleanly.
4. **The Golden Ticket Booth Analogy:** Call 1 atomically swaps `false -> true` and returns `Some(Peripherals)`. Call 2 sees the previous value `true` and returns `None`.
5. **Deconstructing `let Some(dp) = pac::Peripherals::take() else { ... }` & `.split()`:**
   * **`::` vs. `.`:** `::` separates namespaces/types (`pac::Peripherals`, `Peripherals::take()`); `.` accesses instance fields/methods (`dp.GPIOA`).
   * **`pac`:** **Peripheral Access Crate**—auto-generated silicon register phonebook.
   * **`let ... else` vs. `.unwrap()`:** Opening `Option` with `.unwrap()` panics on `None` (violating NASA Rule #7); `let Some(dp) = ... else { return; };` handles `None` safely (taught in full in Chapter 5).
   * **`.split()`:** Chops one 32-bit `GPIOA` port register into 16 independent pin variables (`pa0`–`pa15`).
6. **`pub` and `static`:** Everything in Rust is **private by default** (`pub` exposes it); `static` lives at a fixed RAM/Flash address for the entire power-on session.

#### The Shared Bus Dilemma: When Hardware Must Be Shared (`I2C1`)
```text
The Hardware Reality:
                        ┌───► MPU6050 Accelerometer (Address 0x68)
[ I2C1 Bus Peripheral ] ┼───► BMP280 Barometer      (Address 0x76)
                        └───► SSD1306 OLED Display  (Address 0x3C)
```
Two patterns share one bus safely:
1. **Sequential Borrows (NLL):** Pass `&mut i2c` to one driver at a time; each borrow ends on the line it finishes:
   ```rust
   pub fn poll_all_sensors(i2c: &mut I2cBus, accel: &mut Mpu6050Driver, baro: &mut Bmp280Driver) {
       accel.read_gyro(i2c);    // `i2c` released at end of line
       baro.read_pressure(i2c); // `i2c` borrowed again
   }
   ```
2. **`Cell` / `RefCell` or `embedded-hal-bus` (Interior Mutability — Preview: Chapter 14):**
   * **`UnsafeCell<T>`** is the **only** legal primitive in Rust that allows mutating data behind a shared `&` reference (everything else builds on it).
   * **`Cell<T>` (Zero-Panic, Zero-Overhead):** Best for `Copy` flags, counters, and calibration values (`let count = Cell::new(0_u32); count.set(count.get() + 1);`)—copies values in/out with **zero runtime borrow flags and zero panic risk** (NASA Rule #5).
   * **`RefCell<T>` / `embedded_hal_bus::i2c::RefCellDevice`:** Wraps non-`Copy` buses like `&RefCell<I2cBus>` and checks borrows dynamically at runtime (`.borrow_mut()` **panics** on overlap; `.try_borrow_mut()` returns a `Result`).

### 3. Silicon-Level Ground Truth: Pin Short-Circuits & LLVM `noalias`

#### 1. The C Hardware Catastrophe (`0x4002_0000`)
Microcontroller pins are controlled via **Memory-Mapped I/O (MMIO)** registers (`0x4002_0000` `GPIOA_MODER`, `0x4002_0014` `GPIOA_ODR`). In C, any file can fabricate a raw pointer to `0x4002_0000`:

```c
// Subsystem 1: Ultrasonic Sensor (Needs PA5 as INPUT)
void ultrasonic_init() {
    volatile uint32_t *gpioa_moder = (uint32_t *)0x40020000;
    *gpioa_moder &= ~(0x3 << 10); // Set PA5 as INPUT
}

// Subsystem 2: Motor Driver (Needs PA5 as OUTPUT)
void motor_driver_init() {
    volatile uint32_t *gpioa_moder = (uint32_t *)0x40020000; // ALIASED POINTER!
    *gpioa_moder |= (0x1 << 10);  // Set PA5 as OUTPUT (3.3V)
}
```

Both compile with zero warnings. In silicon, the motor driver drives `PA5` to `3.3 V` while the ultrasonic echo pulls it to Ground—**current surges and the pin fries!**

#### 2. The LLVM Optimizer Superpower: The `noalias` Secret
In C, `void accumulate(const int *factor, int *accumulator)` cannot assume `factor` and `accumulator` are disjoint, so the CPU must **reload `*factor` from RAM twice** in case writing `*accumulator` changed `*factor`.

In Rust:
```rust
pub fn accumulate(factor: &i32, accumulator: &mut i32) {
    *accumulator += *factor;
    *accumulator += *factor;
}
```
Aliasing XOR Mutability proves `factor` and `accumulator` **cannot overlap**. `rustc` emits LLVM's **`noalias`** attribute, so the CPU loads `*factor` into `R0` **once**, doubles it in a register, and writes once!

### 4. Practical Robotics Case Study: Two Subsystems Competing for Timer `TIM3`

A Wheel Encoder needs `TIM3` for odometry (`reload = 0xFFFF`), while a Buzzer Alarm wants `TIM3` for a 2 kHz tone (`reload = 42000`).

> [!NOTE] Syntax Preview (§2.5 Lifetimes)
> `WheelEncoderDriver<'a>` uses `<'a>` to tie the struct's `&mut` borrow to `physical_timer3`'s scope—explained in full in **§2.5**.

```rust
pub struct HardwareTimer3 {
    pub counter: u32,
    pub reload: u32,
    pub is_enabled: bool,
}

pub struct WheelEncoderDriver<'a> {
    timer: &'a mut HardwareTimer3,
    total_ticks: u32,
}

impl<'a> WheelEncoderDriver<'a> {
    pub fn new(timer: &'a mut HardwareTimer3) -> Self {
        timer.reload = 0xFFFF;
        timer.is_enabled = true;
        WheelEncoderDriver { timer, total_ticks: 0 }
    }

    pub fn update_odometry(&mut self) -> u32 {
        let current_count = self.timer.counter;
        self.total_ticks = self.total_ticks.saturating_add(current_count);
        self.timer.counter = 0;
        self.total_ticks
    }
}

pub struct BuzzerDriver<'a> {
    timer: &'a mut HardwareTimer3,
}

impl<'a> BuzzerDriver<'a> {
    pub fn new(timer: &'a mut HardwareTimer3) -> Self {
        timer.reload = 42000;
        timer.is_enabled = true;
        BuzzerDriver { timer }
    }

    pub fn beep(&mut self) {}
}

pub fn run_robot_chassis() {
    let mut physical_timer3 = HardwareTimer3 {
        counter: 0,
        reload: 0xFFFF,
        is_enabled: false,
    };

    let mut odometry = WheelEncoderDriver::new(&mut physical_timer3);

    // ❌ COMPILATION FAILS IMMEDIATELY (`error[E0499]`) while `odometry` is still used below:
    // let mut buzzer = BuzzerDriver::new(&mut physical_timer3);
    // buzzer.beep();

    let distance = odometry.update_odometry();
    defmt::info!("Traveled ticks: {}", distance);
}
```

#### Code Walkthrough
* **`HardwareTimer3`:** Models 12 bytes of `TIM3` silicon registers.
* **`WheelEncoderDriver<'a>`:** Claims `&'a mut HardwareTimer3`, sets `reload = 0xFFFF`, and safely accumulates ticks via `.saturating_add()`.
* **Compile-Time Conflict Prevention:** Uncommenting `BuzzerDriver::new(&mut physical_timer3)` triggers `error[E0499]` because `odometry` is still active at `update_odometry()`—proving `TIM3` cannot serve both subsystems simultaneously.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Sharing hardware via `static mut`, wrapping everything in `RefCell::borrow_mut()` (runtime panic hazard), or calling `.unwrap()` on `Peripherals::take()`.
> * **Senior Production Standard:** Claim peripherals once via `.take()` + `.split()` with `let ... else` / `Result`; use sequential `&mut` borrows (NLL) for same-thread shared buses; use zero-panic `Cell<T>` for `Copy` flags/counters and `.try_borrow_mut()` if `RefCell` is ever needed.

### 5. Multi-Language Contrast Matrix: Aliasing and Mutability Controls

| Language | Aliasing Rule | Mutability Control | Consequence in Hardware |
| :--- | :--- | :--- | :--- |
| **Python** | Unrestricted (all objects aliased) | Everything mutable by default | Race conditions, runtime list corruption |
| **Java** | Unrestricted (all objects aliased) | `final` freezes pointer only | `ConcurrentModificationException`, data races |
| **C / C++** | Unrestricted raw pointers | `const` removable via `const_cast` | Hardware register conflicts, silent memory bugs |
| **Rust** | **Strict XOR (`&T` XOR `&mut T`)** | **Enforced strictly by compiler** | **Zero hardware conflicts, zero races, `noalias` speed** |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

1. **Iterator Invalidation (`error[E0506]`):** Modifying a Python list or C++ `std::vector` mid-iteration corrupts memory. Rust halts it at compile time:
   ```rust
   let mut sensor_queue: [u8; 4] = [10, 20, 30, 40];
   for reading in &sensor_queue { // Shared borrow `&` active
       if *reading == 20 {
           // sensor_queue[0] = 99; // ❌ COMPILE ERROR (`E0506`)!
       }
   }
   ```
   ```text
   error[E0506]: cannot assign to `sensor_queue[_]` because it is borrowed
    --> src/main.rs:4:9
     |
   2 | for reading in &sensor_queue {
     |                ------------- immutable borrow occurs here
   3 |     if *reading == 20 {
   4 |         sensor_queue[0] = 99;
     |         ^^^^^^^^^^^^^^^^^^^^ assignment to borrowed `sensor_queue` occurs here
   ```
2. **Simultaneous Mutable Drivers (`error[E0499]`):** Binding two drivers with `&mut` to the same peripheral concurrently fails immediately at compile time.

### 7. Section 2.4 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **How does `dp.GPIOA.split()` prevent two drivers from shorting Pin `PA5`?**
   * *Answer:* `.split()` produces 16 distinct pin owners (`pa0`–`pa15`); once `pa5` moves into `echo_pin`, any second driver trying to claim `pa5` fails with `E0382`.
2. **Why does Rust's `noalias` rule generate faster ARM code than C pointers?**
   * *Answer:* Proving `&T` and `&mut T` cannot alias lets LLVM keep `*factor` cached in a CPU register instead of reloading it from RAM after every write.
3. **Why is `Cell<T>` safer than `RefCell<T>` for `Copy` counters/flags in NASA Rule #5 firmware?**
   * *Answer:* `Cell<T>` copies values in/out with zero runtime borrow flags and **cannot panic**, whereas `RefCell::borrow_mut()` panics on overlapping borrows.

#### Tier B — Predict Compiler Output & Assembly
1. **What exact error code does `rustc` emit if you uncomment `BuzzerDriver::new(&mut physical_timer3)` before `odometry.update_odometry()`?**
   * *Answer:* `error[E0499]: cannot borrow \`physical_timer3\` as mutable more than once at a time`.
2. **In `accumulate(factor: &i32, accumulator: &mut i32)`, why does Rust emit 1 `LDR` of `*factor` while C emits 2 `LDR`s?**
   * *Answer:* Rust emits LLVM `noalias` on `&i32` and `&mut i32`, proving writing `*accumulator` cannot modify `*factor`; C must assume pointers might alias and reload `*factor`.

#### Tier C — Spot the Hardware Bug in Production Code
```rust
use core::cell::RefCell;
pub fn poll_twice(bus: &RefCell<u8>) {
    let _a = bus.borrow_mut();
    let _b = bus.borrow_mut(); // Compiles with zero warnings!
}
```
* *Bug & Fix:* `RefCell::borrow_mut()` defers Aliasing XOR Mutability checks to runtime and **panics** (`already mutably borrowed`) on the second line, crashing flight firmware! Fix: pass `&mut` sequentially via NLL, or use `.try_borrow_mut()` returning `Result` if dynamic borrowing is unavoidable.

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 2.4 (`Peripherals::take()` Atomic Singleton & `Cell` Telemetry Counter)** in [ch02_ownership_avionics_labs.rs](file:///home/dev/notes/rust/excercises/ch02_ownership_avionics_labs.rs), testing double-`take()` rejection (`None`) and zero-panic `Cell` updates.

---

## 2.5 Lifetimes Demystified: Static Data vs. Stack Data

### 1. The Physical Intuition

#### Core Mental Model & Intuition: Why Lifetimes Exist

#### The Story of the Toy on the Table (Dangling Pointers)

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                    THE TOY AND THE FINGER MENTAL MODEL                      │
├─────────────────────────────────────────────────────────────────────────────┤
│  SCENE 1: An ordinary toy placed on the table                               │
│  {                                                                          │
│      let robot = "Toy Robot"; // Put your toy on the classroom table.       │
│  } // 🔔 School bell rings! Pack up your toy and take it home!              │
│                                                                             │
│  SCENE 2: Pointing a finger (A Reference `&`)                               │
│  {                                                                          │
│      let robot = "Toy Robot";                                               │
│      let finger = &robot; // Timmy points: "Look at that toy!"              │
│  } // Safe while the toy is still on the table.                             │
│                                                                             │
│  SCENE 3: THE DISASTER (The Dangling Pointer Monster!)                      │
│  let finger;                                                                │
│  {                                                                          │
│      let robot = "Toy Robot";                                               │
│      finger = &robot;         // Timmy points at it.                        │
│  } // 🔔 BELL RINGS! Toy goes home! Table is empty!                         │
│  defmt::info!("Timmy is pointing at: {}", finger); // 😱 CATASTROPHE!       │
└─────────────────────────────────────────────────────────────────────────────┘
```

```text
error[E0597]: `robot` does not live long enough
 --> src/main.rs:4:14
  |
4 |     finger = &robot;
  |              ^^^^^^ borrowed value does not live long enough
5 | }
  | - `robot` dropped here while still borrowed
6 | defmt::info!("Timmy is pointing at: {}", finger);
  |                                          ------ borrow later used here
```

Pointing a finger at something already destroyed is a **Dangling Pointer (Use-After-Free)**. Lifetimes ensure **the pointing finger (`&`) NEVER outlives the toy**.

> [!IMPORTANT] The Golden Rule: Lifetimes Do NOT Keep Data Alive!
> Adding `'a` or `'static` does **NOT** extend how long data lives in RAM—lifetimes are **descriptive, not prescriptive**. Like a **parking pass expiration stamp** on a weekend rental car (Fri 5 PM–Sun 5 PM), `'a` does not extend your rental; it just stops you from using the pass on Monday.

#### The Story of the Two Library Books (Why `rustc` Needs Your Help)
Suppose Book 1 must be returned in **3 days**, and Book 2 in **1 year**:

```rust
// ❌ `error[E0106]: missing lifetime specifier` (which input's expiration applies?)
// fn pick_thickest_book(book1: &str, book2: &str) -> &str { ... }

// ✅ Tying them together with `'a`:
fn pick_thickest_book<'a>(book1: &'a str, book2: &'a str) -> &'a str {
    if book1.len() > book2.len() { book1 } else { book2 }
}
```

This tells the compiler: *"Give the returned reference `'a`, the **shorter** of the two input lifetimes (3 days)."*

```text
Visualizing the Lifetime Intersection:
Book 1 Lifetime (3 days): ├─────────────────────────┤ (Shorter Scope)
Book 2 Lifetime (1 year): ├─────────────────────────────────────────────┤ (Longer Scope)
                                                    ▼
Returned Reference ('a):  ├─────────────────────────┤ (Guaranteed Safe Window: 3 days)
```

### 2. Preemptive Syntax Training

#### Syntax & Language Mechanics: `'a`, `'static`, Structs, `impl<'a>`, and Elision

#### Deconstructing `'a` Syntax
```text
fn pick_primary<'a>(x: &'a u16, y: &'a u16) -> &'a u16
                │      ││          ││          ││
                │      │└─ tag 'a  │└─ tag 'a  │└─ tag 'a (same expiration!)
                │      └─ & ref    └─ & ref    └─ & ref
                └─ Generic Lifetime Declaration: "This function uses label 'a"
```
1. **Apostrophe (`'`):** Marks a **Time Label (Lifetime)**, not a variable or type.
2. **Name (`a`):** Arbitrary like $x$ in math (`'a`, `'b`, or descriptive like `'buffer`).
3. **Angle Brackets (`<'a>`):** Declares the lifetime parameter on the function or `impl`, just like generic `<T>`.
4. **`&'a u16`:** *"A borrowed reference to a `u16`, stamped with lifetime `'a`."*

#### `'static` (The Stone Statue on the Mountain)
```rust
let banner: &'static str = "WELCOME TO ROBOT OS";
```
Like a stone statue carved into a mountain, string literals live permanently in microcontroller **NOR Flash (`.rodata`)** for the entire power-on life of the chip—so references to them have the **`'static`** lifetime.

#### Structs & `impl<'a>` (The Backpack & Dog Leash Analogy)
If a `struct` holds a reference (`&`), it **must** declare a lifetime parameter so the "backpack" (`TelemetryPacket<'a>`) cannot outlive the "live dog" (buffer in RAM). Note that `impl<'a>` declares `'a` for the `impl` block, and `TelemetryPacket<'a>` applies it:

```rust
pub struct TelemetryPacket<'a> {
    pub payload: &'a [u8], // Borrows data owned elsewhere!
    pub channel: u8,
}

impl<'a> TelemetryPacket<'a> {
    pub fn first_byte(&self) -> Option<u8> {
        self.payload.first().copied()
    }
}
```

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│                      THE BACKPACK AND DOG LEASH ANALOGY                     │
├─────────────────────────────────────────────────────────────────────────────┤
│   [ The Live Dog (Buffer) ] ◄────────── Physical data sitting in memory     │
│              ▲                                                              │
│              │  (Leash / Borrow: &'a [u8])                                  │
│              ▼                                                              │
│   [ The Backpack (Struct) ] ◄────────── TelemetryPacket<'a>                 │
│                                                                             │
│   • If the dog leaves (buffer drops), the backpack would hold a leash to    │
│     empty air! `<'a>` proves the backpack dies before the dog.              │
└─────────────────────────────────────────────────────────────────────────────┘
```

#### The Three Lifetime Elision Rules (Why You Rarely Write `'a`)

| Rule | When It Applies | Written By You | Seen By `rustc` |
| :--- | :--- | :--- | :--- |
| **Rule 1** | Each input reference gets its own tag | `fn compare(a: &u8, b: &u8)` | `fn compare<'a, 'b>(a: &'a u8, b: &'b u8)` |
| **Rule 2** | Exactly **one** input lifetime → assigned to all outputs | `fn get_first(buf: &[u8]) -> &u8` | `fn get_first<'a>(buf: &'a [u8]) -> &'a u8` |
| **Rule 3** | One input is `&self` / `&mut self` → `self`'s lifetime goes to all outputs | `fn name(&self, id: &u8) -> &str` | `fn name<'a, 'b>(&'a self, id: &'b u8) -> &'a str` |

> **Summary:** Write `'a` manually **only** when a function has multiple input references, a returned reference, and **no `self`** (like *Two Library Books*)—or when a struct holds references.

### 3. Silicon-Level Ground Truth: Flash (`'static`), Stack (`'a`), C Bugs, and DMA

#### 1. Physical Memory Lifetimes in Microcontroller Silicon
*(Referencing `§2.1`'s full SRAM diagram:)*
* **Flash ROM (`0x0800_0000` — `.text`, `.rodata`):** Trapped electrons, non-volatile, read-only (string literals, lookup tables, motor curves) $\rightarrow$ **`&'static`**.
* **Static SRAM (`0x2000_0000` — `.data`, `.bss`):** Initialized by `cortex-m-rt` at boot, fixed address until power-off $\rightarrow$ **`&'static`**.
* **Stack (`SP` / `R13`):** Ephemeral frames popped on function return and overwritten by the next call/ISR $\rightarrow$ **local lifetimes (`'a`)**.

#### 2. The Deadly Embedded C Landmine: Returning a Stack Reference
```c
uint16_t* read_imu_pitch(void) {
    uint16_t sensor_pitch = 45; // Stored in temporary stack frame
    return &sensor_pitch;       // ❌ RETURNING POINTER TO DEAD STACK FRAME!
}

void calculate_motor_thrust(void) {
    uint16_t motor_power = 9500; // Overwrites the EXACT SAME SRAM address!
}

int main(void) {
    uint16_t *pitch_ptr = read_imu_pitch(); // Points to dead 0x2001_FFE0
    calculate_motor_thrust();               // Writes 9500 to 0x2001_FFE0!
    if (*pitch_ptr > 90) { /* Flight computer thinks drone flipped -> CRASH! */ }
    return 0;
}
```
```text
The Silicon Hardware Memory Trace:
  Step 1: `read_imu_pitch()`         -> SP = 0x2001_FFE0 = 45. Returns 0x2001_FFE0.
  Step 2: `read_imu_pitch()` returns -> SP pops to 0x2001_FFF0. 0x2001_FFE0 is abandoned.
  Step 3: `calculate_motor_thrust()` -> SP drops to 0x2001_FFE0, writes 9500!
  Step 4: `main()` reads `*pitch_ptr`-> Gets 9500 instead of 45! Zero C warnings!
```

In Rust, `rustc` refuses to build this:
```rust
fn read_imu_pitch<'a>() -> &'a u16 {
    let sensor_pitch: u16 = 45;
    &sensor_pitch // ❌ error[E0515]: cannot return value referencing local variable `sensor_pitch`
}
```
*(Without `<'a>`, `rustc` rejects the signature even earlier with `error[E0106]: missing lifetime specifier`.)*

#### 3. The Background DMA Hardware Hazard (Preview: Chapter 21 Embassy)
**DMA (Direct Memory Access)** transfers data between SRAM and peripherals in the background without the CPU—creating the **DMA Stack Race**:

```text
CPU TIMELINE:
  Cycle 100: `transmit_status()` creates stack `let buf = [0xAA, 0xBB];`
  Cycle 120: CPU points UART DMA register to `&buf` and starts DMA.
  Cycle 140: Function returns; SP pops -> `buf` is DEALLOCATED IN SRAM!

DMA ENGINE TIMELINE:
  Cycle 250: DMA sends Byte 1 (`0xAA`).
  Cycle 500: CPU calls `calculate_motor_velocity()`, overwriting `buf`!
  Cycle 600: DMA sends corrupted motor velocity bytes over radio!
```

Non-async Embedded Rust DMA HALs (`stm32f4xx-hal`) and spawned background tasks prevent this by requiring `'static` buffers:
```rust
pub fn start_dma_write(buffer: &'static [u8]) -> Result<(), Error>;
```
Passing a local stack array fails at compile time (`error[E0597]: 'local_stack_buf' does not live long enough`), forcing you to use static SRAM (`static_cell`). *(Async HALs like **Embassy** in Chapter 21 allow `&[u8]` across `.await` because `Future::drop` aborts DMA, while spawned background tasks still require `'static` via `static_cell`.)*

> [!WARNING] Cortex-M7 / `STM32H7` D-Cache Coherency Trap
> On MCUs with a CPU Data Cache (like `STM32H7` / Cortex-M7), the CPU reads/writes through fast **D-Cache** while DMA reads/writes directly to **SRAM** behind the CPU's back. Even with a `'static` buffer, the CPU can read stale cached bytes unless you clean/invalidate cache lines (`SCB`) or place DMA buffers in a non-cacheable SRAM region!

### 4. Practical Robotics Case Study: Zero-Copy Radio Packet Parser

*(Previews **Chapter 3.1/3.5** `&[u8]` fat pointers & `from_le_bytes`, **Chapter 4.4** `if let`, and **Chapter 5/7** `Option` & `.try_into().ok()?`.)*

```rust
#![no_std]

/// Lifetime `'a` guarantees this frame cannot outlive the raw radio buffer!
pub struct TelemetryFrame<'a> {
    pub packet_id: u8,
    pub payload: &'a [u8], // Zero-copy slice into SRAM receiver buffer!
    pub checksum: u16,
}

impl<'a> TelemetryFrame<'a> {
    pub fn parse(raw_memory: &'a [u8]) -> Option<TelemetryFrame<'a>> {
        // Minimum packet: [Header: 0x55] [ID: 1B] [Len: 1B] [CRC16: 2B] = 5 bytes
        if raw_memory.len() < 5 || raw_memory[0] != 0x55 {
            return None;
        }

        let packet_id = raw_memory[1];
        let payload_len = raw_memory[2] as usize;

        if raw_memory.len() < 3 + payload_len + 2 {
            return None;
        }

        // ZERO-COPY SLICE: Points directly into `raw_memory`!
        let payload = &raw_memory[3..3 + payload_len];
        let crc_offset = 3 + payload_len;
        let checksum = u16::from_le_bytes(
            raw_memory[crc_offset..crc_offset + 2].try_into().ok()?
        );

        Some(TelemetryFrame { packet_id, payload, checksum })
    }
}

pub fn handle_radio_interrupt() {
    let radio_dma_sram: [u8; 9] = [
        0x55, 0x01, 0x04,       // Sync, ID, Len
        0x10, 0x20, 0x30, 0x40, // 4-byte IMU Payload
        0xEF, 0xBE              // CRC16 (0xBEEF little-endian)
    ];

    if let Some(frame) = TelemetryFrame::parse(&radio_dma_sram) {
        let _first_byte = frame.payload[0];
    }
}
```

```text
Physical Memory Layout of the Zero-Copy Parser:

SRAM Address Space (radio_dma_sram):
0x2000_1000: [ 0x55 ]  Sync Header
0x2000_1001: [ 0x01 ]  Packet ID
0x2000_1002: [ 0x04 ]  Payload Length
0x2000_1003: [ 0x10 ] ◄──┐
0x2000_1004: [ 0x20 ]    │  `frame.payload` is a 2-word fat pointer on the CPU:
0x2000_1005: [ 0x30 ]    ├── Pointer = 0x2000_1003
0x2000_1006: [ 0x40 ] ◄──┘  Length  = 4
0x2000_1007: [ 0xEF ]  CRC Low Byte
0x2000_1008: [ 0xBE ]  CRC High Byte
```

#### Code Walkthrough
* **`TelemetryFrame<'a>`:** 12-byte struct on 32-bit ARM (`&[u8]` is an 8-byte fat pointer + `u8` + `u16` + 1B padding); `'a` ties `payload` to its SRAM source.
* **`parse(raw_memory: &'a [u8]) -> Option<TelemetryFrame<'a>>`:** Proves the returned `TelemetryFrame` cannot outlive `raw_memory`.
* **Zero-Copy Fat Pointer:** `&raw_memory[3..3 + payload_len]` loads base `0x2000_1003` and length `4` into two ARM registers (`mov`)—zero heap, zero copy—while `u16::from_le_bytes` decodes `0xBEEF`.

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Copying incoming radio payloads into owned `Vec<u8>` buffers to bypass lifetime annotations, or ignoring CPU D-Cache when setting up `'static` DMA buffers.
> * **Senior Production Standard:** Parse radio/UART frames with zero-copy borrowed structs (`TelemetryFrame<'a>`), store background DMA buffers in `'static` SRAM (`static_cell`), and clean/invalidate D-Cache lines (or use non-cacheable SRAM sections) on Cortex-M7/`STM32H7`.

### 5. Multi-Language Contrast Matrix: Lifetime Management

| Architectural Dimension | C / C++ (Bare Metal) | Python / Java | Rust (`#![no_std]` Embedded) |
| :--- | :--- | :--- | :--- |
| **Mechanism** | Manual developer discipline | Garbage Collection (GC) | **Compile-Time Borrow Checker** |
| **Runtime Overhead** | 0 ns (Unsafe) | Heavy (GC pauses, memory overhead) | **0 ns (Erased after compile)** |
| **Use-After-Free Prevention** | ❌ None (Crashes & CVEs) | ✅ Safe (GC keeps objects alive) | ✅ **100% Guaranteed at compile time** |
| **Dangling Pointer Risk** | ❌ Extreme (Stack return pointers) | ❌ None (VM managed) | ✅ **Impossible in safe Rust (`E0515`)** |
| **DMA Buffer Safety** | ❌ Stack buffers can pop mid-DMA | N/A (Cannot run bare metal) | ✅ **Compile-time `'static` bounds** |
| **Memory Footprint** | Minimal | Bloated (Object headers, GC graphs) | **Minimal (Exact silicon footprint)** |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

| Error Code | Compiler Message | Cause | Fix |
| :--- | :--- | :--- | :--- |
| **`E0515`** | `cannot return reference to local variable` | Returning `&data` to a stack frame that dies at `}` | Return `data` by value or write into caller's `&mut [u8]` |
| **`E0597`** | `` `val` does not live long enough `` | Outer-scope reference/struct points to inner-scope `{}` owner (or non-`'static` passed to DMA) | Declare owner in outer scope or use `static_cell` |
| **`E0106`** | `missing lifetime specifier` | Multiple input refs, returned ref, and no `self` | Add explicit `'a`: `fn pick<'a>(x: &'a u8, y: &'a u8) -> &'a u8` |

### 7. Section 2.5 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **Does adding `'static` to a function parameter force a local stack array to stay alive forever?**
   * *Answer:* No—lifetimes are descriptive, not prescriptive; `rustc` simply rejects the local stack array with `E0597` unless it actually lives in Flash or `static` SRAM.
2. **Using the 3 Elision Rules, why does `fn get_first(buf: &[u8]) -> &u8` omit `'a`, while `fn pick(a: &str, b: &str) -> &str` requires it?**
   * *Answer:* `get_first` has 1 input reference (Rule 2 assigns it to the output), whereas `pick` has 2 input references and no `self`, so the compiler cannot guess which input governs the output.
3. **Why can an `STM32H7` (`Cortex-M7`) read stale data from a `'static` DMA RX buffer even though Rust proved the lifetime is valid?**
   * *Answer:* DMA writes directly to SRAM while the CPU reads through its **D-Cache**; you must invalidate the D-Cache lines or place the buffer in non-cacheable SRAM.

#### Tier B — Predict Compiler Output & Memory Layout
1. **What exact error code does `rustc` emit for `fn read_imu_pitch<'a>() -> &'a u16 { let p = 45; &p }`?**
   * *Answer:* `error[E0515]: cannot return reference to local variable \`p\``.
2. **How many bytes is `TelemetryFrame<'a>` (`u8`, `&'a [u8]`, `u16`) on a 32-bit ARM Cortex-M target?**
   * *Answer:* `12 bytes` (`8 B` fat pointer `&[u8]` + `2 B` `u16` + `1 B` `u8` + `1 B` padding).

#### Tier C — Spot the Hardware Bug in Production Code
```rust
pub fn kick_uart_dma(dma_tx: fn(&'static [u8])) {
    let local_msg: [u8; 4] = [0xAA, 0x55, 0x01, 0xFE];
    dma_tx(&local_msg); // ❌ Rejected by rustc!
}
```
* *Bug & Fix:* `local_msg` lives on the stack and is popped when `kick_uart_dma` returns while DMA hardware is still reading SRAM! Fix: promote constants to `&'static [u8]` in Flash (`b"..."` / `const`) or allocate mutable DMA buffers in `'static` SRAM (`static_cell` / non-cacheable DMA section).

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 2.5 (`TelemetryFrame<'a>::parse`)** in [ch02_ownership_avionics_labs.rs](file:///home/dev/notes/rust/excercises/ch02_ownership_avionics_labs.rs), testing valid frames, truncated frames, bad sync bytes, and `0`-length payloads.

---

## 2.6 The `Copy` vs. `Clone` Traits: Implicit Bitwise Duplication vs. Explicit Replication

```rust
let packet_a = TelemetryHeader { id: 1, len: 4 }; // Move-only struct
let packet_b = packet_a; // Moves! `packet_a` is dead (`error[E0382]`).

let raw_adc: u16 = 1024;
let processed_adc = raw_adc; // Copied! Both `raw_adc` and `processed_adc` stay valid!
```

Why? Because of **`Copy`** and **`Clone`**.

### 1. The Physical Intuition

#### Core Mental Model & Intuition: The Sticky Note vs. The Industrial 3D Printer

* **Scenario 1 — The Sticky Note (`Copy`):** You scribble `"42"` onto another sticky note and hand it over (~0 cost, automatic muscle memory). This is `Copy`: an **implicit, cheap, bit-for-bit duplicate**.
* **Scenario 2 — The Titanium Robot Chassis (`Clone`):** To duplicate a 6-axis arm, you load titanium, 3D-print for 14 hours, and wire the steppers. This is `Clone`: an **explicit, potentially expensive replication (`.clone()`)** visible in code review.

### 2. Preemptive Syntax Training

#### Syntax & Language Mechanics: Marker `Copy`, `&T` vs. `&mut T`, and Deriving (Preview: Chapter 6 Traits)

`Copy` is an empty **marker trait** requiring `Clone` (`pub trait Copy: Clone { }`) that tells `rustc`: *"Duplicate this type's bits on assignment and keep the source variable alive."*

#### Which Types Are `Copy` by Default?

| `Copy` Status | Types |
| :--- | :--- |
| ✅ **`Copy` Types** | • All integers (`u8`–`u64`, `usize`, `i8`–`i64`) and floats (`f32`, `f64`)<br>• `bool` (1 byte) and `char` (4-byte Unicode scalar)<br>• Shared immutable references **`&T`** (just a 4B/8B address!) and raw pointers (`*const T`, `*mut T`, Ch 10)<br>• Arrays `[T; N]` and Tuples `(A, B)` **if** all inner elements are `Copy` |
| ❌ **Never `Copy`** | • Unique mutable references **`&mut T`** (Aliasing XOR Mutability!)<br>• Dynamic/fixed-capacity collections (`Vec<T>`, `heapless::Vec<T, N>`)<br>• Hardware peripherals (`GpioPin`, `Uart`, `I2c`, `SpiDriver`)<br>• Any struct containing a non-`Copy` field or implementing `Drop` |

#### Why `&T` Is `Copy`, While `&mut T` Is NOT!
```rust
let mut raw_angle: u16 = 180;

let ref1: &u16 = &raw_angle;
let ref2 = ref1; // ✅ `&T` is `Copy`! Aliasing read-only refs is safe — both stay alive!

let mut_ref1: &mut u16 = &mut raw_angle;
let mut_ref2 = mut_ref1; // 🛑 `&mut T` MOVES! Copying would violate XOR rule -> `mut_ref1` dies!
```

#### `#[derive(Copy, Clone)]` vs. Manual Implementation
Make a struct `Copy` only when all fields are `Copy`, it is small ($\le 16$–$32$ bytes), and bitwise duplication has zero side effects:

```rust
// Method 1: Automatic Derive (Idiomatic)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vector3D {
    pub x: f32,
    pub y: f32,
    pub z: f32,
} // 12 bytes — fits directly in CPU registers (r0, r1, r2)!
```

```rust
// Method 2: Manual Implementation (`Copy: Clone` means `Clone` must be implemented too)
pub struct MotorCommand {
    pub motor_id: u8,
    pub throttle_duty: u16,
}

impl Clone for MotorCommand {
    fn clone(&self) -> Self {
        MotorCommand {
            motor_id: self.motor_id,
            throttle_duty: self.throttle_duty,
        }
    }
}

impl Copy for MotorCommand {}
```

### 3. Silicon-Level Ground Truth: Assembly Instructions & Why Not Everything Is `Copy`

```text
SILICON HARDWARE EXECUTION: `Copy` vs `Clone`
  1. `Copy` (`let x: u32 = 0x1234_5678; let y = x;`):
     LDR  r0, [sp, #4]      ; Load 4 bytes from SRAM into Register r0 (1 cycle)
     STR  r0, [sp, #8]      ; Store 4 bytes into new SRAM slot (1 cycle)
     ──► Raw bitwise `memcpy` (1–2 clock cycles)

  2. `Clone` (`let packet_b = packet_a.clone();`):
     BL   <MyType::clone>   ; Subroutine call (pushes LR, runs loop/alloc, burns dozens–thousands of cycles)
```

#### Why Can't Everything Be `Copy`?
1. **Hardware Singleton Violation (Burning Pins):** If `GpioPin` were `Copy`, `let sub_task_pin = motor_pin;` would create two owners of physical Pin `PA5`—one driving `3.3 V` and one driving `0 V`, short-circuiting the silicon.
2. **Double-Free Catastrophe (`Copy` vs. `Drop`):**
   > [!WARNING] `Copy` and `Drop` Are Mutually Exclusive!
   > A type can **never** implement both `Copy` and `Drop` (`error[E0184]: cannot implement both Copy and Drop`). Copying a DMA handle would run `drop()` twice on the same DMA channel.
3. **Hidden Memory Thrashing:** Marking a `4,096`-byte `[f32; 1024]` calibration matrix `Copy` would silently burn hundreds of cycles copying `4 KB` across the stack on every function call.

### 4. Practical Robotics Case Study: Sensor Reading (`Copy`) vs. PWM Actuator (Move-Only)

```rust
#![no_std]

#[derive(Clone, Copy)]
pub struct ImuSample {
    pub timestamp_ms: u32, // 4 bytes
    pub pitch: i16,        // 2 bytes
    pub roll: i16,         // 2 bytes
    pub yaw: i16,          // 2 bytes
}

/// Unique physical silicon — must NEVER be `Copy` or `Clone`!
pub struct PwmMotorActuator {
    pub motor_channel: u8,
    pub current_duty: u16,
}

impl PwmMotorActuator {
    pub fn new(channel: u8) -> Self {
        Self { motor_channel: channel, current_duty: 0 }
    }

    pub fn set_throttle(&mut self, duty: u16) {
        self.current_duty = duty; // Writes to MMIO TIM1_CCR1 (0x4001_2C34)
    }
}

pub fn flight_control_tick(
    mut motor_left: PwmMotorActuator,
    sample: ImuSample, // COPIED automatically!
) {
    let current_pitch = sample.pitch;

    log_telemetry(sample); // Copied!
    log_telemetry(sample); // Copied again! Both calls valid!

    // Safe against i16::MIN.abs() panic and u16 * 10 overflow:
    motor_left.set_throttle(current_pitch.unsigned_abs().saturating_mul(10));

    let secondary_worker = motor_left; // Ownership MOVES!
    // motor_left.set_throttle(500); // ❌ COMPILE ERROR (`E0382`)!
}

fn log_telemetry(_sample: ImuSample) {}
```

#### Code Walkthrough
* **`ImuSample` (12 B, `Copy`):** 10 bytes of fields + 2 bytes of alignment padding; duplicates in `r1–r3` across multiple `log_telemetry` calls with zero hardware conflict.
* **`PwmMotorActuator` (Move-Only):** Omits `Copy`/`Clone` so only one driver can ever own and pulse `TIM1_CCR1` (`0x4001_2C34`).

> [!TIP] Standard vs. Senior Production Robotics Standard
> * **Textbook Habit:** Slapping `#[derive(Clone, Copy)]` onto large `[u8; 512]` packets or calling `.clone()` inside `1 kHz` control ticks to silence move errors.
> * **Senior Production Standard:** Keep `Copy` strictly for small ($\le 16$–$32\text{ B}$) passive sensor/math structs (`ImuSample`, `Vector3D`), keep hardware actuators/DMA handles **Move-Only**, and pass large packets by `&T` / `&mut T` borrow rather than `.clone()`.

### 5. Multi-Language Contrast Matrix: Copying & Duplication

| Language | Default Assignment Behavior | Explicit Duplication | Safety & Hardware Impact |
| :--- | :--- | :--- | :--- |
| **C (Bare Metal)** | Bitwise shallow `memcpy` for structs | `memcpy()` / custom functions | ❌ Silently duplicates raw pointers → double-free & aliased MMIO |
| **C++** | Calls Copy Constructor / Assignment | `auto b = a;` | ⚠️ Hidden multi-thousand-cycle copy constructors |
| **Java / Python** | Copies reference pointer only | Java `.clone()` / Python `copy.deepcopy()` | ⚠️ Both vars mutate the same heap object + GC overhead |
| **Rust (`#![no_std]`)** | **Move Semantics by Default** | `.clone()` (explicit & audible) | ✅ **`Copy` for trivial values; Move-Only for hardware singletons** |

### 6. Exhaustive Traps, Caveats & Compiler Diagnostics

1. **Accidental `.clone()` in a `1 kHz` Loop:** On an `80 MHz` Cortex-M4, a `1 ms` tick has only `80,000` cycles. Calling `.clone()` on a `512`-byte buffer burns thousands of cycles—borrow with `&T` / `&mut T` instead.
2. **Non-`Copy` Field (`error[E0204]`):**
   ```rust
   struct RobotConfig {
       pub name: heapless::String<16>, // NOT Copy!
       pub max_speed: f32,
   }

   #[derive(Copy, Clone)] // ❌ error[E0204]: `Copy` cannot be implemented
   struct DroneTelemetry { pub config: RobotConfig }
   ```
   * **Fix:** Store `&'a RobotConfig` or remove `Copy` and use `.clone()`.

### 7. Section 2.6 Self-Check & Exercises

#### Tier A — Silicon & Concept Recall
1. **Why is `&T` `Copy` while `&mut T` is Move-Only?**
   * *Answer:* Multiple `&T` readers never break Aliasing XOR Mutability, whereas copying `&mut T` would create two simultaneous writers.
2. **Why does implementing both `Copy` and `Drop` fail with `error[E0184]`?**
   * *Answer:* Copying a type with a `Drop` destructor would run `drop()` twice on the same hardware/memory resource (**Double-Free**).
3. **When should a struct derive `Copy` vs. stay Move-Only?**
   * *Answer:* Derive `Copy` only for small ($\le 16$–$32\text{ B}$) side-effect-free value types (`ImuSample`); keep hardware pins, timers, and actuators Move-Only.

#### Tier B — Predict Compiler Output & Behavior
1. **What error code does `rustc` report if you add `#[derive(Copy, Clone)]` to a struct containing a `heapless::String<16>` field?**
   * *Answer:* `error[E0204]: the trait \`Copy\` cannot be implemented for this type` (because `heapless::String<16>` is not `Copy`).
2. **What happens in `flight_control_tick` if someone writes `(current_pitch.abs() as u16) * 10` when `current_pitch == i16::MIN` (`-32_768`)?**
   * *Answer:* `.abs()` panics in debug (`attempt to negate with overflow`), and in `--release` yields `32_768_u16 * 10` which overflows `u16`! Using `.unsigned_abs().saturating_mul(10)` saturates cleanly at `65_535`.

#### Tier C — Spot the Hardware Bug in Production Code
```rust
#[derive(Clone, Copy)]
pub struct GpioOutputPin {
    pub port_addr: u32,
    pub pin_mask: u32,
}
pub fn setup(pin: GpioOutputPin) {
    let mut motor_driver = pin; // Copied!
    let mut led_driver = pin;   // Aliased owner of the same physical pin!
}
```
* *Bug & Fix:* Deriving `Copy` on a hardware resource breaks Rust's singleton guarantee—two drivers now own and overwrite the same physical GPIO pin! Remove `Copy` (and `Clone`) so ownership moves exclusively.

#### Tier D — Hands-On Firmware Exercises
* Complete **Lab 2.6 (`ImuSample` `Copy` vs. `PwmMotorActuator` Move-Only)** in [ch02_ownership_avionics_labs.rs](file:///home/dev/notes/rust/excercises/ch02_ownership_avionics_labs.rs), testing `i16::MIN` safe throttle scaling and single-owner actuator semantics.

---

## Chapter 2 Summary & Synthesis

1. **Section 2.1 (GC vs. Real-Time):** MCUs cannot tolerate GC pauses or Swiss-Cheese fragmentation; Rust uses deterministic stack/static cleanup and `heapless` pools.
2. **Section 2.2 (Ownership & Moves):** Every value has one owner; assignment or passing by value moves ownership and drops automatically via RAII at `}`.
3. **Section 2.3 (References & Borrowing):** Borrow without moving via unlimited shared `&T` or one exclusive `&mut T`, scoped tightly by NLL.
4. **Section 2.4 (Aliasing XOR Mutability):** `Peripherals::take().split()` and LLVM `noalias` prevent pin conflicts and speed up register access.
5. **Section 2.5 (Lifetimes):** `'a` proves references never outlive their Flash (`.rodata`) or SRAM owners; background DMA requires `'static`.
6. **Section 2.6 (`Copy` vs. `Clone`):** Small passive values use bitwise `Copy` (`LDR`/`STR`), while unique hardware actuators stay Move-Only.

**Next:** Continue to [Chapter 3: Low-Level Types, Bit Manipulation & Hardware Registers](file:///home/dev/notes/rust/03_low_level_types_and_registers.md).
