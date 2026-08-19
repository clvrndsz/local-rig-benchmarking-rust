Exactly one function in this crate has had its body replaced with `todo!()`:

    pub fn dedent(s: &str) -> String

It is in `src/indentation.rs` at line 95. Implement it so the crate's tests pass.

Nothing else in this crate is broken. Every other function is already correct.

**You have FIVE `fill_fn` attempts on this function.** Each one runs
`cargo check` and hands back the diagnostics — that compiler round-trip is the
loop, and five of them is plenty if you spend the first one well. Read the
contract before you spend any of them.

Before your first edit, read `~/.agents/skills/rust-repair-loop/ERRORS.md`. It
is a playbook of Rust error codes: each entry gives the canonical fix and a
`Resist:` line naming the wrong fix that looks easier. When the compiler hands
you an error code, look it up there before you change anything.

Follow this loop exactly:

1. Call `contract` with path `src/indentation.rs` and function `dedent`. It returns the
   doc comment, the definition of every type in the signature **with its real
   field and variant names**, and the tests that specify this function. Those
   tests are the specification — read them before writing anything. Do not go
   hunting for tests yourself: they are often inside the same file rather than
   under `tests/`.
2. Call `fill_fn` with the file `src/indentation.rs`, the function `dedent`, and the body.
   Supply only the statements that go inside the braces — no signature, no
   outer braces.
3. `fill_fn` runs `cargo check`, returns the diagnostics, and tells you which
   attempt you are on. If it reports an error, fix that error and call
   `fill_fn` again.
4. When `cargo check` is clean, call `rust_gate` with tier=full.
   **A clean `cargo check` does not mean your code is correct — it only means
   it compiles.** Only the test gate can tell you whether the behaviour is
   right. If a test fails, read the failure and go back to step 2.

If a diagnostic says a variant, field, method or type was **not found**, you
have the wrong name — it is in the type definitions `contract` gave you. Never
guess a second name of the same kind.

Rules:

- Change only the body of `dedent`. Do not edit any other function.
- Never modify a test — not an assertion, not a name, and never add
  `#[ignore]`.
- Do not add dependencies.
- No `todo!()` or `unimplemented!()` may remain.

You are done when `rust_gate` with tier=full reports the test gate passing.
Report that output as your final message.


---

# Carried forward from your earlier attempts

## What is already known about this code

Captured on an earlier attempt — you do not need to re-read it.

# contract for `dedent` — src/indentation.rs:96

/// Removes common leading whitespace from each line.
///
/// This function will look at each non-empty line and determine the
/// maximum amount of whitespace that can be removed from all lines:
///
/// ```
/// use textwrap::dedent;
///
/// assert_eq!(dedent("
///     1st line
///       2nd line
///     3rd line
/// "), "
/// 1st line
///   2nd line
/// 3rd line
/// ");
/// ```
#[allow(unused_variables, unused_mut)]
pub fn dedent(s: &str) -> String

## tests that exercise `dedent` (13)

// src/indentation.rs
fn dedent_empty() {
        assert_eq!(dedent(""), "");
    }

// src/indentation.rs
fn dedent_multi_line() {
        let x = [
            "    foo",
            "  bar",
            "    baz",
        ].join("\n");
        let y = [
            "  foo",
            "bar",
            "  baz"
        ].join("\n");
        assert_eq!(dedent(&x), y);
    }

// src/indentation.rs
fn dedent_empty_line() {
        let x = [
            "    foo",
            "  bar",
            "   ",
            "    baz"
        ].join("\n");
        let y = [
            "  foo",
            "bar",
            "",
            "  baz"
        ].join("\n");
        assert_eq!(dedent(&x), y);
    }

// src/indentation.rs
fn dedent_blank_line() {
        let x = [
            "      foo",
            "",
            "        bar",
            "          foo",
            "          bar",
            "          baz",
        ].join("\n");
        let y = [
            "foo",
            "",
            "  bar",
            "    foo",
            "    bar",
            "    baz",
        ].join("\n");
        assert_eq!(dedent(&x), y);
    }

// src/indentation.rs
fn dedent_whitespace_line() {
        let x = [
            "      foo",
            " ",
            "        bar",
            "          foo",
            "          bar",
            "          baz",
        ].join("\n");
        let y = [
            "foo",
            "",
            "  bar",
            "    foo",
            "    bar",
            "    baz",
        ].join("\n");
        assert_eq!(dedent(&x), y);
    }

// src/indentation.rs
fn dedent_mixed_whitespace() {
        let x = [
            "\tfoo",
            "  bar",
        ].join("\n");
        let y = [
            "\tfoo",
            "  bar",
        ].join("\n");
        assert_eq!(dedent(&x), y);
    }

