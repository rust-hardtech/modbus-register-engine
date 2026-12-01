// Modified for Modbus Register Engine: crate import path.

use once_cell::sync::Lazy;
use serial::prelude::*;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::RwLock;
use std::time::Duration;

use modbus_register_engine::{
    generate_ascii_frame, parse_ascii_frame,
    server::{storage::ModbusStorageFull, ModbusFrame},
    ModbusFrameBuf, ModbusProto,
};

static CONTEXT: Lazy<RwLock<ModbusStorageFull>> = Lazy::new(<_>::default);

const MAX_ASCII_FRAME_LEN: usize = 513;

fn read_request(reader: &mut impl BufRead, frame: &mut Vec<u8>) -> io::Result<bool> {
    frame.clear();
    for byte in reader.bytes() {
        let byte = byte?;
        if byte == b':' {
            frame.clear();
        } else if frame.is_empty() {
            continue;
        }
        frame.push(byte);
        if frame.ends_with(b"\r\n") {
            frame.truncate(frame.len() - 2);
            return Ok(true);
        }
        if frame.len() == MAX_ASCII_FRAME_LEN {
            frame.clear();
        }
    }
    Ok(false)
}

pub fn asciiserver(unit: u8, port: &str) {
    let mut port = serial::open(port).unwrap();
    port.reconfigure(&|settings| {
        (settings.set_baud_rate(serial::Baud9600).unwrap());
        settings.set_char_size(serial::Bits8);
        settings.set_parity(serial::ParityNone);
        settings.set_stop_bits(serial::Stop1);
        settings.set_flow_control(serial::FlowNone);
        Ok(())
    })
    .unwrap();
    // Keep compatibility with Rust versions before Duration::from_hours.
    #[allow(clippy::duration_suboptimal_units)]
    port.set_timeout(Duration::from_secs(3600)).unwrap();
    let mut port = BufReader::new(port);
    let mut ascii_request = Vec::with_capacity(MAX_ASCII_FRAME_LEN);
    while read_request(&mut port, &mut ascii_request).unwrap() {
        let mut buf: ModbusFrameBuf = [0; 256];
        let Ok(decoded_len) = parse_ascii_frame(&ascii_request, ascii_request.len(), &mut buf, 0)
        else {
            println!("unable to decode");
            continue;
        };
        let request = &buf[..usize::from(decoded_len)];
        println!("parsed {} bytes", request.len());
        let mut response = Vec::new();
        let mut frame = ModbusFrame::new(unit, request, ModbusProto::Ascii, &mut response);
        if frame.parse().is_err() {
            println!("server error");
            continue;
        }
        if frame.processing_required {
            let result = if frame.readonly {
                frame.process_read(&*CONTEXT.read().unwrap())
            } else {
                frame.process_write(&mut *CONTEXT.write().unwrap())
            };
            if result.is_err() {
                println!("frame processing error");
                continue;
            }
        }
        if frame.response_required {
            frame.finalize_response().unwrap();
            println!("{:x?}", response);
            let mut response_ascii = Vec::new();
            generate_ascii_frame(&response, &mut response_ascii).unwrap();
            println!("{:x?}", response_ascii);
            port.get_mut().write_all(&response_ascii).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modbus_register_engine::client::ModbusRequest;

    #[test]
    fn reads_each_request_across_serial_read_boundaries() {
        let wire = b":000600101234A4\r\n:010300100001EB\r\n";
        for capacity in [16, 1024] {
            let mut reader = BufReader::with_capacity(capacity, &wire[..]);
            let mut request = Vec::new();
            assert!(read_request(&mut reader, &mut request).unwrap());
            assert_eq!(request, b":000600101234A4");
            assert!(read_request(&mut reader, &mut request).unwrap());
            assert_eq!(request, b":010300100001EB");
            assert!(!read_request(&mut reader, &mut request).unwrap());
        }
    }

    #[test]
    fn reads_a_full_size_register_write() {
        let mut client = ModbusRequest::new(1, ModbusProto::Ascii);
        let mut binary = Vec::new();
        client
            .generate_set_holdings_bulk(16, &[0x1234; 123], &mut binary)
            .unwrap();
        let mut wire = Vec::new();
        generate_ascii_frame(&binary, &mut wire).unwrap();
        assert_eq!(wire.len(), 511);

        let mut reader = wire.as_slice();
        let mut request = Vec::new();
        assert!(read_request(&mut reader, &mut request).unwrap());
        let mut decoded: ModbusFrameBuf = [0; 256];
        let len = parse_ascii_frame(&request, request.len(), &mut decoded, 0).unwrap();
        assert_eq!(&decoded[..usize::from(len)], binary.as_slice());
    }
}
