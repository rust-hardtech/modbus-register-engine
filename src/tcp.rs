//! Framing for Modbus messages carried over a TCP byte stream.

use std::io::{self, Read};

use crate::consts::{MAX_MBAP_LENGTH, MBAP_PREFIX_LEN};

/// Maximum size of a Modbus TCP application data unit, including its header.
pub const MAX_ADU_LEN: usize = MBAP_PREFIX_LEN + MAX_MBAP_LENGTH as usize;

/// Read one complete Modbus TCP application data unit into `buffer`.
///
/// Returns the exact frame slice, including the MBAP header, or `None` when
/// the reader reaches EOF between frames. Bytes for the next frame stay in
/// the reader. Use the same reader for subsequent calls.
///
/// The function checks the protocol identifier and the MBAP length. It leaves
/// function codes and payload interpretation to the caller.
///
/// # Errors
///
/// Returns [`io::ErrorKind::UnexpectedEof`] if the stream ends mid-frame and
/// [`io::ErrorKind::InvalidData`] if the MBAP header is invalid. On an error,
/// the reader may already have consumed part of the frame.
pub fn read_adu<'buf, R: Read + ?Sized>(
    reader: &mut R,
    buffer: &'buf mut [u8; MAX_ADU_LEN],
) -> io::Result<Option<&'buf [u8]>> {
    let header = &mut buffer[..MBAP_PREFIX_LEN];
    let count = loop {
        match reader.read(header) {
            Ok(0) => return Ok(None),
            Ok(count) => break count,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    };
    reader.read_exact(&mut header[count..])?;

    let length = usize::from(u16::from_be_bytes([header[4], header[5]]));
    if header[2..4] != [0, 0] || !(2..=MAX_ADU_LEN - MBAP_PREFIX_LEN).contains(&length) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid Modbus TCP header",
        ));
    }

    let end = MBAP_PREFIX_LEN + length;
    reader.read_exact(&mut buffer[MBAP_PREFIX_LEN..end])?;
    Ok(Some(&buffer[..end]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUEST: [u8; 12] = [0, 1, 0, 0, 0, 6, 1, 3, 0, 0, 0, 1];
    const RESPONSE: [u8; 11] = [0, 1, 0, 0, 0, 5, 1, 3, 2, 0x12, 0x34];

    #[test]
    fn leaves_the_next_adu_in_the_reader() {
        let wire = [REQUEST.as_slice(), RESPONSE.as_slice()].concat();
        let mut reader = wire.as_slice();
        let mut buffer = [0; MAX_ADU_LEN];

        assert_eq!(
            read_adu(&mut reader, &mut buffer).unwrap(),
            Some(REQUEST.as_slice())
        );
        assert_eq!(
            read_adu(&mut reader, &mut buffer).unwrap(),
            Some(RESPONSE.as_slice())
        );
        assert_eq!(read_adu(&mut reader, &mut buffer).unwrap(), None);
    }

    #[test]
    fn reports_eof_in_the_header_or_body() {
        let mut buffer = [0; MAX_ADU_LEN];
        for end in [4, 10] {
            let err = read_adu(&mut &REQUEST[..end], &mut buffer).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
        }
    }

    #[test]
    fn accepts_the_maximum_tcp_adu_size() {
        let mut wire = [0; MAX_ADU_LEN];
        wire[..8].copy_from_slice(&[0, 1, 0, 0, 0, 254, 1, 65]);
        let mut buffer = [0; MAX_ADU_LEN];

        assert_eq!(
            read_adu(&mut wire.as_slice(), &mut buffer).unwrap(),
            Some(wire.as_slice())
        );
    }

    #[test]
    fn rejects_a_header_without_a_modbus_pdu() {
        let mut reader = &[0, 1, 0, 0, 0, 1][..];
        let mut buffer = [0; MAX_ADU_LEN];
        let err = read_adu(&mut reader, &mut buffer).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }
}
