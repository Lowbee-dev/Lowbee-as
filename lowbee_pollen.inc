; ==========================================
; ARCHIVO DE DEFINICIONES: LOWBEE POLLEN
; ==========================================

; --- Vectores de Interrupcion ---
.define RESET_VECT   0x3FDF
.define T0_VECT      0x3FE3
.define T1_VECT      0x3FE7
.define ADC_VECT     0x3FEB
.define URX_VECT     0x3FEF
.define UTX_VECT     0x3FF3
.define SPI_VECT     0x3FF7
.define I2C_VECT     0x3FFB
.define PROG_START   0x3FFF

; --- Puertos GPIO ---
.define PORT0_DIR    0x1800
.define PORT0_DATA   0x1801
.define PORT1_DIR    0x1802
.define PORT1_DATA   0x1803
.define PORT2_DIR    0x1804
.define PORT2_DATA   0x1805
.define PORT3_DIR    0x1806
.define PORT3_DATA   0x1807

; --- Sistema de Interrupciones ---
.define INT_FLAGS    0x1808
.define INT_ENABLE   0x1809

; --- Perifericos ---
.define T0_CTRL      0x180A
.define T0_VAL       0x180B
.define T1_CTRL      0x180C
.define ADC_CTRL     0x180E
.define ADC_DATA     0x180F
.define UART_CTRL    0x1810
.define UART_DATA    0x1811
