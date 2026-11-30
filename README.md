# Modbus Register Engine

<!-- Documentation updated by rust-hardtech. -->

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

Pass the serial settings and register range from the device manual. For example,
read three holding registers from unit 17 at protocol address 120 over USB:

```sh
cargo +stable run --example rtuclient -- \
  --port /dev/ttyUSB0 --baud 19200 --parity none --stop-bits 2 \
  --unit 17 --address 120 --count 3
```

Each output line contains the zero-based protocol address and the raw register
value. Some manuals number holding registers from 40001. Use the corresponding
zero-based address for `--address` and compare the returned values with known
values from the device.

The example uses 8 data bits. With no options, it uses `/dev/ttyS0` at 9600 baud,
no parity and one stop bit, and reads two registers from address 0 on unit 1.
Run `cargo +stable run --example rtuclient -- --help` to list the options.

## Tests and licensing

Run both test configurations from the checkout:

```sh
cargo +stable test --all-features -- --test-threads=1
cargo +stable test --no-default-features --features heapless,fixedvec tests -- --test-threads=1
```

The tests use software fixtures. The RTU example above exercises the physical
device connection when the required hardware is available.

Licensed under the [Apache License 2.0](LICENSE).
