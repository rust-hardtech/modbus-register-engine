// Modified for Modbus Register Engine: decode the standard gateway exception codes.

use core::num::TryFromIntError;

use crate::consts::ModbusErrorCode;

#[allow(clippy::module_name_repetitions)]
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ErrorKind {
    OOB,
    OOBContext,
    FrameBroken,
    FrameCRCError,
    IllegalFunction,
    IllegalDataAddress,
    IllegalDataValue,
    SlaveDeviceFailure,
    Acknowledge,
    SlaveDeviceBusy,
    NegativeAcknowledge,
    MemoryParityError,
    GatewayPathUnavailable,
    GatewayTargetFailed,
    CommunicationError,
    UnknownError,
    Utf8Error,
    ReadCallOnWriteFrame,
    WriteCallOnReadFrame,
}

impl ErrorKind {
    /// Decodes a Modbus exception byte. Unknown codes map to [`Self::UnknownError`].
    pub fn from_modbus_error(code: u8) -> Self {
        match ModbusErrorCode::try_from(code) {
            Ok(ModbusErrorCode::IllegalFunction) => Self::IllegalFunction,
            Ok(ModbusErrorCode::IllegalDataAddress) => Self::IllegalDataAddress,
            Ok(ModbusErrorCode::IllegalDataValue) => Self::IllegalDataValue,
            Ok(ModbusErrorCode::SlaveDeviceFailure) => Self::SlaveDeviceFailure,
            Ok(ModbusErrorCode::Acknowledge) => Self::Acknowledge,
            Ok(ModbusErrorCode::SlaveDeviceBusy) => Self::SlaveDeviceBusy,
            Ok(ModbusErrorCode::NegativeAcknowledge) => Self::NegativeAcknowledge,
            Ok(ModbusErrorCode::MemoryParityError) => Self::MemoryParityError,
            Ok(ModbusErrorCode::GatewayPathUnavailable) => Self::GatewayPathUnavailable,
            Ok(ModbusErrorCode::GatewayTargetFailed) => Self::GatewayTargetFailed,
            Ok(ModbusErrorCode::NoError | ModbusErrorCode::InvalidCrc) | Err(_) => {
                Self::UnknownError
            }
        }
    }

    pub fn is_modbus_error(&self) -> bool {
        matches!(
            self,
            Self::IllegalFunction
                | Self::IllegalDataAddress
                | Self::IllegalDataValue
                | Self::SlaveDeviceFailure
                | Self::Acknowledge
                | Self::SlaveDeviceBusy
                | Self::NegativeAcknowledge
                | Self::MemoryParityError
                | Self::GatewayPathUnavailable
                | Self::GatewayTargetFailed
                | Self::CommunicationError
        )
    }

    pub fn to_modbus_error(&self) -> Result<ModbusErrorCode, ErrorKind> {
        match self {
            Self::IllegalFunction => Ok(ModbusErrorCode::IllegalFunction),
            Self::IllegalDataAddress => Ok(ModbusErrorCode::IllegalDataAddress),
            Self::IllegalDataValue => Ok(ModbusErrorCode::IllegalDataValue),
            Self::SlaveDeviceFailure => Ok(ModbusErrorCode::SlaveDeviceFailure),
            Self::Acknowledge => Ok(ModbusErrorCode::Acknowledge),
            Self::SlaveDeviceBusy => Ok(ModbusErrorCode::SlaveDeviceBusy),
            Self::NegativeAcknowledge => Ok(ModbusErrorCode::NegativeAcknowledge),
            Self::MemoryParityError => Ok(ModbusErrorCode::MemoryParityError),
            Self::GatewayPathUnavailable => Ok(ModbusErrorCode::GatewayPathUnavailable),
            Self::GatewayTargetFailed => Ok(ModbusErrorCode::GatewayTargetFailed),
            Self::CommunicationError => Ok(ModbusErrorCode::InvalidCrc),
            _ => Err(*self),
        }
    }
}

