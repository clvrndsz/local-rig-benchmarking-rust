Exactly one function in this crate has had its body replaced with `todo!()`:

    fn numeric_identifier(input: &str, pos: Position) -> Result<(u64, &str), Error>

It is in `src/parse.rs` at line 156. Implement it so the crate's tests pass.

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

1. Call `contract` with path `src/parse.rs` and function `numeric_identifier`. It returns the
   doc comment, the definition of every type in the signature **with its real
   field and variant names**, and the tests that specify this function. Those
   tests are the specification — read them before writing anything. Do not go
   hunting for tests yourself: they are often inside the same file rather than
   under `tests/`.
2. Call `fill_fn` with the file `src/parse.rs`, the function `numeric_identifier`, and the body.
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

- Change only the body of `numeric_identifier`. Do not edit any other function.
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

# contract for `numeric_identifier` — src/parse.rs:157

#[allow(unused_variables, unused_mut)]
fn numeric_identifier(input: &str, pos: Position) -> Result<(u64, &str), Error>

## types named above

#[derive(Copy, Clone, Eq, PartialEq)]
pub(crate) enum Position {
    Major,
    Minor,
    Patch,
    Pre,
    Build,
}

## tests that exercise `numeric_identifier` (1)

// tests/test_version_req.rs  (via `comparator`)
fn test_comparator_parse() {
    let parsed = comparator("1.2.3-alpha");
    assert_to_string(parsed, "^1.2.3-alpha");

    let parsed = comparator("2.X");
    assert_to_string(parsed, "2.*");

    let parsed = comparator("2");
    assert_to_string(parsed, "^2");

    let parsed = comparator("2.x.x");
    assert_to_string(parsed, "2.*");

    let err = comparator_err("1.2.3-01");
    assert_to_string(err, "invalid leading zero in pre-release identifier");

    let err = comparator_err("1.2.3+4.");
    assert_to_string(err, "empty identifier segment in build metadata");

    let err = comparator_err(">");
    assert_to_string(
        err,
        "unexpected end of input while parsing major version number",
    );

    let err = comparator_err("1.");
    assert_to_string(
        err,
        "unexpected end of input while parsing minor version number",
    );

    let err = comparator_err("1.*.");
    assert_to_string(err, "unexpected character after wildcard in version req");

    let err = comparator_err("1.2.3+4ÿ");
    assert_to_string(err, "unexpected character 'ÿ' after build metadata");
}


## how src/parse.rs writes its other functions

Shown so the style you write matches the code around it.

fn wildcard(input: &str) -> Option<(char, &str)> {
    if let Some(rest) = input.strip_prefix('*') {
        Some(('*', rest))
    } else if let Some(rest) = input.strip_prefix('x') {
        Some(('x', rest))
    } else if let Some(rest) = input.strip_prefix('X') {
        Some(('X', rest))
    } else {
        None
    }
}

fn new(kind: ErrorKind) -> Self {
        Error { kind }
    }

## Already attempted (7)

Each entry is a body that was sent, and what the tools said about it.
The tool output is quoted exactly as it was returned.

### 1. `numeric_identifier` via fill_fn

```rust
    let mut accumulated_len = 0;
    let mut segment_len = 0;

    loop {
        match input.as_bytes().get(accumulated_len + segment_len) {
            Some(b'0'..=b'9') => {
                segment_len += 1;
            }
            boundary => {
                if segment_len == 0 {
                    return Err(Error::new(ErrorKind::UnexpectedEnd(pos)));
                }
                let number_str = &input[accumulated_len..accumulated_len + segment_len];
                let number = u64::from_str_radix(number_str, 10).map_err(|_| Error::new(ErrorKind::InvalidNumber(pos)))?;
                if number_str.starts_with('0') && number_str.len() > 1 {
                    return Err(Error::new(ErrorKind::LeadingZero(pos)));
                }
                accumulated_len += segment_len;
                if boundary == Some(&b'.') {
                    accumulated_len += 1;
                    return Ok((number, &input[accumulated_len..]));
                } else {
                    return Ok((number, &input[accumulated_len..]));
                }
            }
        }
    }
```