// src/indentation.rs
fn dedent_tabbed_whitespace() {
        let x = [
            "\t\tfoo",
            "\t\t\tbar",
        ].join("\n");
        let y = [
            "foo",
            "\tbar",
        ].join("\n");
        assert_eq!(dedent(&x), y);
    }

// src/indentation.rs
fn dedent_mixed_tabbed_whitespace() {
        let x = [
            "\t  \tfoo",
            "\t  \t\tbar",
        ].join("\n");
        let y = [
            "foo",
            "\tbar",
        ].join("\n");
        assert_eq!(dedent(&x), y);
    }

// src/indentation.rs
fn dedent_mixed_tabbed_whitespace2() {
        let x = [
            "\t  \tfoo",
            "\t    \tbar",
        ].join("\n");
        let y = [
            "\tfoo",
            "  \tbar",
        ].join("\n");
        assert_eq!(dedent(&x), y);
    }

// src/indentation.rs
fn dedent_preserve_no_terminating_newline() {
        let x = [
            "  foo",
            "    bar",
        ].join("\n");
        let y = [
            "foo",
            "  bar",
        ].join("\n");
        assert_eq!(dedent(&x), y);
    }

// tests/indent.rs
fn test_roundtrip_spaces() {
    // A whitespace prefix should roundtrip with dedent
    for text in ROUNDTRIP_CASES.iter() {
        assert_eq!(&dedent(&indent(text, "    ")), text);
    }
}

// tests/indent.rs
fn test_roundtrip_tabs() {
    // A whitespace prefix should roundtrip with dedent
    for text in ROUNDTRIP_CASES.iter() {
        assert_eq!(&dedent(&indent(text, "\t\t")), text);
    }
}

// tests/indent.rs
fn test_roundtrip_mixed() {
    // A whitespace prefix should roundtrip with dedent
    for text in ROUNDTRIP_CASES.iter() {
        assert_eq!(&dedent(&indent(text, " \t  \t ")), text);
    }
}


## how src/indentation.rs writes its other functions

Shown so the style you write matches the code around it.

fn indent_empty() {
        assert_eq!(indent("\n", "  "), "\n");
    }

fn indent_nonempty() {
        let text = [
            "  foo\n",
            "bar\n",
            "  baz\n",
        ].join("");
        let expected = [
            "//   foo\n",
            "// bar\n",
            "//   baz\n",
        ].join("");
        assert_eq!(indent(&text, "// "), expected);
    }

## Already attempted (7)

Each entry is a body that was sent, and what the tools said about it.
The tool output is quoted exactly as it was returned.

### 1. `dedent` via fill_fn

```rust
    if s.is_empty() {
        return String::new();
    }

    let lines: Vec<&str> = s.lines().collect();
    
    // Find the minimum leading whitespace (excluding empty lines)
    let min_indent = lines.iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.chars().take_while(|c| c.is_whitespace() && *c != '\n').count())
        .min()
        .unwrap_or(0);
    
    // Remove the minimum indent from each line
    lines.iter()
        .map(|line| {
            if line.len() >= min_indent {
                line[min_indent..].to_string()
            } else {
                String::new()
            }
        })
        .collect::<Vec<String>>()
        .join("\n")
```

```
Filled `dedent` in src/indentation.rs. attempt 1 of 1 on `dedent` — LAST attempt on this function · 1 of 15 edits used in this cell.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy ok

GATE test FAILED (2060ms)
  210 passed, 8 failed, 0 ignored

  FAILED indentation::tests::dedent_empty_line at src/indentation.rs:208:9
    thread 'indentation::tests::dedent_empty_line' panicked at src/indentation.rs:208:9:
    assertion `left == right` failed
      left: "  foo\nbar\n \n  baz"
     right: "  foo\nbar\n\n  baz"

  FAILED indentation::tests::dedent_mixed_tabbed_whitespace2 at src/indentation.rs:308:9
    thread 'indentation::tests::dedent_mixed_tabbed_whitespace2' panicked at src/indentation.rs:308:9:
    assertion `left == right` failed
      left: "foo\n \tbar"
     right: "\tfoo\n  \tbar"

  FAILED indentation::tests::dedent_mixed_whitespace at src/indentation.rs:266:9
    thread 'indentation::tests::dedent_mixed_whitespace' panicked at src/indentation.rs:266:9:
    assertion `left == right` failed
      left: "foo\n bar"
     right: "\tfoo\n  bar"

  FAILED test_roundtrip_mixed at tests/indent.rs:51:9
    thread 'test_roundtrip_mixed' panicked at tests/indent.rs:51:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

  FAILED test_roundtrip_spaces at tests/indent.rs:35:9
    thread 'test_roundtrip_spaces' panicked at tests/indent.rs:35:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

RESULT: FAIL
```

