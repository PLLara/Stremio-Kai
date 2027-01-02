//! Intervalos HTTP do player e da retomada. O fim que devolvemos é exclusivo.
pub(super) fn bytes(header: &str, size: u64) -> Option<(u64, u64)> {
    fn number(s: &str) -> Option<u64> {
        s.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| s.parse().ok())?
    }
    let (unit, range) = header.trim().split_once('=')?;
    if !unit.eq_ignore_ascii_case("bytes") || size == 0 {
        return None;
    }
    let (first, last) = range.trim().split_once('-')?;
    if first.is_empty() {
        let suffix = number(last)?;
        return (suffix > 0).then_some((size.saturating_sub(suffix), size));
    }
    let start = number(first)?;
    let end = if last.is_empty() {
        size
    } else {
        number(last)?.saturating_add(1).min(size)
    };
    (start < end).then_some((start, end))
}

#[cfg(test)]
mod tests {
    use super::bytes;

    #[test]
    fn media_player_and_resume() {
        assert_eq!(bytes("bytes=0-0", 47), Some((0, 1)));
        assert_eq!(bytes("bytes=10-19", 47), Some((10, 20)));
        assert_eq!(bytes("bytes=19-", 47), Some((19, 47)));
        assert_eq!(bytes("bytes=-5", 47), Some((42, 47)));
        assert_eq!(bytes("bytes=-100", 47), Some((0, 47)));
        assert_eq!(bytes("bytes=46-18446744073709551615", 47), Some((46, 47)));
        assert_eq!(
            bytes("BYTES=4294967296-", 5_000_000_000),
            Some((4294967296, 5_000_000_000))
        );
    }

    #[test]
    fn rejects_invalid_or_unsatisfiable_ranges() {
        for header in [
            "bytes=-",
            "bytes=-0",
            "bytes=47-",
            "bytes=2-1",
            "items=0-",
            "bytes=+1-2",
            "bytes=0-2,8-9",
            "bytes=0--",
            "bytes=18446744073709551616-",
        ] {
            assert_eq!(bytes(header, 47), None, "{header}");
        }
        assert_eq!(bytes("bytes=0-", 0), None);
    }
}
