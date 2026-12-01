// Modified for Modbus Register Engine: crate import path.

use once_cell::sync::Lazy;
use std::net::UdpSocket;
use std::sync::RwLock;

use modbus_register_engine::{
    server::{storage::ModbusStorageFull, ModbusFrame},
    tcp::MAX_ADU_LEN,
    ModbusProto,
};

static CONTEXT: Lazy<RwLock<ModbusStorageFull>> = Lazy::new(<_>::default);

pub fn udpserver(unit: u8, listen: &str) {
    let socket = UdpSocket::bind(listen).unwrap();
    loop {
        let mut buf = [0; MAX_ADU_LEN];
        let (received, src) = socket.recv_from(&mut buf).unwrap();
        println!("got packet");
        let mut response = Vec::new();
        let mut frame =
            ModbusFrame::new(unit, &buf[..received], ModbusProto::TcpUdp, &mut response);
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
            println!("{:x?}", response.as_slice());
            socket.send_to(response.as_slice(), src).unwrap();
        }
    }
}
