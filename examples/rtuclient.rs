// Modified for Modbus Register Engine: crate import path.

use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;
use std::time::Duration;

use serial::prelude::*;

use modbus_register_engine::{client::ModbusRequest, guess_response_frame_len, ModbusProto};

const USAGE: &str = "Usage: rtuclient [OPTIONS]

Read holding registers from one Modbus RTU device.

  --port <PATH>             Serial device (default: /dev/ttyS0)
  --baud <RATE>             Baud rate (default: 9600)
  --parity <none|even|odd>  Parity (default: none)
  --stop-bits <1|2>         Stop bits (default: 1)
  --unit <1-247>           Device address (default: 1)
  --address <0-65535>      Zero-based register address (default: 0)
  --count <1-125>          Number of registers (default: 2)
  -h, --help               Show this help";

struct Options {
    port: PathBuf,
    baud: usize,
    parity: serial::Parity,
    stop_bits: serial::StopBits,
    unit: u8,
    address: u16,
    count: u16,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            port: "/dev/ttyS0".into(),
            baud: 9600,
            parity: serial::ParityNone,
            stop_bits: serial::Stop1,
            unit: 1,
            address: 0,
            count: 2,
        }
    }
}

impl Options {
    fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Option<Self>, String> {
        let mut options = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let flag = arg.to_str().ok_or("option names must be UTF-8")?;
            let mut value = || {
                args.next()
                    .ok_or_else(|| format!("missing value for {flag}"))
            };
            match flag {
                "--port" => {
                    options.port = value()?.into();
                }
                "--baud" => options.baud = parse_number(&value()?, flag)?,
                "--parity" => {
                    options.parity = match value()?.to_str() {
                        Some("none") => serial::ParityNone,
                        Some("even") => serial::ParityEven,
                        Some("odd") => serial::ParityOdd,
                        _ => return Err("--parity must be none, even or odd".into()),
                    };
                }
                "--stop-bits" => {
                    options.stop_bits = match value()?.to_str() {
                        Some("1") => serial::Stop1,
                        Some("2") => serial::Stop2,
                        _ => return Err("--stop-bits must be 1 or 2".into()),
                    };
                }
                "--unit" => options.unit = parse_number(&value()?, flag)?,
                "--address" => options.address = parse_number(&value()?, flag)?,
                "--count" => options.count = parse_number(&value()?, flag)?,
                "-h" | "--help" => return Ok(None),
                _ => return Err(format!("unknown option {flag}")),
            }
        }

        if options.port.as_os_str().is_empty() {
            return Err("--port must be a non-empty path".into());
        }
        if options.baud == 0 {
            return Err("--baud must be greater than zero".into());
        }
        if !(1..=247).contains(&options.unit) {
            return Err("--unit must be between 1 and 247".into());
        }
        if !(1..=125).contains(&options.count) {
            return Err("--count must be between 1 and 125".into());
        }
        if options.address.checked_add(options.count - 1).is_none() {
            return Err("register range exceeds address 65535".into());
        }
        Ok(Some(options))
    }
}

fn parse_number<T: FromStr>(value: &OsStr, flag: &str) -> Result<T, String> {
    value
        .to_str()
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| format!("invalid value for {flag}: {value:?}"))
}

fn main() -> ExitCode {
    match Options::parse(std::env::args_os().skip(1)) {
        Ok(Some(options)) => match read_registers(&options) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("rtuclient ({}): {error}", options.port.display());
                ExitCode::FAILURE
            }
        },
        Ok(None) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("rtuclient: {error}\nRun rtuclient --help for usage.");
            ExitCode::from(2)
        }
    }
}

fn read_registers(options: &Options) -> Result<(), Box<dyn Error>> {
    let mut port = serial::open(&options.port)?;
    port.reconfigure(&|s| {
        s.set_baud_rate(serial::BaudRate::from_speed(options.baud))?;
        s.set_char_size(serial::Bits8);
        s.set_parity(options.parity);
        s.set_stop_bits(options.stop_bits);
        s.set_flow_control(serial::FlowNone);
        Ok(())
    })?;
    port.set_timeout(Duration::from_secs(1))?;

    let mut mreq = ModbusRequest::new(options.unit, ModbusProto::Rtu);

    let mut request = Vec::new();
    mreq.generate_get_holdings(options.address, options.count, &mut request)?;
    port.write_all(&request)?;

    // guess_response_frame_len needs 3 bytes for a normal response but only 2 for an
    // exception, so peek at the function byte before deciding how much more to read.
    let mut response = vec![0u8; 2];
    port.read_exact(&mut response)?;

    let total_len = if response[1] & 0x80 != 0 {
        5
    } else {
        response.resize(3, 0);
        port.read_exact(&mut response[2..])?;
        if u16::from(response[2]) != 2 * options.count {
            return Err("response byte count does not match the requested register count".into());
        }
        usize::from(guess_response_frame_len(&response, ModbusProto::Rtu)?)
    };

    if response.len() < total_len {
        let already_read = response.len();
        response.resize(total_len, 0);
        port.read_exact(&mut response[already_read..])?;
    }

    let mut values = Vec::new();
    mreq.parse_u16(&response, &mut values)?;
    for (offset, value) in values.into_iter().enumerate() {
        println!("{} {value}", usize::from(options.address) + offset);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_register_range_ending_at_last_address() {
        let options = Options::parse(
            ["--unit", "247", "--address", "65411", "--count", "125"].map(OsString::from),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            (options.unit, options.address, options.count),
            (247, 65411, 125)
        );
    }

    #[test]
    fn rejects_invalid_device_settings_and_register_ranges() {
        for (args, expected) in [
            (&["--unit", "0"][..], "--unit must be between 1 and 247"),
            (&["--count", "126"], "--count must be between 1 and 125"),
            (
                &["--address", "65535", "--count", "2"],
                "register range exceeds address 65535",
            ),
            (&["--baud", "0"], "--baud must be greater than zero"),
            (&["--parity", "mark"], "--parity must be none, even or odd"),
            (&["--stop-bits", "3"], "--stop-bits must be 1 or 2"),
            (&["--port"], "missing value for --port"),
        ] {
            assert_eq!(
                Options::parse(args.iter().map(OsString::from))
                    .err()
                    .as_deref(),
                Some(expected)
            );
        }
    }
}