### 2. `dedent` via fill_fn

```rust
    if s.is_empty() {
        return String::new();
    }

    let lines: Vec<&str> = s.lines().collect();
    
    // Find the minimum leading whitespace (excluding empty lines)
    let min_indent = lines.iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut count = 0;
            for c in line.chars() {
                if c.is_whitespace() {
                    count += 1;
                } else {
                    break;
                }
            }
            count
        })
        .min()
        .unwrap_or(0);
    
    // Remove the minimum indent from each line
    lines.iter()
        .map(|line| {
            let mut result = String::new();
            let mut chars = line.char_indices().peekable();
            let mut i = 0;
            let mut removed = 0;
            
            // Skip leading whitespace up to min_indent
            while let Some((idx, c)) = chars.next() {
                if c.is_whitespace() && removed < min_indent {
                    removed += 1;
                } else {
    // ... 7 lines elided ...
        })
        .collect::<Vec<String>>()
        .join("\n")
```

```
Filled `dedent` in src/indentation.rs. attempt 1 of 1 on `dedent` — LAST attempt on this function · 1 of 15 edits used in this cell · 1 earlier attempt on this function are listed in your seed.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy FAILED

GATE test FAILED (2158ms)
  210 passed, 8 failed, 0 ignored

  FAILED indentation::tests::dedent_mixed_whitespace at src/indentation.rs:284:9
    thread 'indentation::tests::dedent_mixed_whitespace' panicked at src/indentation.rs:284:9:
    assertion `left == right` failed
      left: "foo\n bar"
     right: "\tfoo\n  bar"

  FAILED indentation::tests::dedent_mixed_tabbed_whitespace2 at src/indentation.rs:326:9
    thread 'indentation::tests::dedent_mixed_tabbed_whitespace2' panicked at src/indentation.rs:326:9:
    assertion `left == right` failed
      left: "foo\n \tbar"
     right: "\tfoo\n  \tbar"

  FAILED indentation::tests::dedent_empty_line at src/indentation.rs:226:9
    thread 'indentation::tests::dedent_empty_line' panicked at src/indentation.rs:226:9:
    assertion `left == right` failed
      left: "  foo\nbar\n \n  baz"
     right: "  foo\nbar\n\n  baz"

  FAILED test_roundtrip_spaces at tests/indent.rs:35:9
    thread 'test_roundtrip_spaces' panicked at tests/indent.rs:35:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

  FAILED test_roundtrip_tabs at tests/indent.rs:43:9
    thread 'test_roundtrip_tabs' panicked at tests/indent.rs:43:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

GATE clippy FAILED (1104ms)

error[clippy::while_let_on_iterator] this loop could be written as a `for` loop (x2)
  src/indentation.rs:131:13
    128 |             let mut removed = 0;
    129 | 
    130 |             // Skip leading whitespace up to min_indent
  > 131 |             while let Some((idx, c)) = chars.next() {
    132 |                 if c.is_whitespace() && removed < min_indent {
    133 |                     removed += 1;
    134 |                 } else {
  help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#while_let_on_iterator
  help: `-D clippy::while-let-on-iterator` implied by `-D warnings`
  help: to override `-D warnings` add `#[allow(clippy::while_let_on_iterator)]`
  suggested: for (idx, c) in chars
  [6 errors, 0 warnings; 4 pre-existing suppressed]

