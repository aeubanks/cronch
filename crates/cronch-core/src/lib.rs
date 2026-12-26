use std::num::NonZeroU16;

#[must_use]
pub const fn nz_u16(value: u16) -> Option<NonZeroU16> {
    NonZeroU16::new(value)
}

#[cfg(test)]
mod tests {
    use super::nz_u16;

    #[test]
    fn nz_u16_validates_non_zero_values() {
        assert!(nz_u16(0).is_none());
        let valid = nz_u16(42).expect("non-zero value");
        assert_eq!(valid.get(), 42);
    }
}
