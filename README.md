# Note Sheet

Note Sheet is a desktop grid for short notes. Empty cells stay at a default size. A cell with text grows its column or row to fit, and is drawn as a card with Apple’s continuous corner. Drag from one cell to another to connect them with a mind-map curve.

## Requirements

- Rust 1.85 or newer (the crate uses the 2024 edition)
- A desktop session (the window uses [egui](https://github.com/emilk/egui) / eframe)

## Run

```bash
cargo run
```

Run the tests with:

```bash
cargo test
```

## Editing

| Action | Result |
| --- | --- |
| Click a cell, then type | Replace that cell |
| Double-click, or press F2 | Edit the existing text |
| Enter | Confirm and move down |
| Esc | Cancel the edit |
| Tab / Shift+Tab | Move right or left |
| Arrow keys | Move the selection |
| Delete or Backspace | Clear the cell, or remove the selected line |

The formula bar shows the raw text of the selected cell. A value that starts with `'` is stored as text, so `'5` stays the word `5` and `'=A1` is not a formula.

## Size

The default cell is 112×28. Content shorter than that does not shrink the cell. Longer text widens the column; a line break makes the row taller. Growth stops at 520×180, and the full text remains in the formula bar. The status line reports whether the selection is still the default size or has grown to fit.

## Formulas

Start a formula with `=`.

`+` adds numbers. If either side is text, `+` joins the words with a single space. A space you already typed is not doubled.

| A1 | B1 | C1 |
| --- | --- | --- |
| hello | world | `=A1+B1` → `hello world` |

| Operator | Meaning |
| --- | --- |
| `+` | Add numbers, or join text with a space |
| `&` | Join text with no extra space (`hello` and `world` become `helloworld`) |
| `-` `*` `/` | Arithmetic. Division by zero is `#DIV/0!` |
| `=` `==` `<>` `!=` | Equal or not equal |
| `<` `>` `<=` `>=` | Order. Numbers compare numerically. Words compare as text |

Parentheses work: `=(2+3)*4` is `20`, and `=2+3*4` is `14`.

| Function | Meaning |
| --- | --- |
| `SUM(A1:B2)` | Sum of numbers in a range or argument list. Words are skipped |
| `AVERAGE` / `AVG` | Mean of the numbers |
| `MIN` / `MAX` | Smallest or largest number |
| `CONCAT(A1,B1)` | Join text with a space, same rule as `+` |
| `COUNT` | How many numbers |
| `COUNTA` | How many non-empty values |

A reference outside the sheet is `#REF!`. A formula that refers to itself is `#CYCLE!`. A broken formula is `#PARSE!`. An unknown function name is `#NAME!`.

## Compare

Shift+click a second cell, or hold Shift and press an arrow key. The bar under the formula line states which value is less, greater, or equal.

The same comparison can live in a cell: `=A1=B1`, `=A1<>B1`, `=A1<B1`. The result is `TRUE` or `FALSE`.

## Mind-map lines

A filled cell is a rounded card. Empty cells stay on the square grid.

Each cell has a teal dot on its right edge. Drag that dot onto another cell and release. The curve leaves one edge, bows, and arrives on the other. Option-drag from a cell does the same thing.

Click a curve, away from a card, to select it. Delete or Backspace removes the selected curve. A cell cannot be linked to itself, and a pair of cells keeps a single line.

## Layout

The sheet is 26 columns (A–Z) and 200 rows. Values live in memory for the session; closing the window clears them.

| Module | Responsibility |
| --- | --- |
| `src/app.rs` | Window, editing, and painting |
| `src/sheet.rs` | Cell storage and recalculation |
| `src/formula.rs` | Parser and evaluator |
| `src/layout.rs` | Default size and content-based column and row sizes |
| `src/draw.rs` | Continuous corners and mind-map curves |
| `src/addr.rs` | Addresses such as `A1` |
