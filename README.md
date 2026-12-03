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
```mermaid
block-beta
  columns 3

  LK["<i>0xFFFF_FFFF_FFFF_FFFF</i>"]  MK["<b>KERNEL SPACE</b><br/>no accesible desde user"]  RK["<i>0xFFFF_8000_0000_0000</i>"]
  L1["<i>0x0000_7FFF_FFFF_FFFF</i>"]  M1["<b>STACK</b> ⬇<br/>vars. locales · retorno"]   R1["<i>0x0000_7FFD_0000_0000</i>"]
  L2[" "]                             M2["zona libre / guard page"]                         R2[" "]
  L3["<i>0x0000_7FFD_0000_0000</i>"]  M3["<b>MMAP</b><br/>librerías .so · mmap"]              R3["<i>0x0000_7F00_0000_0000</i>"]
  L4[" "]                             M4["zona libre"]                                     R4[" "]
  L5["<i>0x0000_0060_2000</i>"]       M5["<b>HEAP</b> ⬆<br/>malloc / calloc / new"]           R5["<i>0x0000_0000_00E0_0000</i>"]
  L6["<i>0x0000_0000_0060_2000</i>"]  M6["<b>.bss</b> — globales sin inicializar"]          R6["<i>0x0000_0000_0060_1000</i>"]
  L7["<i>0x0000_0000_0060_1000</i>"]  M7["<b>.data</b> — globales inicializadas"]           R7["<i>0x0000_0000_0060_0000</i>"]
  L8["<i>0x0000_0000_0060_0000</i>"]  M8["<b>.rodata</b> — constantes / literales"]         R8["<i>0x0000_0000_0040_1000</i>"]
  L9["<i>0x0000_0000_0040_1000</i>"]  M9["<b>.text</b> — código (r-x)"]                     R9["<i>0x0000_0000_0040_0000</i>"]
  L10["<i>0x0000_0000_0040_0000</i>"] M10["NULL / página no mapeada"]                       R10["<i>0x0000_0000_0000_0000</i>"]

  %% Estilos de las direcciones (lados): invisibles para no romper el rectángulo
  classDef addr fill:transparent,stroke:none,color:#333

  %% Estilos de los segmentos (centro)
  classDef kern  fill:#4a148c,stroke:#000,color:#fff
  classDef stack fill:#1565c0,stroke:#000,color:#fff
  classDef free  fill:#e0e0e0,stroke:#000,color:#333
  classDef mmap  fill:#00838f,stroke:#000,color:#fff
  classDef heap  fill:#2e7d32,stroke:#000,color:#fff
  classDef data  fill:#ef6c00,stroke:#000,color:#fff
  classDef code  fill:#c62828,stroke:#000,color:#fff

  class LK,L1,L2,L3,L4,L5,L6,L7,L8,L9,L10,RK,R1,R2,R3,R4,R5,R6,R7,R8,R9,R10 addr
  class MK kern
  class M1 stack
  class M2,M4 free
  class M3 mmap
  class M5 heap
  class M6,M7,M8 data
  class M9 code
  class M10 free
```
```mermaid

```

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
