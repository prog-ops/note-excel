// Mine: cell addresses such as A1 and B12.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellAddr {
    pub col: usize,
    pub row: usize,
}

impl CellAddr {
    pub fn new(col: usize, row: usize) -> Self {
        Self { col, row }
    }

    pub fn label(self) -> String {
        format!("{}{}", column_name(self.col), self.row + 1)
    }

    /// Parse `A1`, `aa12`, and similar labels. Row numbers are 1-based.
    pub fn parse(input: &str) -> Option<Self> {
        let text = input.trim();
        if text.is_empty() {
            return None;
        }

        let mut letters = String::new();
        let mut rest = text.chars().peekable();
        while let Some(ch) = rest.peek().copied() {
            if ch.is_ascii_alphabetic() {
                letters.push(ch.to_ascii_uppercase());
                rest.next();
            } else {
                break;
            }
        }
        if letters.is_empty() {
            return None;
        }

        let digits: String = rest.collect();
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let row_number: usize = digits.parse().ok()?;
        if row_number == 0 {
            return None;
        }
        let col = column_index(&letters)?;
        Some(Self::new(col, row_number - 1))
    }
}

pub fn column_name(mut col: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, (b'A' + (col % 26) as u8) as char);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    name
}

pub fn column_index(name: &str) -> Option<usize> {
    if name.is_empty() || !name.chars().all(|ch| ch.is_ascii_alphabetic()) {
        return None;
    }
    let mut index = 0usize;
    for ch in name.chars() {
        let value = (ch.to_ascii_uppercase() as u8 - b'A') as usize + 1;
        index = index.checked_mul(26)?.checked_add(value)?;
    }
    index.checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_column_names() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_index("A"), Some(0));
        assert_eq!(column_index("Z"), Some(25));
        assert_eq!(column_index("AA"), Some(26));
        assert_eq!(column_index("ab"), Some(27));
    }

    #[test]
    fn parses_cell_labels() {
        assert_eq!(CellAddr::parse("A1"), Some(CellAddr::new(0, 0)));
        assert_eq!(CellAddr::parse("b12"), Some(CellAddr::new(1, 11)));
        assert_eq!(
            CellAddr::parse("AA10").map(|addr| addr.label()),
            Some("AA10".into())
        );
        assert_eq!(CellAddr::parse("A0"), None);
        assert_eq!(CellAddr::parse("1A"), None);
        assert_eq!(CellAddr::parse("TRUE"), None);
    }
}