```
Filled `numeric_identifier` in src/parse.rs. attempt 1 of 1 on `numeric_identifier` — LAST attempt on this function · 1 of 15 edits used in this cell.

--- cargo check ---
gates: check FAILED

GATE check FAILED (302ms)

error[E0599] no variant, associated function, or constant named `InvalidNumber` found for enum `error::ErrorKind` in the current scope (x2)
  src/parse.rs:172:56
    169 |                 }
    170 |                 let number_str = &input[accumulated_len..accumulated_len + segment_len];
    171 |                 let number = u64::from_str_radix(number_str, 10)
  > 172 |                     .map_err(|_| Error::new(ErrorKind::InvalidNumber(pos)))?;
    173 |                 if number_str.starts_with('0') && number_str.len() > 1 {
    174 |                     return Err(Error::new(ErrorKind::LeadingZero(pos)));
    175 |                 }
  ^ variant, associated function, or constant not found in `error::ErrorKind`
  also: src/error.rs:4 variant, associated function, or constant `InvalidNumber` not found for this enum
  src/error.rs:4 declares:
  | pub(crate) enum ErrorKind {
  |     Empty,
  |     UnexpectedEnd(Position),
  |     UnexpectedChar(Position, char),
  |     UnexpectedCharAfter(Position, char),
  |     ExpectedCommaFound(Position, char),
  |     LeadingZero(Position),
  |     Overflow(Position),
  |     EmptySegment(Position),
  |     IllegalCharacter(Position),
  |     WildcardNotTheOnlyComparator(char),
  |     UnexpectedAfterWildcard,
  |     ExcessiveComparators,
  | }
  [2 errors, 0 warnings]

RESULT: FAIL
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check FAILED, test skipped, clippy skipped

GATE check FAILED (252ms)

error[E0599] no variant, associated function, or constant named `InvalidNumber` found for enum `error::ErrorKind` in the current scope (x2)
  src/parse.rs:172:56
    169 |                 }
    170 |                 let number_str = &input[accumulated_len..accumulated_len + segment_len];
    171 |                 let number = u64::from_str_radix(number_str, 10)
  > 172 |                     .map_err(|_| Error::new(ErrorKind::InvalidNumber(pos)))?;
    173 |                 if number_str.starts_with('0') && number_str.len() > 1 {
    174 |                     return Err(Error::new(ErrorKind::LeadingZero(pos)));
    175 |                 }
  ^ variant, associated function, or constant not found in `error::ErrorKind`
  also: src/error.rs:4 variant, associated function, or constant `InvalidNumber` not found for this enum
  src/error.rs:4 declares:
  | pub(crate) enum ErrorKind {
  |     Empty,
  |     UnexpectedEnd(Position),
  |     UnexpectedChar(Position, char),
  |     UnexpectedCharAfter(Position, char),
  |     ExpectedCommaFound(Position, char),
  |     LeadingZero(Position),
  |     Overflow(Position),
  |     EmptySegment(Position),
  |     IllegalCharacter(Position),
  |     WildcardNotTheOnlyComparator(char),
  |     UnexpectedAfterWildcard,
  |     ExcessiveComparators,
  | }
  [2 errors, 0 warnings]

RESULT: FAIL
```

### 2. `numeric_identifier` via fill_fn

Same as attempt 1 apart from these lines:

```diff
      let mut accumulated_len = 0;
-                 let number = u64::from_str_radix(number_str, 10).map_err(|_| Error::new(ErrorKind::InvalidNumber(pos)))?;
+                 let number = u64::from_str_radix(number_str, 10)
+                     .map_err(|_| Error::new(ErrorKind::Overflow(pos)))?;
                  if number_str.starts_with('0') && number_str.len() > 1 {
```

