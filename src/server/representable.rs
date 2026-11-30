// Modified for Modbus Register Engine: crate path in Rustdoc examples.

/// Implemented for structs that can be represented using u16 registers.
/// It is highly recommended that implementors of this type ensure that
/// [`RegisterRepresentable::to_registers_sequential`] and
/// [`RegisterRepresentable::from_registers_sequential`] are exact
/// inverses of each other.
#[allow(clippy::module_name_repetitions)]
pub trait RegisterRepresentable<const N: usize> {
    /// Convert this type into a sequence of `u16`s which can be loaded
    /// into modbus registers. (From lower to higher addresses)
    fn to_registers_sequential(&self) -> [u16; N];
    /// Extract this type from a sequence of `u16`s taken from sequential
    /// modbus registers. (From lower to higher addresses)
    fn from_registers_sequential(value: &[u16; N]) -> Self;
}

/// The other side of [`RegisterRepresentable`], similar to how the
/// [`Into`] trait is the other side of Rust's [`From`] trait. This
/// trait is implemented on u16 buffers that can be converted to/from a
/// [`RegisterRepresentable`] type.
///
/// This trait is automatically implemented using a blanket impl. Do not
/// implement this trait manually.
pub trait RegisterBuffer<const N: usize, T: RegisterRepresentable<N>> {
    /// Convert this buffer into the represented type.
    fn to_represented(&self) -> T;
    /// Convert the represented type into an instance of this buffer.
    fn from_represented(value: &T) -> Self;
    /// Convert the represented type to its u16 registers representation,
    /// then copy that value into this buffer.
    fn copy_from_represented(&mut self, value: &T);
}

impl<const N: usize, T: RegisterRepresentable<N>> RegisterBuffer<N, T> for [u16; N] {
    fn to_represented(&self) -> T {
        T::from_registers_sequential(self)
    }
    fn from_represented(value: &T) -> Self {
        value.to_registers_sequential()
    }
    fn copy_from_represented(&mut self, value: &T) {
        self.copy_from_slice(value.to_registers_sequential().as_slice());
    }
}

pub mod representations {
    //! Word-order representations of [`u32`], [`u64`] and [`f32`] in 16-bit registers.
    //!
    //! Big endian puts the most significant word at the lowest address. Little
    //! endian puts the least significant word there. For example, `0x1122_3344`
    //! is `[0x1122, 0x3344]` in big endian and `[0x3344, 0x1122]` in little endian.
    //! Each register still sends its most significant byte first.
    //!
    //! [`F32BigEndian`] and [`F32LittleEndian`] use the IEEE 754 bit pattern and
    //! work with the [`ModbusContext`](crate::server::context::ModbusContext)
    //! representable helpers for input and holding registers.
    //!
    //! # Example
    //! ```rust
    //! # use modbus_register_engine::server::storage::ModbusStorageFull;
    //! # use modbus_register_engine::server::representations::{ U32LittleEndian, U32BigEndian };
    //! # use modbus_register_engine::server::representable::*;
    //! # use modbus_register_engine::server::context::ModbusContext;
    //! // note: in an actual application you would initialise the context globally
    //! // or in some other way.
    //! let mut ctx = ModbusStorageFull::default();
    //! let to_be_stored: u32 = 123u32;
    //! // store the value as little endian at address 1.
    //! ctx.set_inputs_from_representable(1, &U32LittleEndian(to_be_stored)).unwrap();
    //! // we can read it back from address 1
    //! let read: U32LittleEndian = ctx.get_inputs_as_representable(1).unwrap();
    //! assert_eq!(U32LittleEndian(to_be_stored), read);
    //! // we can read it back using big endian as well, but this would give us the
    //! // value with first and last 16 bits swapped
    //! let read: U32BigEndian = ctx.get_inputs_as_representable(1).unwrap();
    //! assert_eq!(to_be_stored, (read.0 << 16) | (read.0 >> 16));
    //! ```
    use super::RegisterRepresentable;
    #[cfg(feature = "with_bincode")]
    use bincode::{Decode, Encode};
    #[cfg(feature = "with_serde")]
    use serde::{Deserialize, Serialize};