impl core::fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let msg: &str = match self {
            ErrorKind::OOB => "OUT OF BUFFER",
            ErrorKind::OOBContext => "OUT OF BUFFER IN CONTEXT",
            ErrorKind::FrameBroken => "FRAME BROKEN",
            ErrorKind::FrameCRCError => "FRAME CRC ERROR",
            ErrorKind::IllegalFunction => "MODBUS ERROR CODE 01 - ILLEGAL FUNCTION",
            ErrorKind::IllegalDataAddress => "MODBUS ERROR CODE 02 - ILLEGAL DATA ADDRESS",
            ErrorKind::IllegalDataValue => "MODBUS ERROR CODE 03 - ILLEGAL DATA VALUE",
            ErrorKind::SlaveDeviceFailure => "MODBUS ERROR CODE 04 - SLAVE DEVICE FAILURE",
            ErrorKind::Acknowledge => "MODBUS ERROR CODE 05 - ACKNOWLEDGE",
            ErrorKind::SlaveDeviceBusy => "MODBUS ERROR CODE 06 - SLAVE DEVICE BUSY",
            ErrorKind::NegativeAcknowledge => "MODBUS ERROR CODE 07 - NEGATIVE ACKNOWLEDGE",
            ErrorKind::MemoryParityError => "MODBUS ERROR CODE 08 - MEMORY PARITY ERROR",
            ErrorKind::GatewayPathUnavailable => "MODBUS ERROR CODE 10 - GATEWAY PATH UNAVAILABLE",
            ErrorKind::GatewayTargetFailed => {
                "MODBUS ERROR CODE 11 - GATEWAY TARGET DEVICE FAILED TO RESPOND"
            }
            ErrorKind::CommunicationError => {
                "MODBUS ERROR CODE 21 - Response CRC did not match calculated CRC"
            }
            ErrorKind::UnknownError => "UNKNOWN MODBUS ERROR",
            ErrorKind::Utf8Error => "UTF8 CONVERTION ERROR",
            ErrorKind::ReadCallOnWriteFrame => {
                "FRAME DESCRIBING WRITE HAD FUNCTION CALLED FOR FRAMES DESCRIBING READ"
            }
            ErrorKind::WriteCallOnReadFrame => {
                "FRAME DESCRIBING READ HAD FUNCTION CALLED FOR FRAMES DESCRIBING WRITE"
            }
        };
        write!(f, "{}", msg)
    }
}

impl From<TryFromIntError> for ErrorKind {
    fn from(_: TryFromIntError) -> Self {
        ErrorKind::OOB
    }
}

impl core::error::Error for ErrorKind {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{client::ModbusRequest, server::ModbusFrame, ModbusProto};
    use fixedvec::{alloc_stack, FixedVec};

    #[test]
    fn gateway_exceptions_match_standard_holding_register_replies() {
        const UNIT_ID: u8 = 1;
        const TRANSACTION_ID: u16 = 0x1234;

        let mut client = ModbusRequest::new_tcp_udp(UNIT_ID, TRANSACTION_ID);
        let mut request_mem = alloc_stack!([u8; 12]);
        let mut request = FixedVec::new(&mut request_mem);
        client.generate_get_holdings(10, 1, &mut request).unwrap();

        let mut values_mem = alloc_stack!([u16; 1]);
        let mut values = FixedVec::new(&mut values_mem);
        let normal_reply = [0x12, 0x34, 0, 0, 0, 5, UNIT_ID, 0x03, 2, 0x01, 0xA4];
        client.parse_u16(&normal_reply, &mut values).unwrap();
        assert_eq!(values.as_slice(), &[420]);

        let cases = [
            (
                0x0A,
                ErrorKind::GatewayPathUnavailable,
                ModbusErrorCode::GatewayPathUnavailable,
            ),
            (
                0x0B,
                ErrorKind::GatewayTargetFailed,
                ModbusErrorCode::GatewayTargetFailed,
            ),
            (
                0x02,
                ErrorKind::IllegalDataAddress,
                ModbusErrorCode::IllegalDataAddress,
            ),
        ];
        let observed = cases.map(|(wire_code, kind, _)| {
            let reply = [0x12, 0x34, 0, 0, 0, 3, UNIT_ID, 0x83, wire_code];
            let decoded = client.parse_u16(&reply, &mut values);

            let mut response_mem = alloc_stack!([u8; 9]);
            let mut response = FixedVec::new(&mut response_mem);
            let mut server =
                ModbusFrame::new(UNIT_ID, request.as_slice(), ModbusProto::TcpUdp, &mut response);
            server.parse().unwrap();
            server.set_modbus_error_if_unset(&kind).unwrap();
            server.finalize_response().unwrap();
            let encoded: [u8; 9] = response.as_slice().try_into().unwrap();

            #[cfg(feature = "std")]
            std::println!(
                "FC03 wire exception {wire_code:#04X} decoded as {decoded:?}; server encoded {kind:?} as {:#04X}",
                encoded[8]
            );

            (decoded, ModbusErrorCode::try_from(wire_code), encoded)
        });
        let expected = cases.map(|(wire_code, kind, code)| {
            (
                Err(kind),
                Ok(code),
                [0x12, 0x34, 0, 0, 0, 3, UNIT_ID, 0x83, wire_code],
            )
        });
        assert_eq!(observed, expected);
        assert_eq!(values.as_slice(), &[420]);
        for old_code in [0x09, 0x10] {
            assert_eq!(
                ModbusErrorCode::try_from(old_code),
                Err(ErrorKind::UnknownError)
            );
            assert_eq!(
                ErrorKind::from_modbus_error(old_code),
                ErrorKind::UnknownError
            );
        }
    }
}
