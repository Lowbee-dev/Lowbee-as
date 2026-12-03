use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Symbol table for the assembler
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SymbolTable {
    /// User-defined symbols: labels, .equ/.define constants
    pub user_symbols: HashMap<String, u16>,
    /// System/hardware symbols (memory-mapped registers, vectors)
    pub system_symbols: HashMap<String, u16>,
}

impl SymbolTable {
    /// Create a new symbol table pre-loaded with the default system symbols.
    /// System symbols are intentionally sparse so they can be overridden by
    /// `.include` files using `.define`/.equ` – the user symbols take priority
    /// during lookup.
    pub fn new() -> Self {
        Self {
            user_symbols: HashMap::new(),
            system_symbols: Self::default_system_symbols(),
        }
    }

    // -----------------------------------------------------------------
    // Default hardware/system map.
    // Easy to expand: just add more entries.
    // -----------------------------------------------------------------
    fn default_system_symbols() -> HashMap<String, u16> {
        let mut m = HashMap::new();

        // --- GPIO Ports ---
        m.insert("PORT0_DIR".into(), 0x1800);
        m.insert("PORT0_DATA".into(), 0x1801);
        m.insert("PORT1_DIR".into(), 0x1802);
        m.insert("PORT1_DATA".into(), 0x1803);
        m.insert("PORT2_DIR".into(), 0x1804);
        m.insert("PORT2_DATA".into(), 0x1805);
        m.insert("PORT3_DIR".into(), 0x1806);
        m.insert("PORT3_DATA".into(), 0x1807);

        // --- Interrupt system ---
        m.insert("INT_FLAGS".into(), 0x1808);
        m.insert("INT_ENABLE".into(), 0x1809);

        // --- Peripherals ---
        m.insert("T0_CTRL".into(), 0x180A);
        m.insert("T0_VAL".into(), 0x180B);
        m.insert("T1_CTRL".into(), 0x180C);
        m.insert("ADC_CTRL".into(), 0x180E);
        m.insert("ADC_DATA".into(), 0x180F);
        m.insert("UART_CTRL".into(), 0x1810);
        m.insert("UART_DATA".into(), 0x1811);

        // --- Interrupt Vectors ---
        m.insert("RESET_VECT".into(), 0x3FDF);
        m.insert("T0_VECT".into(), 0x3FE3);
        m.insert("T1_VECT".into(), 0x3FE7);
        m.insert("ADC_VECT".into(), 0x3FEB);
        m.insert("URX_VECT".into(), 0x3FEF);
        m.insert("UTX_VECT".into(), 0x3FF3);
        m.insert("SPI_VECT".into(), 0x3FF7);
        m.insert("I2C_VECT".into(), 0x3FFB);
        m.insert("PROG_START".into(), 0x3FFF);

        m
    }

    // -----------------------------------------------------------------
    // Insert / lookup
    // -----------------------------------------------------------------

    /// Define a user symbol (label or .equ/.define). Returns an error string
    /// if the symbol is already defined by the user.
    pub fn define_user(&mut self, name: &str, value: u16) -> Result<(), String> {
        let key = name.to_ascii_uppercase();
        if self.user_symbols.contains_key(&key) {
            return Err(format!("Symbol '{}' already defined", key));
        }
        self.user_symbols.insert(key, value);
        Ok(())
    }

    /// Look up a symbol. User symbols take priority over system symbols.
    pub fn lookup(&self, name: &str) -> Option<u16> {
        let key = name.to_ascii_uppercase();
        self.user_symbols
            .get(&key)
            .or_else(|| self.system_symbols.get(&key))
            .copied()
    }
}
