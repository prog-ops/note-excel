// Mine: cell storage and recalculation.
// Mind-map lines between cells are drawn by the UI. They are not formula values.

use crate::addr::CellAddr;
use crate::formula::{CellSource, EvalError, Value, interpret};
use std::collections::HashMap;

pub const COL_COUNT: usize = 26;
pub const ROW_COUNT: usize = 200;

#[derive(Clone, Debug)]
pub struct Sheet {
    cols: usize,
    rows: usize,
    raw: HashMap<CellAddr, String>,
    values: HashMap<CellAddr, Value>,
}

impl Sheet {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            raw: HashMap::new(),
            values: HashMap::new(),
        }
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn set(&mut self, addr: CellAddr, raw: String) {
        if !self.in_bounds(addr) {
            return;
        }
        if raw.is_empty() {
            self.raw.remove(&addr);
        } else {
            self.raw.insert(addr, raw);
        }
        self.recalc();
    }

    pub fn raw(&self, addr: CellAddr) -> String {
        self.raw.get(&addr).cloned().unwrap_or_default()
    }

    pub fn value(&self, addr: CellAddr) -> Value {
        self.values.get(&addr).cloned().unwrap_or(Value::Empty)
    }

    pub fn display(&self, addr: CellAddr) -> String {
        self.value(addr).display()
    }

    pub fn entries(&self) -> impl Iterator<Item = (CellAddr, &str)> {
        self.raw.iter().map(|(addr, raw)| (*addr, raw.as_str()))
    }

    pub fn in_bounds(&self, addr: CellAddr) -> bool {
        addr.col < self.cols && addr.row < self.rows
    }

    fn recalc(&mut self) {
        let seeds: Vec<CellAddr> = self.raw.keys().copied().collect();
        let mut walk = EvalWalk {
            raw: &self.raw,
            values: HashMap::new(),
            stack: Vec::new(),
            cols: self.cols,
            rows: self.rows,
        };
        for addr in seeds {
            walk.cell(addr);
        }
        walk.values
            .retain(|_, value| !matches!(value, Value::Empty));
        self.values = walk.values;
    }
}

struct EvalWalk<'a> {
    raw: &'a HashMap<CellAddr, String>,
    values: HashMap<CellAddr, Value>,
    stack: Vec<CellAddr>,
    cols: usize,
    rows: usize,
}

impl CellSource for EvalWalk<'_> {
    fn cell(&mut self, addr: CellAddr) -> Value {
        if addr.col >= self.cols || addr.row >= self.rows {
            return Value::Error(EvalError::Ref);
        }
        if let Some(value) = self.values.get(&addr) {
            return value.clone();
        }
        if self.stack.contains(&addr) {
            return Value::Error(EvalError::Cycle);
        }
        let raw = self.raw.get(&addr).cloned().unwrap_or_default();
        self.stack.push(addr);
        let value = interpret(&raw, self);
        self.stack.pop();
        self.values.insert(addr, value.clone());
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(label: &str) -> CellAddr {
        CellAddr::parse(label).unwrap()
    }

    #[test]
    fn note_concat_and_numeric_add_live_on_the_sheet() {
        let mut sheet = Sheet::new(COL_COUNT, ROW_COUNT);
        sheet.set(addr("A1"), "hello".into());
        sheet.set(addr("B1"), "world".into());
        sheet.set(addr("C1"), "=A1+B1".into());
        sheet.set(addr("A2"), "10".into());
        sheet.set(addr("B2"), "4".into());
        sheet.set(addr("C2"), "=A2+B2".into());
        sheet.set(addr("D1"), "=A1=B1".into());
        sheet.set(addr("E1"), "=A1<>B1".into());
        sheet.set(addr("D2"), "=A2>B2".into());

        assert_eq!(sheet.display(addr("C1")), "hello world");
        assert_eq!(sheet.display(addr("C2")), "14");
        assert_eq!(sheet.display(addr("D1")), "FALSE");
        assert_eq!(sheet.display(addr("E1")), "TRUE");
        assert_eq!(sheet.display(addr("D2")), "TRUE");
    }

    #[test]
    fn clearing_a_cell_updates_dependents() {
        let mut sheet = Sheet::new(4, 4);
        sheet.set(addr("A1"), "hello".into());
        sheet.set(addr("B1"), "world".into());
        sheet.set(addr("C1"), "=A1+B1".into());
        sheet.set(addr("B1"), String::new());
        assert_eq!(sheet.display(addr("C1")), "hello");
        assert_eq!(sheet.raw(addr("B1")), "");
    }

    #[test]
    fn cycles_and_refs_outside_the_sheet() {
        let mut sheet = Sheet::new(4, 4);
        sheet.set(addr("A1"), "=B1".into());
        sheet.set(addr("B1"), "=A1".into());
        assert_eq!(sheet.display(addr("A1")), "#CYCLE!");
        assert_eq!(sheet.display(addr("B1")), "#CYCLE!");
        sheet.set(addr("C1"), "=AA1".into());
        assert_eq!(sheet.display(addr("C1")), "#REF!");
        sheet.set(addr("C2"), "=A99".into());
        assert_eq!(sheet.display(addr("C2")), "#REF!");
    }

    #[test]
    fn apostrophe_keeps_digits_as_text_so_plus_joins() {
        let mut sheet = Sheet::new(4, 4);
        sheet.set(addr("A1"), "'5".into());
        sheet.set(addr("B1"), "1".into());
        sheet.set(addr("C1"), "=A1+B1".into());
        assert_eq!(sheet.display(addr("A1")), "5");
        assert_eq!(sheet.display(addr("C1")), "5 1");
    }
}
