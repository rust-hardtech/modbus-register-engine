// Modified for Modbus Register Engine: crate import path.

use once_cell::sync::Lazy;
use std::io::Write;
use std::net::TcpListener;
use std::sync::RwLock;
use std::thread;

use modbus_register_engine::{
    server::{storage::ModbusStorageFull, ModbusFrame},
    tcp::{read_adu, MAX_ADU_LEN},
    ModbusProto,
};

// pub for README example
pub static CONTEXT: Lazy<RwLock<ModbusStorageFull>> = Lazy::new(<_>::default);

pub fn tcpserver(unit: u8, listen: &str) {
    let listener = TcpListener::bind(listen).unwrap();
    println!("listening started, ready to accept");
    for stream in listener.incoming() {
        thread::spawn(move || {
            println!("client connected");
            let mut stream = stream.unwrap();
            let mut buf = [0; MAX_ADU_LEN];
            loop {
                let request = match read_adu(&mut stream, &mut buf) {
                    Ok(Some(request)) => request,
                    Ok(None) => return,
                    Err(err) => {
                        eprintln!("failed to read Modbus TCP request: {err}");
                        return;
                    }
                };
                let mut response = Vec::new(); // for nostd use FixedVec with alloc [u8;256]
                let mut frame = ModbusFrame::new(unit, request, ModbusProto::TcpUdp, &mut response);
                if frame.parse().is_err() {
                    println!("server error");
                    return;
                }
                if frame.processing_required {
                    let result = if frame.readonly {
                        frame.process_read(&*CONTEXT.read().unwrap())
                    } else {
                        frame.process_write(&mut *CONTEXT.write().unwrap())
                    };
                    if result.is_err() {
                        println!("frame processing error");
                        return;
                    }
                }
                if frame.response_required {
                    frame.finalize_response().unwrap();
                    println!("{:x?}", response.as_slice());
                    if stream.write_all(response.as_slice()).is_err() {
                        return;
                    }
                }
            }
        });
    }
}