RESULT: FAIL
```

### 3. `dedent` via fill_fn

Same as attempt 1 apart from these lines:

```diff
      if s.is_empty() {
-         .map(|line| line.chars().take_while(|c| c.is_whitespace() && *c != '\n').count())
+         .map(|line| {
+             line.chars()
+                 .take_while(|c| c.is_whitespace())
+                 .count()
+         })
          .min()
```

```
Filled `dedent` in src/indentation.rs. attempt 1 of 1 on `dedent` — LAST attempt on this function · 1 of 15 edits used in this cell · 2 earlier attempts on this function are listed in your seed.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy ok

GATE test FAILED (2163ms)
  210 passed, 8 failed, 0 ignored

  FAILED indentation::tests::dedent_empty_line at src/indentation.rs:204:9
    thread 'indentation::tests::dedent_empty_line' panicked at src/indentation.rs:204:9:
    assertion `left == right` failed
      left: "  foo\nbar\n \n  baz"
     right: "  foo\nbar\n\n  baz"

  FAILED indentation::tests::dedent_mixed_tabbed_whitespace2 at src/indentation.rs:304:9
    thread 'indentation::tests::dedent_mixed_tabbed_whitespace2' panicked at src/indentation.rs:304:9:
    assertion `left == right` failed
      left: "foo\n \tbar"
     right: "\tfoo\n  \tbar"

  FAILED indentation::tests::dedent_mixed_whitespace at src/indentation.rs:262:9
    thread 'indentation::tests::dedent_mixed_whitespace' panicked at src/indentation.rs:262:9:
    assertion `left == right` failed
      left: "foo\n bar"
     right: "\tfoo\n  bar"

  FAILED test_roundtrip_mixed at tests/indent.rs:51:9
    thread 'test_roundtrip_mixed' panicked at tests/indent.rs:51:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

  FAILED test_roundtrip_tabs at tests/indent.rs:43:9
    thread 'test_roundtrip_tabs' panicked at tests/indent.rs:43:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

RESULT: FAIL
```

### 4. `dedent` via fill_fn

Same as attempt 3 apart from these lines:

```diff
      if s.is_empty() {
-             if line.len() >= min_indent {
+             if min_indent <= line.len() {
                  line[min_indent..].to_string()
```

```
Filled `dedent` in src/indentation.rs. attempt 1 of 1 on `dedent` — LAST attempt on this function · 1 of 15 edits used in this cell · 3 earlier attempts on this function are listed in your seed.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy ok

GATE test FAILED (1964ms)
  210 passed, 8 failed, 0 ignored

  FAILED indentation::tests::dedent_empty_line at src/indentation.rs:204:9
    thread 'indentation::tests::dedent_empty_line' panicked at src/indentation.rs:204:9:
    assertion `left == right` failed
      left: "  foo\nbar\n \n  baz"
     right: "  foo\nbar\n\n  baz"

  FAILED indentation::tests::dedent_mixed_tabbed_whitespace2 at src/indentation.rs:304:9
    thread 'indentation::tests::dedent_mixed_tabbed_whitespace2' panicked at src/indentation.rs:304:9:
    assertion `left == right` failed
      left: "foo\n \tbar"
     right: "\tfoo\n  \tbar"

  FAILED indentation::tests::dedent_mixed_whitespace at src/indentation.rs:262:9
    thread 'indentation::tests::dedent_mixed_whitespace' panicked at src/indentation.rs:262:9:
    assertion `left == right` failed
      left: "foo\n bar"
     right: "\tfoo\n  bar"

  FAILED test_roundtrip_tabs at tests/indent.rs:43:9
    thread 'test_roundtrip_tabs' panicked at tests/indent.rs:43:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

  FAILED test_roundtrip_mixed at tests/indent.rs:51:9
    thread 'test_roundtrip_mixed' panicked at tests/indent.rs:51:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

RESULT: FAIL
```

### 5. `dedent` via fill_fn

**Byte-identical to attempt 3.** It produced the same result then.

```
Filled `dedent` in src/indentation.rs. attempt 1 of 1 on `dedent` — LAST attempt on this function · 1 of 15 edits used in this cell · 4 earlier attempts on this function are listed in your seed.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy ok

GATE test FAILED (1961ms)
  210 passed, 8 failed, 0 ignored

  FAILED indentation::tests::dedent_empty_line at src/indentation.rs:204:9
    thread 'indentation::tests::dedent_empty_line' panicked at src/indentation.rs:204:9:
    assertion `left == right` failed
      left: "  foo\nbar\n \n  baz"
     right: "  foo\nbar\n\n  baz"

  FAILED indentation::tests::dedent_mixed_whitespace at src/indentation.rs:262:9
    thread 'indentation::tests::dedent_mixed_whitespace' panicked at src/indentation.rs:262:9:
    assertion `left == right` failed
      left: "foo\n bar"
     right: "\tfoo\n  bar"

  FAILED indentation::tests::dedent_mixed_tabbed_whitespace2 at src/indentation.rs:304:9
    thread 'indentation::tests::dedent_mixed_tabbed_whitespace2' panicked at src/indentation.rs:304:9:
    assertion `left == right` failed
      left: "foo\n \tbar"
     right: "\tfoo\n  \tbar"

  FAILED test_roundtrip_spaces at tests/indent.rs:35:9
    thread 'test_roundtrip_spaces' panicked at tests/indent.rs:35:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

  FAILED test_roundtrip_mixed at tests/indent.rs:51:9
    thread 'test_roundtrip_mixed' panicked at tests/indent.rs:51:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

RESULT: FAIL
```

### 6. `dedent` via fill_fn

**Byte-identical to attempt 3.** It produced the same result then.

```
Filled `dedent` in src/indentation.rs. attempt 1 of 1 on `dedent` — LAST attempt on this function · 1 of 15 edits used in this cell · 5 earlier attempts on this function are listed in your seed.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy ok

GATE test FAILED (1959ms)
  210 passed, 8 failed, 0 ignored

  FAILED indentation::tests::dedent_mixed_whitespace at src/indentation.rs:262:9
    thread 'indentation::tests::dedent_mixed_whitespace' panicked at src/indentation.rs:262:9:
    assertion `left == right` failed
      left: "foo\n bar"
     right: "\tfoo\n  bar"

  FAILED indentation::tests::dedent_mixed_tabbed_whitespace2 at src/indentation.rs:304:9
    thread 'indentation::tests::dedent_mixed_tabbed_whitespace2' panicked at src/indentation.rs:304:9:
    assertion `left == right` failed
      left: "foo\n \tbar"
     right: "\tfoo\n  \tbar"

  FAILED indentation::tests::dedent_empty_line at src/indentation.rs:204:9
    thread 'indentation::tests::dedent_empty_line' panicked at src/indentation.rs:204:9:
    assertion `left == right` failed
      left: "  foo\nbar\n \n  baz"
     right: "  foo\nbar\n\n  baz"

  FAILED test_roundtrip_spaces at tests/indent.rs:35:9
    thread 'test_roundtrip_spaces' panicked at tests/indent.rs:35:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

  FAILED test_roundtrip_tabs at tests/indent.rs:43:9
    thread 'test_roundtrip_tabs' panicked at tests/indent.rs:43:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

RESULT: FAIL
```

### 7. `dedent` via fill_fn

```rust
    if s.is_empty() {
        return String::new();
    }

    let lines: Vec<&str> = s.lines().collect();
    
    // Find the minimum leading whitespace (excluding empty lines) 
    let min_indent = lines.iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let mut count = 0;
            for c in line.chars() {
                if c.is_whitespace() {
                    count += 1;
                } else {
                    break;
                }
            }
            count
        })
        .min()
        .unwrap_or(0);
    
    // Remove the minimum indent from each line, but handle empty lines properly
    let mut result = Vec::new();
    for line in lines.iter() {
        if line.is_empty() {
            result.push(String::new());
        } else if min_indent <= line.len() {
            result.push(line[min_indent..].to_string());
        } else {
            result.push(String::new());
        }
    }
    
    result.join("\n")
```

```
Filled `dedent` in src/indentation.rs. attempt 1 of 1 on `dedent` — LAST attempt on this function · 1 of 15 edits used in this cell · 6 earlier attempts on this function are listed in your seed.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy ok

GATE test FAILED (2213ms)
  210 passed, 8 failed, 0 ignored

  FAILED indentation::tests::dedent_mixed_tabbed_whitespace2 at src/indentation.rs:315:9
    thread 'indentation::tests::dedent_mixed_tabbed_whitespace2' panicked at src/indentation.rs:315:9:
    assertion `left == right` failed
      left: "foo\n \tbar"
     right: "\tfoo\n  \tbar"

  FAILED indentation::tests::dedent_mixed_whitespace at src/indentation.rs:273:9
    thread 'indentation::tests::dedent_mixed_whitespace' panicked at src/indentation.rs:273:9:
    assertion `left == right` failed
      left: "foo\n bar"
     right: "\tfoo\n  bar"

  FAILED indentation::tests::dedent_empty_line at src/indentation.rs:215:9
    thread 'indentation::tests::dedent_empty_line' panicked at src/indentation.rs:215:9:
    assertion `left == right` failed
      left: "  foo\nbar\n \n  baz"
     right: "  foo\nbar\n\n  baz"

  FAILED test_roundtrip_mixed at tests/indent.rs:51:9
    thread 'test_roundtrip_mixed' panicked at tests/indent.rs:51:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

  FAILED test_roundtrip_spaces at tests/indent.rs:35:9
    thread 'test_roundtrip_spaces' panicked at tests/indent.rs:35:9:
    assertion `left == right` failed
      left: "\nHi.\nThis is a test.\nTesting."
     right: "\nHi.\nThis is a test.\nTesting.\n"

RESULT: FAIL
```

_2 of these 7 were repeats of an earlier attempt._

## What is in the file right now

The crate currently holds the body from attempt 1 above — the best-scoring one so far, restored for you.
It passes 7 of 15 tests for this function.

It is a starting point, not a verdict. Read its result above before replacing it.