    /// A [`u32`] represented in 2 [`u16`] registers in big endian.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    #[cfg_attr(feature = "with_serde", derive(Deserialize, Serialize))]
    #[cfg_attr(feature = "with_bincode", derive(Decode, Encode))]
    #[cfg_attr(feature = "defmt", derive(defmt::Format))]
    pub struct U32BigEndian(pub u32);
    impl RegisterRepresentable<2> for U32BigEndian {
        #[allow(clippy::cast_possible_truncation)]
        fn to_registers_sequential(&self) -> [u16; 2] {
            [(self.0 >> 16) as u16, self.0 as u16]
        }
        fn from_registers_sequential(value: &[u16; 2]) -> Self {
            Self(((u32::from(value[0])) << 16) | (u32::from(value[1])))
        }
    }

    /// A [`u32`] represented in 2 [`u16`] registers in little endian.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    #[cfg_attr(feature = "with_serde", derive(Deserialize, Serialize))]
    #[cfg_attr(feature = "with_bincode", derive(Decode, Encode))]
    #[cfg_attr(feature = "defmt", derive(defmt::Format))]
    pub struct U32LittleEndian(pub u32);
    impl RegisterRepresentable<2> for U32LittleEndian {
        #[allow(clippy::cast_possible_truncation)]
        fn to_registers_sequential(&self) -> [u16; 2] {
            [self.0 as u16, (self.0 >> 16) as u16]
        }
        fn from_registers_sequential(value: &[u16; 2]) -> Self {
            Self((u32::from(value[0])) | ((u32::from(value[1])) << 16))
        }
    }

    /// An IEEE 754 [`f32`] stored with its high 16-bit word at the lower address.
    #[derive(Debug, Clone, Copy, PartialEq)]
    #[cfg_attr(feature = "with_serde", derive(Deserialize, Serialize))]
    #[cfg_attr(feature = "with_bincode", derive(Decode, Encode))]
    #[cfg_attr(feature = "defmt", derive(defmt::Format))]
    pub struct F32BigEndian(pub f32);
    impl RegisterRepresentable<2> for F32BigEndian {
        fn to_registers_sequential(&self) -> [u16; 2] {
            U32BigEndian(self.0.to_bits()).to_registers_sequential()
        }

        fn from_registers_sequential(value: &[u16; 2]) -> Self {
            let bits = U32BigEndian::from_registers_sequential(value).0;
            Self(f32::from_bits(bits))
        }
    }

    /// An IEEE 754 [`f32`] stored with its low 16-bit word at the lower address.
    #[derive(Debug, Clone, Copy, PartialEq)]
    #[cfg_attr(feature = "with_serde", derive(Deserialize, Serialize))]
    #[cfg_attr(feature = "with_bincode", derive(Decode, Encode))]
    #[cfg_attr(feature = "defmt", derive(defmt::Format))]
    pub struct F32LittleEndian(pub f32);
    impl RegisterRepresentable<2> for F32LittleEndian {
        fn to_registers_sequential(&self) -> [u16; 2] {
            U32LittleEndian(self.0.to_bits()).to_registers_sequential()
        }

        fn from_registers_sequential(value: &[u16; 2]) -> Self {
            let bits = U32LittleEndian::from_registers_sequential(value).0;
            Self(f32::from_bits(bits))
        }
    }