```
Filled `numeric_identifier` in src/parse.rs. attempt 1 of 1 on `numeric_identifier` — LAST attempt on this function · 1 of 15 edits used in this cell · 1 earlier attempt on this function are listed in your seed.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy FAILED

GATE test FAILED (852ms)
  8 passed, 30 failed, 0 ignored

  FAILED test_align at tests/test_version.rs:247:19
    thread 'test_align' panicked at tests/test_version.rs:247:19:
    called `Result::unwrap()` on an `Err` value: Error("unexpected character '2' after major version number")

  FAILED test_display at tests/test_version.rs:176:22
    thread 'test_display' panicked at tests/test_version.rs:176:22:
    called `Result::unwrap()` on an `Err` value: Error("unexpected character '2' after major version number")

  FAILED test_eq at tests/test_version.rs:159:16
    thread 'test_eq' panicked at tests/test_version.rs:159:16:
    called `Result::unwrap()` on an `Err` value: Error("unexpected character '2' after major version number")

  FAILED test_ge at tests/test_version.rs:216:13
    thread 'test_ge' panicked at tests/test_version.rs:216:13:
    called `Result::unwrap()` on an `Err` value: Error("unexpected character '2' after major version number")

  FAILED test_gt at tests/test_version.rs:205:13
    thread 'test_gt' panicked at tests/test_version.rs:205:13:
    called `Result::unwrap()` on an `Err` value: Error("unexpected character '2' after major version number")

GATE clippy FAILED (452ms)

error[dead_code] variant `UnexpectedChar` is never constructed (x2)
  src/error.rs:7:5
     4 | pub(crate) enum ErrorKind {
     5 |     Empty,
     6 |     UnexpectedEnd(Position),
  >  7 |     UnexpectedChar(Position, char),
     8 |     UnexpectedCharAfter(Position, char),
     9 |     ExpectedCommaFound(Position, char),
    10 |     LeadingZero(Position),
  also: src/error.rs:4 variant in this enum
  help: `-D dead-code` implied by `-D warnings`
  help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`

