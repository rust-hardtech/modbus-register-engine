# Modbus Register Engine

> This README was rewritten for the independently maintained Modbus Register Engine.

Use this library to generate Modbus requests, decode responses, and process
incoming requests against a register table. Application code supplies the
transport and decides how register values map to measurements, device state or
configuration.

## Framing and storage

- `client::ModbusRequest` encodes operations such as reading holding registers
  and decodes the resulting values or Modbus exceptions.
- `server::ModbusFrame` processes requests for TCP, RTU and ASCII framing. Call
  `parse`, apply the request to a context when required, and finalize any reply
  before transmitting it.
- `server::storage::ModbusStorage` provides separate, fixed-size banks for coils,
  discrete inputs, input registers and holding registers. Implement
  `server::context::ModbusContext` to use another backing store.

The host opens sockets or serial ports, determines when a frame is complete,
and handles timeouts, retries and synchronization of shared register storage.
A register context stores values in software. Pair it with application code to
read physical sensors or map writes to hardware.

## Build from source

With current stable Rust installed via rustup, run this from the checkout:

```sh
cargo +stable build
```

To try the library from a neighboring application, add the checkout to the
application's `Cargo.toml`:

```toml
[dependencies]
modbus-register-engine = { path = "../modbus-register-engine" }
```

## Run a register read in memory

The request and reply below stay in byte buffers. This example reads one holding
register at protocol address 0 from unit 1.

```rust
# #[cfg(feature = "std")]
use modbus_register_engine::{
    client::ModbusRequest,
    server::{context::ModbusContext, storage::ModbusStorage, ModbusFrame},
    ErrorKind, ModbusProto,
};

# #[cfg(feature = "std")]
fn main() -> Result<(), ErrorKind> {
    let unit = 1;
    let protocol = ModbusProto::Rtu;
    let mut registers = ModbusStorage::<0, 0, 0, 8>::new();
    registers.set_holding(0, 420)?;

    let mut client = ModbusRequest::new(unit, protocol);
    let mut request = Vec::new();
    client.generate_get_holdings(0, 1, &mut request)?;

    let mut reply = Vec::new();
    let mut frame = ModbusFrame::new(unit, &request, protocol, &mut reply);
    frame.parse()?;
    assert!(frame.processing_required && frame.readonly);
    frame.process_read(&registers)?;
    assert!(frame.response_required);
    frame.finalize_response()?;

    let mut values = Vec::new();
    client.parse_u16(&reply, &mut values)?;
    assert_eq!(values, [420]);

    Ok(())
}
# #[cfg(not(feature = "std"))]
# fn main() {}
```

The default `std` feature enables `Vec` buffers. To use the library in
`no_std`, disable default features and enable `heapless`, `fixedvec` or `alloc`
to suit the application's available memory.

## Read a physical device over RTU

The [RTU client](examples/rtuclient.rs) is a read-only example. Use a Modbus RTU
device, its register map, and a compatible host serial interface such as a
USB-to-RS-485 adapter for an RS-485 device. Wire the bus according to the
device and adapter documentation.

Update the example's serial port, baud rate, parity, stop bits, unit ID and
holding-register address for the device. The source defaults to `/dev/ttyS0`,
9600 baud, 8 data bits, no parity, one stop bit, and unit 1. It reads two holding
registers starting at protocol address 0 and prints the raw values.

```sh
cargo +stable run --example rtuclient
```

Compare the printed values with known values from the device. Some manuals
number holding registers from 40001. Pass the protocol address from the map
where the example sets the starting register.

## Tests and licensing

Run both test configurations from the checkout:

```sh
cargo +stable test --all-features -- --test-threads=1
cargo +stable test --no-default-features --features heapless,fixedvec tests -- --test-threads=1
```

The tests use software fixtures. The RTU example above exercises the physical
device connection when the required hardware is available.

Licensed under [Apache License 2.0](LICENSE). See [NOTICE](NOTICE) for the
origin of the source snapshot and attribution.
