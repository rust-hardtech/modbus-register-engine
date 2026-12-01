#![cfg(feature = "std")]

use modbus_register_engine::{
    client::ModbusRequest,
    server::{context::ModbusContext, storage::ModbusStorage, ModbusFrame},
    ModbusProto,
};

fn apply_write(client: &ModbusRequest, request: &[u8], context: &mut impl ModbusContext) {
    assert_eq!(request.len(), 259);
    assert_eq!(u16::from_be_bytes([request[4], request[5]]), 253);

    let mut response = Vec::new();
    let mut frame = ModbusFrame::new(1, request, ModbusProto::TcpUdp, &mut response);
    frame.parse().unwrap();
    assert!(frame.processing_required && frame.response_required && !frame.readonly);
    frame.process_write(context).unwrap();
    frame.finalize_response().unwrap();
    client.parse_ok(&response).unwrap();
    assert_eq!(&response[8..], &request[8..12]);
}

#[test]
fn writes_the_maximum_number_of_holding_registers() {
    let mut context = ModbusStorage::<0, 0, 0, 125>::new();
    let mut client = ModbusRequest::new_tcp_udp(1, 1);
    let holdings: Vec<u16> = (0x4200..).take(123).collect();
    let mut request = Vec::new();
    client
        .generate_set_holdings_bulk(1, &holdings, &mut request)
        .unwrap();

    apply_write(&client, &request, &mut context);

    let mut readback = Vec::new();
    context.get_holdings_bulk(1, 123, &mut readback).unwrap();
    assert_eq!(readback, holdings);
    assert_eq!(context.get_holding(0).unwrap(), 0);
    assert_eq!(context.get_holding(124).unwrap(), 0);
}

#[test]
fn writes_the_maximum_number_of_coils() {
    let mut context = ModbusStorage::<1970, 0, 0, 0>::new();
    let mut client = ModbusRequest::new_tcp_udp(1, 1);
    let coils: Vec<bool> = (0..1968).map(|index| index % 3 != 1).collect();
    let mut request = Vec::new();
    client
        .generate_set_coils_bulk(1, &coils, &mut request)
        .unwrap();

    apply_write(&client, &request, &mut context);

    let mut readback = Vec::new();
    context.get_coils_bulk(1, 1968, &mut readback).unwrap();
    assert_eq!(readback, coils);
    assert!(!context.get_coil(0).unwrap());
    assert!(!context.get_coil(1969).unwrap());
}