error[clippy::from_str_radix_10] this call to `from_str_radix` can be replaced with a call to `str::parse` (x2)
  src/parse.rs:171:30
    168 |                     return Err(Error::new(ErrorKind::UnexpectedEnd(pos)));
    169 |                 }
    170 |                 let number_str = &input[accumulated_len..accumulated_len + segment_len];
  > 171 |                 let number = u64::from_str_radix(number_str, 10)
    172 |                     .map_err(|_| Error::new(ErrorKind::Overflow(pos)))?;
    173 |                 if number_str.starts_with('0') && number_str.len() > 1 {
    174 |                     return Err(Error::new(ErrorKind::LeadingZero(pos)));
  help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#from_str_radix_10
  help: `-D clippy::from-str-radix-10` implied by `-D warnings`
  help: to override `-D warnings` add `#[allow(clippy::from_str_radix_10)]`
  suggested: number_str.parse::<u64>()
  [4 errors, 0 warnings]

RESULT: FAIL
```

### 3. `numeric_identifier` via fill_fn

```rust
    let mut i = 0;
    while i < input.len() {
        match input.as_bytes()[i] {
            b'0'..=b'9' => i += 1,
            _ => break,
        }
    }

    if i == 0 {
        return Err(Error::new(ErrorKind::UnexpectedEnd(pos)));
    }

    let number_str = &input[..i];
    
    // Check for leading zeros (except for "0" itself)
    if number_str.starts_with('0') && number_str.len() > 1 {
        return Err(Error::new(ErrorKind::LeadingZero(pos)));
    }
    
    let number = u64::from_str_radix(number_str, 10)
        .map_err(|_| Error::new(ErrorKind::Overflow(pos)))?;
        
    Ok((number, &input[i..]))
```

```
Filled `numeric_identifier` in src/parse.rs. attempt 1 of 1 on `numeric_identifier` — LAST attempt on this function · 1 of 15 edits used in this cell · 2 earlier attempts on this function are listed in your seed.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy FAILED

GATE test FAILED (852ms)
  35 passed, 3 failed, 0 ignored

  FAILED test_parse at tests/test_version.rs:19:5
    thread 'test_parse' panicked at tests/test_version.rs:19:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character ' ' while parsing major version number"

  FAILED test_parse at tests/test_version_req.rs:335:5
    thread 'test_parse' panicked at tests/test_version_req.rs:335:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character '\\0' while parsing major version number"

  FAILED test_multiple at tests/test_version_req.rs:145:5
    thread 'test_multiple' panicked at tests/test_version_req.rs:145:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character ',' while parsing major version number"

GATE clippy FAILED (502ms)

error[dead_code] variant `UnexpectedChar` is never constructed (x2)
  src/error.rs:7:5
     4 | pub(crate) enum ErrorKind {
     5 |     Empty,
     6 |     UnexpectedEnd(Position),
  >  7 |     UnexpectedChar(Position, char),
     8 |     UnexpectedCharAfter(Position, char),
     9 |     ExpectedCommaFound(Position, char),
    10 |     LeadingZero(Position),
  also: src/error.rs:4 variant in this enum
  help: `-D dead-code` implied by `-D warnings`
  help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`

error[clippy::from_str_radix_10] this call to `from_str_radix` can be replaced with a call to `str::parse` (x2)
  src/parse.rs:178:9
    175 |     }
    176 | 
    177 |     let number =
  > 178 |         u64::from_str_radix(number_str, 10).map_err(|_| Error::new(ErrorKind::Overflow(pos)))?;
    179 | 
    180 |     Ok((number, &input[i..]))
    181 | }
  help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#from_str_radix_10
  help: `-D clippy::from-str-radix-10` implied by `-D warnings`
  help: to override `-D warnings` add `#[allow(clippy::from_str_radix_10)]`
  suggested: number_str.parse::<u64>()
  [4 errors, 0 warnings]

RESULT: FAIL
```

### 4. `numeric_identifier` via fill_fn

Same as attempt 3 apart from these lines:

```diff
      let mut i = 0;
-     let number = u64::from_str_radix(number_str, 10)
+     let number = number_str.parse::<u64>()
          .map_err(|_| Error::new(ErrorKind::Overflow(pos)))?;
```

```
Filled `numeric_identifier` in src/parse.rs. attempt 1 of 1 on `numeric_identifier` — LAST attempt on this function · 1 of 15 edits used in this cell · 3 earlier attempts on this function are listed in your seed.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy FAILED

GATE test FAILED (902ms)
  35 passed, 3 failed, 0 ignored

  FAILED test_parse at tests/test_version.rs:19:5
    thread 'test_parse' panicked at tests/test_version.rs:19:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character ' ' while parsing major version number"

  FAILED test_parse at tests/test_version_req.rs:335:5
    thread 'test_parse' panicked at tests/test_version_req.rs:335:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character '\\0' while parsing major version number"

  FAILED test_multiple at tests/test_version_req.rs:145:5
    thread 'test_multiple' panicked at tests/test_version_req.rs:145:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character ',' while parsing major version number"

GATE clippy FAILED (452ms)

error[dead_code] variant `UnexpectedChar` is never constructed (x2)
  src/error.rs:7:5
     4 | pub(crate) enum ErrorKind {
     5 |     Empty,
     6 |     UnexpectedEnd(Position),
  >  7 |     UnexpectedChar(Position, char),
     8 |     UnexpectedCharAfter(Position, char),
     9 |     ExpectedCommaFound(Position, char),
    10 |     LeadingZero(Position),
  also: src/error.rs:4 variant in this enum
  help: `-D dead-code` implied by `-D warnings`
  help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`
  [2 errors, 0 warnings]

RESULT: FAIL
```

### 5. `numeric_identifier` via fill_fn

**Byte-identical to attempt 4.** It produced the same result then.

```
Filled `numeric_identifier` in src/parse.rs. attempt 1 of 1 on `numeric_identifier` — LAST attempt on this function · 1 of 15 edits used in this cell · 4 earlier attempts on this function are listed in your seed.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy FAILED

GATE test FAILED (802ms)
  35 passed, 3 failed, 0 ignored

  FAILED test_parse at tests/test_version.rs:19:5
    thread 'test_parse' panicked at tests/test_version.rs:19:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character ' ' while parsing major version number"

  FAILED test_parse at tests/test_version_req.rs:335:5
    thread 'test_parse' panicked at tests/test_version_req.rs:335:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character '\\0' while parsing major version number"

  FAILED test_multiple at tests/test_version_req.rs:145:5
    thread 'test_multiple' panicked at tests/test_version_req.rs:145:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character ',' while parsing major version number"

GATE clippy FAILED (452ms)

error[dead_code] variant `UnexpectedChar` is never constructed (x2)
  src/error.rs:7:5
     4 | pub(crate) enum ErrorKind {
     5 |     Empty,
     6 |     UnexpectedEnd(Position),
  >  7 |     UnexpectedChar(Position, char),
     8 |     UnexpectedCharAfter(Position, char),
     9 |     ExpectedCommaFound(Position, char),
    10 |     LeadingZero(Position),
  also: src/error.rs:4 variant in this enum
  help: `-D dead-code` implied by `-D warnings`
  help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`
  [2 errors, 0 warnings]

RESULT: FAIL
```

### 6. `numeric_identifier` via fill_fn

Same as attempt 4 apart from these lines:

```diff
      let mut i = 0;
-         return Err(Error::new(ErrorKind::UnexpectedEnd(pos)));
+         // Check if this was a genuine end of input or an unexpected character
+         let next_char = input.chars().next();
+         match next_char {
+             Some(ch) => return Err(Error::new(ErrorKind::UnexpectedCharAfter(pos, ch))),
+             None => return Err(Error::new(ErrorKind::UnexpectedEnd(pos))),
+         }
      }
-     
+ 
      // Check for leading zeros (except for "0" itself)
-     
+ 
      let number = number_str.parse::<u64>()
-         
+ 
      Ok((number, &input[i..]))
```

```
Filled `numeric_identifier` in src/parse.rs. attempt 1 of 1 on `numeric_identifier` — LAST attempt on this function · 1 of 15 edits used in this cell · 5 earlier attempts on this function are listed in your seed.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy FAILED

GATE test FAILED (853ms)
  35 passed, 3 failed, 0 ignored

  FAILED test_parse at tests/test_version.rs:19:5
    thread 'test_parse' panicked at tests/test_version.rs:19:5:
    assertion `left == right` failed
      left: "unexpected character ' ' after major version number"
     right: "unexpected character ' ' while parsing major version number"

  FAILED test_parse at tests/test_version_req.rs:335:5
    thread 'test_parse' panicked at tests/test_version_req.rs:335:5:
    assertion `left == right` failed
      left: "unexpected character '\\0' after major version number"
     right: "unexpected character '\\0' while parsing major version number"

  FAILED test_multiple at tests/test_version_req.rs:145:5
    thread 'test_multiple' panicked at tests/test_version_req.rs:145:5:
    assertion `left == right` failed
      left: "unexpected character ',' after major version number"
     right: "unexpected character ',' while parsing major version number"

GATE clippy FAILED (452ms)

error[dead_code] variant `UnexpectedChar` is never constructed (x2)
  src/error.rs:7:5
     4 | pub(crate) enum ErrorKind {
     5 |     Empty,
     6 |     UnexpectedEnd(Position),
  >  7 |     UnexpectedChar(Position, char),
     8 |     UnexpectedCharAfter(Position, char),
     9 |     ExpectedCommaFound(Position, char),
    10 |     LeadingZero(Position),
  also: src/error.rs:4 variant in this enum
  help: `-D dead-code` implied by `-D warnings`
  help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`
  [2 errors, 0 warnings]

RESULT: FAIL
```

### 7. `numeric_identifier` via fill_fn

**Byte-identical to attempt 4.** It produced the same result then.

```
Filled `numeric_identifier` in src/parse.rs. attempt 1 of 1 on `numeric_identifier` — LAST attempt on this function · 1 of 15 edits used in this cell · 6 earlier attempts on this function are listed in your seed.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy FAILED

GATE test FAILED (852ms)
  35 passed, 3 failed, 0 ignored

  FAILED test_parse at tests/test_version.rs:19:5
    thread 'test_parse' panicked at tests/test_version.rs:19:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character ' ' while parsing major version number"

  FAILED test_parse at tests/test_version_req.rs:335:5
    thread 'test_parse' panicked at tests/test_version_req.rs:335:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character '\\0' while parsing major version number"

  FAILED test_multiple at tests/test_version_req.rs:145:5
    thread 'test_multiple' panicked at tests/test_version_req.rs:145:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character ',' while parsing major version number"

GATE clippy FAILED (452ms)

error[dead_code] variant `UnexpectedChar` is never constructed (x2)
  src/error.rs:7:5
     4 | pub(crate) enum ErrorKind {
     5 |     Empty,
     6 |     UnexpectedEnd(Position),
  >  7 |     UnexpectedChar(Position, char),
     8 |     UnexpectedCharAfter(Position, char),
     9 |     ExpectedCommaFound(Position, char),
    10 |     LeadingZero(Position),
  also: src/error.rs:4 variant in this enum
  help: `-D dead-code` implied by `-D warnings`
  help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`
  [2 errors, 0 warnings]

RESULT: FAIL
```

_2 of these 7 were repeats of an earlier attempt._

## What is in the file right now

The crate currently holds the body from attempt 3 above — the best-scoring one so far, restored for you.
It passes 29 of 32 tests for this function.

It is a starting point, not a verdict. Read its result above before replacing it.
