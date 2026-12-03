.include "../include/lowbee_pollen.inc"

; constantes definidas por el usuario
.define MI_VALOR 0x01
.define VALOR_LED 0b00000000

.data
    contador:   .byte 1
    valor_adc:  .byte 1

.cseg

.org RESET_VECT
    JMP INICIO

.org T0_VECT
    JMP ISR_TIMER

.org PROG_START

INICIO:
    LDI R1, 0xFF
    ST R1, [PORT0_DIR]
    LDI XH, 0x18
    LDI XL, 0x01
    LDI R2, MI_VALOR
    LDI R3, VALOR_LED
    EI

LOOP:
    LD R2, [ADC_DATA]
    ST R2, [valor_adc]
    ST [X], R2
    ADD R2, R3
    JMP LOOP

ISR_TIMER:
    PUSH R1
    LD R1, [INT_FLAGS]
    ST R1, [INT_FLAGS]
    POP R1
    RETI
