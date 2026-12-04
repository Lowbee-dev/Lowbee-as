# 🐝 lowbee-as

> The official assembler for the Lowbee architecture family.

**Lowbee** is an open-source educational ecosystem of FPGA-based microcontrollers designed to teach low-level hardware and computer architecture. We keep it simple, so you can make it yours.

This repository contains `lowbee-as`, the official assembler and linker for the Lowbee Pollen MVP. It is written in **Rust** for maximum performance, portability, and safety.

## ✨ Features

-   **Two-Pass Assembler:** Resolves labels and variables seamlessly.
    
-   **Multiple Output Formats:**
    
    -   `.mem`: Hexadecimal format.
        
    -   `.bin`: Raw binary file for flashing to the board.
        
    -   `.lst`: A human-readable listing file mapping memory addresses to assembly code (perfect for debugging).
        
-   **Rich Directives:** Supports `.org`, `.data`, `.cseg`, `.byte`, `.define`, and `.include`.
    
-   **Pointer Aliases:** Built-in support for 16-bit pointers using register pairs (`X`, `Y`, `Z`).
    
-   **Modular Design:** Easily extendable to support future Lowbee boards (Worker, Drone, Queen).
    

## 🚀 Installation

Ensure you have [Rust and Cargo](https://rustup.rs/) installed on your system.

```bash
git clone https://github.com/your-username/lowbee-as.git
cd lowbee-as
cargo build --release
```

The executable will be available at `./target/release/lowbee-as`.

## 🛠️ Usage

Basic command-line usage:

```bash
lowbee-as <input_file.asm> -o <output_name>
```
**Example:**

bash

lowbee-as test.asm -o firmware

_This will automatically generate the `firmware.mem`, `firmware.bin`, and `firmware.lst` files inside the `out/` directory._

## 📖 Lowbee Architecture Overview

### Registers

-   **16 General Purpose Registers:**  `R0` to `R15`.
    
-   **16-bit Pointers (Aliases):**
    
    -   `X`: High `R11`, Low `R10` (`XH`, `XL`)
        
    -   `Y`: High `R13`, Low `R12` (`YH`, `YL`)
        
    -   `Z`: High `R15`, Low `R14` (`ZH`, `ZL`)
        

### Memory Map
#### Lowbee Pollen
|Start Address|End Address  |End Address |
|--|--|--|
| `0x0000` | `0x1814` | **SRAM** (Stack starts at `0x17FF`) |
| `0x1800` | `0x1814` | **Peripherals** (GPIO, UART, Timers, etc.) |
| `0x1815` | `0x37DE` |  _Reserved for future expansions_|
| `0x37DF` | `0x3FDE` |  **EEPROM**|
| `0x3FDF` | `0x3FFE` |  **Interrupt Vectors** (Reset, Timer, ADC, UART, etc.)|
| `0x3FFF` | `0xFFFF` | **Program Memory** (48 KB) |

## 📝 Assembly Example

```assembly
.include "lowbee_pollen.inc"
.define LED_VAL 0x01
.data
 my_variable: .byte 1
.cseg
.org RESET_VECT
 JMP INICIO
.org PROG_START
INICIO:
 ; Set PORT0 as output
 LDI R1, 0xFF
 ST R1, [PORT0_DIR]
  
 ; Load X pointer with PORT0_DATA address
 LDI XH, 0x18
 LDI XL, 0x01
  
 ; Enable Interrupts
 EI
LOOP:
 LD R2, [ADC_DATA]
 ST [X], R2
 JMP LOOP
``` 
## 🗺️ Roadmap

-   □
    
    Core ISA implementation (16/32-bit instructions).
    
-   ☑
    
    Directives (`.org`, `.define`, `.include`).
    
-   □
    
    Macro support (`.macro`).
    
-   □
    
    Integration with `lowbee-ide` (Buzz) and OpenOCD.
    
    

## 🤝 Contributing

Whether you are a hardware hacker, a Rustacean, or an educator, your contributions are welcome!  
If you find a bug or have a feature request, please open an **Issue** or submit a **Pull Request**.

## 📄 License

This project is licensed under the MIT License. See the `LICENSE` file for details.

----------

_Built with ❤️ and 🍯 by the Lowbee Community._