    /// A [`u64`] represented in 4 [`u16`] registers in big endian.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    #[cfg_attr(feature = "with_serde", derive(Deserialize, Serialize))]
    #[cfg_attr(feature = "with_bincode", derive(Decode, Encode))]
    #[cfg_attr(feature = "defmt", derive(defmt::Format))]
    pub struct U64BigEndian(pub u64);
    impl RegisterRepresentable<4> for U64BigEndian {
        #[allow(clippy::cast_possible_truncation)]
        fn to_registers_sequential(&self) -> [u16; 4] {
            [
                ((self.0 & 0xFFFF_0000_0000_0000) >> 48) as u16,
                ((self.0 & 0x0000_FFFF_0000_0000) >> 32) as u16,
                ((self.0 & 0x0000_0000_FFFF_0000) >> 16) as u16,
                self.0 as u16,
            ]
        }
        fn from_registers_sequential(value: &[u16; 4]) -> Self {
            Self(
                (u64::from(value[0]) << 48)
                    | (u64::from(value[1]) << 32)
                    | (u64::from(value[2]) << 16)
                    | u64::from(value[3]),
            )
        }
    }
    /// A [`u64`] represented in 4 [`u16`] registers in little endian.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    #[cfg_attr(feature = "with_serde", derive(Deserialize, Serialize))]
    #[cfg_attr(feature = "with_bincode", derive(Decode, Encode))]
    #[cfg_attr(feature = "defmt", derive(defmt::Format))]
    pub struct U64LittleEndian(pub u64);
    impl RegisterRepresentable<4> for U64LittleEndian {
        #[allow(clippy::cast_possible_truncation)]
        fn to_registers_sequential(&self) -> [u16; 4] {
            [
                self.0 as u16,
                ((self.0 & 0x0000_0000_FFFF_0000) >> 16) as u16,
                ((self.0 & 0x0000_FFFF_0000_0000) >> 32) as u16,
                ((self.0 & 0xFFFF_0000_0000_0000) >> 48) as u16,
            ]
        }
        fn from_registers_sequential(value: &[u16; 4]) -> Self {
            Self(
                u64::from(value[0])
                    | (u64::from(value[1]) << 16)
                    | (u64::from(value[2]) << 32)
                    | (u64::from(value[3]) << 48),
            )
        }
    }

    #[cfg(test)]
    mod tests {
        use super::super::RegisterBuffer;
        #[allow(clippy::wildcard_imports)]
        use super::*;
        #[test]
        fn test_u32_big_small_endian() {
            let value: u32 = 0x1111_2222;
            let big_endian = U32BigEndian(value).to_registers_sequential();
            assert_eq!(
                <[u16; 2] as RegisterBuffer<2, U32BigEndian>>::to_represented(&big_endian),
                U32BigEndian(value)
            );
            let little_endian = U32LittleEndian(value).to_registers_sequential();
            assert_eq!(
                <[u16; 2] as RegisterBuffer<2, U32LittleEndian>>::to_represented(&little_endian),
                U32LittleEndian(value)
            );
            assert_eq!(big_endian[0], little_endian[1]);
            assert_eq!(big_endian[1], little_endian[0]);

            assert_eq!(little_endian[0], 0x2222u16);
            assert_eq!(little_endian[1], 0x1111u16);
        }

        #[test]
        fn test_f32_word_order_preserves_bits() {
            for (bits, high_first) in [
                (0xC145_6789, [0xC145, 0x6789]),
                (0x8000_0000, [0x8000, 0x0000]), // Negative zero
                (0x7FC1_2345, [0x7FC1, 0x2345]), // Quiet NaN with a payload
            ] {
                let value = f32::from_bits(bits);
                let [high, low] = high_first;
                let low_first = [low, high];
                assert_eq!(F32BigEndian(value).to_registers_sequential(), high_first);
                assert_eq!(F32LittleEndian(value).to_registers_sequential(), low_first);
                let big = F32BigEndian::from_registers_sequential(&high_first);
                let little = F32LittleEndian::from_registers_sequential(&low_first);
                assert_eq!(big.0.to_bits(), bits);
                assert_eq!(little.0.to_bits(), bits);
            }
        }

        #[test]
        fn test_u64_big_small_endian() {
            let value: u64 = 0x1111_2222_3333_4444;
            let big_endian = U64BigEndian(value).to_registers_sequential();
            assert_eq!(
                <[u16; 4] as RegisterBuffer<4, U64BigEndian>>::to_represented(&big_endian),
                U64BigEndian(value)
            );
            let little_endian = U64LittleEndian(value).to_registers_sequential();
            assert_eq!(
                <[u16; 4] as RegisterBuffer<4, U64LittleEndian>>::to_represented(&little_endian),
                U64LittleEndian(value)
            );
            assert_eq!(big_endian[0], little_endian[3]);
            assert_eq!(big_endian[1], little_endian[2]);
            assert_eq!(big_endian[2], little_endian[1]);
            assert_eq!(big_endian[3], little_endian[0]);

            assert_eq!(little_endian[0], 0x4444u16);
            assert_eq!(little_endian[1], 0x3333u16);
            assert_eq!(little_endian[2], 0x2222u16);
            assert_eq!(little_endian[3], 0x1111u16);
        }
    }
}
