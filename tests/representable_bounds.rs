use modbus_register_engine::{
    server::{
        context::ModbusContext, representable::RegisterRepresentable,
        representations::U32BigEndian, storage::ModbusStorage,
    },
    ErrorKind,
};

#[derive(Debug, PartialEq, Eq)]
struct Words<const N: usize>([u16; N]);

impl<const N: usize> RegisterRepresentable<N> for Words<N> {
    fn to_registers_sequential(&self) -> [u16; N] {
        self.0
    }

    fn from_registers_sequential(words: &[u16; N]) -> Self {
        Self(*words)
    }
}

#[test]
fn typed_reads_respect_the_last_register_address() {
    const REGISTER_COUNT: usize = u16::MAX as usize + 1;
    let last = u16::MAX;
    let mut storage = ModbusStorage::<0, 0, REGISTER_COUNT, REGISTER_COUNT>::new();
    for (address, input, holding) in [
        (0, 0x2468, 0x9753),
        (last - 1, 0xABC1, 0xABC2),
        (last, 0x1357, 0x8642),
    ] {
        storage.set_input(address, input).unwrap();
        storage.set_holding(address, holding).unwrap();
    }

    let input: U32BigEndian = storage.get_inputs_as_representable(last - 1).unwrap();
    let holding: U32BigEndian = storage.get_holdings_as_representable(last - 1).unwrap();
    assert_eq!(input.0, 0xABC1_1357);
    assert_eq!(holding.0, 0xABC2_8642);
    let input: Words<1> = storage.get_inputs_as_representable(last).unwrap();
    let holding: Words<1> = storage.get_holdings_as_representable(last).unwrap();
    assert_eq!(input, Words([0x1357]));
    assert_eq!(holding, Words([0x8642]));
    println!("Reads ending at {last:#06X} returned the expected words");

    let input = storage.get_inputs_as_representable::<2, U32BigEndian>(last);
    let holding = storage.get_holdings_as_representable::<2, U32BigEndian>(last);
    println!("Two-word reads starting at {last:#06X}: input={input:08X?}, holding={holding:08X?}");
    assert_eq!(storage.get_inputs_as_u32(last), Err(ErrorKind::OOBContext));
    assert_eq!(
        storage.get_holdings_as_u32(last),
        Err(ErrorKind::OOBContext)
    );
    assert_eq!(
        (input, holding),
        (Err(ErrorKind::OOBContext), Err(ErrorKind::OOBContext))
    );
}

#[test]
fn empty_typed_reads_do_not_access_storage() {
    let storage = ModbusStorage::<0, 0, 0, 0>::new();
    let input: Words<0> = storage.get_inputs_as_representable(u16::MAX).unwrap();
    let holding: Words<0> = storage.get_holdings_as_representable(u16::MAX).unwrap();

    assert_eq!(input, Words([]));
    assert_eq!(holding, Words([]));
}
