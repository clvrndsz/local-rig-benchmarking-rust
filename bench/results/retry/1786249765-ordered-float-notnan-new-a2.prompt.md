Exactly one function in this crate has had its body replaced with `todo!()`:

    pub fn new(val: T) -> Result<Self, FloatIsNan>

It is in `src/lib.rs` at line 1264. Implement it so the crate's tests pass.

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

1. Call `contract` with path `src/lib.rs` and function `new`. It returns the
   doc comment, the definition of every type in the signature **with its real
   field and variant names**, and the tests that specify this function. Those
   tests are the specification — read them before writing anything. Do not go
   hunting for tests yourself: they are often inside the same file rather than
   under `tests/`.
2. Call `fill_fn` with the file `src/lib.rs`, the function `new`, and the body.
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

- Change only the body of `new`. Do not edit any other function.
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

Refused: `new` is declared 3 times in src/lib.rs. Call replace_fn again with in_impl set to one of:
  in_impl="impl<T: FloatCore> NotNan<T>"  line 1265  pub fn new(val: T) -> Result<Self, FloatIsNan>
  in_impl="impl UniformSampler for UniformNotNan<$f>"  line 2818  fn new<B1, B2>(low: B1, high: B2) -> Self where B1: SampleBorrow<Self::X> + Sized, B2: SampleBorrow<Self::X> + Sized,
  in_impl="impl UniformSampler for UniformOrdered<$f>"  line 2840  fn new<B1, B2>(low: B1, high: B2) -> Self where B1: SampleBorrow<Self::X> + Sized, B2: SampleBorrow<Self::X> + Sized,

## Already attempted (9)

Each entry is a body that was sent, and what the tools said about it.
The tool output is quoted exactly as it was returned.

### 1. `new` via fill_fn

```rust
if val.is_nan() { Err(FloatIsNan) } else { Ok(NotNan::new_unchecked(val)) }
```

```
Filled `new` in src/lib.rs. attempt 1 of 4 on `new` · 1 of 15 edits used in this cell.

--- cargo check ---
gates: check FAILED

GATE check FAILED (452ms)

error[E0133] call to unsafe function `NotNan::<T>::new_unchecked` is unsafe and requires unsafe function or block (x2)
  src/lib.rs:1269:16
    1266 |         if val.is_nan() {
    1267 |             Err(FloatIsNan)
    1268 |         } else {
  > 1269 |             Ok(NotNan::new_unchecked(val))
    1270 |         }
    1271 | }
    1272 | }
  ^ call to unsafe function
  help: consult the function's documentation for information on how to avoid undefined behavior
  [2 errors, 0 warnings]

RESULT: FAIL
```

_No `rust_gate` run followed this edit, so whether it passes the tests is unknown._

### 2. `new` via fill_fn  (refused — file unchanged)

```rust
if val.is_nan() { Err(FloatIsNan) } else { Ok(unsafe { NotNan::new_unchecked(val) }) }
```

```
Refused: `new` is declared 3 times in src/lib.rs. Call replace_fn again with in_impl set to one of:
  in_impl="impl<T: FloatCore> NotNan<T>"  line 1265  pub fn new(val: T) -> Result<Self, FloatIsNan>
  in_impl="impl UniformSampler for UniformNotNan<$f>"  line 2820  fn new<B1, B2>(low: B1, high: B2) -> Self where B1: SampleBorrow<Self::X> + Sized, B2: SampleBorrow<Self::X> + Sized,
  in_impl="impl UniformSampler for UniformOrdered<$f>"  line 2842  fn new<B1, B2>(low: B1, high: B2) -> Self where B1: SampleBorrow<Self::X> + Sized, B2: SampleBorrow<Self::X> + Sized,
```

_No `rust_gate` run followed this edit, so whether it passes the tests is unknown._

### 3. `new` via fill_fn  (refused — file unchanged)

**Byte-identical to attempt 2.** It produced the same result then.

```
Refused: `new` is declared 3 times in src/lib.rs. Call replace_fn again with in_impl set to one of:
  in_impl="impl<T: FloatCore> NotNan<T>"  line 1265  pub fn new(val: T) -> Result<Self, FloatIsNan>
  in_impl="impl UniformSampler for UniformNotNan<$f>"  line 2820  fn new<B1, B2>(low: B1, high: B2) -> Self where B1: SampleBorrow<Self::X> + Sized, B2: SampleBorrow<Self::X> + Sized,
  in_impl="impl UniformSampler for UniformOrdered<$f>"  line 2842  fn new<B1, B2>(low: B1, high: B2) -> Self where B1: SampleBorrow<Self::X> + Sized, B2: SampleBorrow<Self::X> + Sized,
```

_No `rust_gate` run followed this edit, so whether it passes the tests is unknown._

### 4. `new` via fill_fn  (refused — file unchanged)

**Byte-identical to attempt 2.** It produced the same result then.

```
Refused: `new` is declared 3 times in src/lib.rs. Call replace_fn again with in_impl set to one of:
  in_impl="impl<T: FloatCore> NotNan<T>"  line 1265  pub fn new(val: T) -> Result<Self, FloatIsNan>
  in_impl="impl UniformSampler for UniformNotNan<$f>"  line 2820  fn new<B1, B2>(low: B1, high: B2) -> Self where B1: SampleBorrow<Self::X> + Sized, B2: SampleBorrow<Self::X> + Sized,
  in_impl="impl UniformSampler for UniformOrdered<$f>"  line 2842  fn new<B1, B2>(low: B1, high: B2) -> Self where B1: SampleBorrow<Self::X> + Sized, B2: SampleBorrow<Self::X> + Sized,
```

_No `rust_gate` run followed this edit, so whether it passes the tests is unknown._

### 5. `new` via replace_fn

```rust
pub fn new(val: T) -> Result<Self, FloatIsNan>\n{\n    if val.is_nan() {\n        Err(FloatIsNan)\n    } else {\n        Ok(unsafe { NotNan::new_unchecked(val) })\n    }\n}
```

```
Replaced `new` in src/lib.rs (line 1265, 7 lines -> 1). attempt 2 of 4 on `new` · 2 of 15 edits used in this cell.

--- cargo check ---
gates: check FAILED

GATE check FAILED (606ms)

error unknown start of token: \ (x14)
  src/lib.rs:1265:51
    1262 |     ///
    1263 |     /// Returns `Err` if `val` is NaN
    1264 |     #[allow(unused_variables, unused_mut)]
  > 1265 |     pub fn new(val: T) -> Result<Self, FloatIsNan>\n{\n    if val.is_nan() {\n        Err(FloatIsNan)\n    } else {\n        Ok(unsafe { NotNan::new_unchecked(val) })\n    }\n}
    1266 | }
    1267 | 
    1268 | impl<T> NotNan<T> {

error expected one of `!`, `+`, `::`, `where`, or `{`, found `n` (x2)
  src/lib.rs:1265:52
    1262 |     ///
    1263 |     /// Returns `Err` if `val` is NaN
    1264 |     #[allow(unused_variables, unused_mut)]
  > 1265 |     pub fn new(val: T) -> Result<Self, FloatIsNan>\n{\n    if val.is_nan() {\n        Err(FloatIsNan)\n    } else {\n        Ok(unsafe { NotNan::new_unchecked(val) })\n    }\n}
    1266 | }
    1267 | 
    1268 | impl<T> NotNan<T> {
  ^ expected one of `!`, `+`, `::`, `where`, or `{`
  also: src/lib.rs:1260 while parsing this item list starting here
  also: src/lib.rs:1266 the item list ends here

error[E0599] no associated function or constant named `new` found for struct `NotNan<_>` in the current scope (x2)
  src/lib.rs:1379:17
    1376 |     type Error = FloatIsNan;
    1377 |     #[inline]
    1378 |     fn try_from(v: f32) -> Result<Self, Self::Error> {
  > 1379 |         NotNan::new(v)
    1380 |     }
    1381 | }
    1382 | 
  ^ associated function or constant not found in `NotNan<_>`
  also: src/lib.rs:1258 associated function or constant `new` not found for this struct
  src/lib.rs:1258 declares:
  | pub struct NotNan<T>(T);
  help: if you're trying to build a new `NotNan<_>` consider using one of the following associated functions:
NotNan::<T>::new_unchecked
NotNan::<T>::unchecked_new
  help: there is a method `ne` with a similar name
  suggested: ne

error[E0599] no associated function or constant named `new` found for struct `NotNan<_>` in the current scope (x2)
  src/lib.rs:1387:17
    1384 |     type Error = FloatIsNan;
    1385 |     #[inline]
    1386 |     fn try_from(v: f64) -> Result<Self, Self::Error> {
  > 1387 |         NotNan::new(v)
    1388 |     }
    1389 | }
    1390 | 
  ^ associated function or constant not found in `NotNan<_>`
  also: src/lib.rs:1258 associated function or constant `new` not found for this struct
  help: if you're trying to build a new `NotNan<_>` consider using one of the following associated functions:
NotNan::<T>::new_unchecked
NotNan::<T>::unchecked_new
  help: there is a method `ne` with a similar name
  suggested: ne

error[E0599] no associated function or constant named `new` found for struct `NotNan<_>` in the current scope (x2)
  src/lib.rs:1457:17
    1454 | /// Panics if the provided value is NaN.
    1455 | impl<T: FloatCore + Sum> Sum for NotNan<T> {
    1456 |     fn sum<I: Iterator<Item = NotNan<T>>>(iter: I) -> Self {
  > 1457 |         NotNan::new(iter.map(|v| v.0).sum()).expect("Sum resulted in NaN")
    1458 |     }
    1459 | }
    1460 | 
  ^ associated function or constant not found in `NotNan<_>`
  also: src/lib.rs:1258 associated function or constant `new` not found for this struct
  help: if you're trying to build a new `NotNan<_>` consider using one of the following associated functions:
NotNan::<T>::new_unchecked
NotNan::<T>::unchecked_new
  help: there is a method `ne` with a similar name
  suggested: ne
  [226 errors, 0 warnings; 54 more not shown]

RESULT: FAIL
```

_No `rust_gate` run followed this edit, so whether it passes the tests is unknown._

### 6. `new` via fill_fn  (refused — file unchanged)

**Byte-identical to attempt 2.** It produced the same result then.

```
Refused: `new` is declared 3 times in src/lib.rs. Call replace_fn again with in_impl set to one of:
  in_impl="impl<T: FloatCore> NotNan<T>"  line 1265  pub fn new(val: T) -> Result<Self, FloatIsNan>\n
  in_impl="impl UniformSampler for UniformNotNan<$f>"  line 2814  fn new<B1, B2>(low: B1, high: B2) -> Self where B1: SampleBorrow<Self::X> + Sized, B2: SampleBorrow<Self::X> + Sized,
  in_impl="impl UniformSampler for UniformOrdered<$f>"  line 2836  fn new<B1, B2>(low: B1, high: B2) -> Self where B1: SampleBorrow<Self::X> + Sized, B2: SampleBorrow<Self::X> + Sized,
```

_No `rust_gate` run followed this edit, so whether it passes the tests is unknown._

### 7. `new` via replace_fn

**Byte-identical to attempt 5.** It produced the same result then.

```
Replaced `new` in src/lib.rs (line 1265, 1 lines -> 1). attempt 3 of 4 on `new` · 3 of 15 edits used in this cell.

--- cargo check ---
gates: check FAILED

GATE check FAILED (604ms)

error unknown start of token: \ (x14)
  src/lib.rs:1265:51
    1262 |     ///
    1263 |     /// Returns `Err` if `val` is NaN
    1264 |     #[allow(unused_variables, unused_mut)]
  > 1265 |     pub fn new(val: T) -> Result<Self, FloatIsNan>\n{\n    if val.is_nan() {\n        Err(FloatIsNan)\n    } else {\n        Ok(unsafe { NotNan::new_unchecked(val) })\n    }\n}
    1266 | }
    1267 | 
    1268 | impl<T> NotNan<T> {

error expected one of `!`, `+`, `::`, `where`, or `{`, found `n` (x2)
  src/lib.rs:1265:52
    1262 |     ///
    1263 |     /// Returns `Err` if `val` is NaN
    1264 |     #[allow(unused_variables, unused_mut)]
  > 1265 |     pub fn new(val: T) -> Result<Self, FloatIsNan>\n{\n    if val.is_nan() {\n        Err(FloatIsNan)\n    } else {\n        Ok(unsafe { NotNan::new_unchecked(val) })\n    }\n}
    1266 | }
    1267 | 
    1268 | impl<T> NotNan<T> {
  ^ expected one of `!`, `+`, `::`, `where`, or `{`
  also: src/lib.rs:1260 while parsing this item list starting here
  also: src/lib.rs:1266 the item list ends here

error[E0599] no associated function or constant named `new` found for struct `NotNan<_>` in the current scope (x2)
  src/lib.rs:1379:17
    1376 |     type Error = FloatIsNan;
    1377 |     #[inline]
    1378 |     fn try_from(v: f32) -> Result<Self, Self::Error> {
  > 1379 |         NotNan::new(v)
    1380 |     }
    1381 | }
    1382 | 
  ^ associated function or constant not found in `NotNan<_>`
  also: src/lib.rs:1258 associated function or constant `new` not found for this struct
  src/lib.rs:1258 declares:
  | pub struct NotNan<T>(T);
  help: if you're trying to build a new `NotNan<_>` consider using one of the following associated functions:
NotNan::<T>::new_unchecked
NotNan::<T>::unchecked_new
  help: there is a method `ne` with a similar name
  suggested: ne

error[E0599] no associated function or constant named `new` found for struct `NotNan<_>` in the current scope (x2)
  src/lib.rs:1387:17
    1384 |     type Error = FloatIsNan;
    1385 |     #[inline]
    1386 |     fn try_from(v: f64) -> Result<Self, Self::Error> {
  > 1387 |         NotNan::new(v)
    1388 |     }
    1389 | }
    1390 | 
  ^ associated function or constant not found in `NotNan<_>`
  also: src/lib.rs:1258 associated function or constant `new` not found for this struct
  help: if you're trying to build a new `NotNan<_>` consider using one of the following associated functions:
NotNan::<T>::new_unchecked
NotNan::<T>::unchecked_new
  help: there is a method `ne` with a similar name
  suggested: ne

error[E0599] no associated function or constant named `new` found for struct `NotNan<_>` in the current scope (x2)
  src/lib.rs:1457:17
    1454 | /// Panics if the provided value is NaN.
    1455 | impl<T: FloatCore + Sum> Sum for NotNan<T> {
    1456 |     fn sum<I: Iterator<Item = NotNan<T>>>(iter: I) -> Self {
  > 1457 |         NotNan::new(iter.map(|v| v.0).sum()).expect("Sum resulted in NaN")
    1458 |     }
    1459 | }
    1460 | 
  ^ associated function or constant not found in `NotNan<_>`
  also: src/lib.rs:1258 associated function or constant `new` not found for this struct
  help: if you're trying to build a new `NotNan<_>` consider using one of the following associated functions:
NotNan::<T>::new_unchecked
NotNan::<T>::unchecked_new
  help: there is a method `ne` with a similar name
  suggested: ne
  [226 errors, 0 warnings; 54 more not shown]

RESULT: FAIL
```

_No `rust_gate` run followed this edit, so whether it passes the tests is unknown._

### 8. `new` via fill_fn  (refused — file unchanged)

**Byte-identical to attempt 2.** It produced the same result then.

```
Refused: `new` is declared 3 times in src/lib.rs. Call replace_fn again with in_impl set to one of:
  in_impl="impl<T: FloatCore> NotNan<T>"  line 1265  pub fn new(val: T) -> Result<Self, FloatIsNan>\n
  in_impl="impl UniformSampler for UniformNotNan<$f>"  line 2814  fn new<B1, B2>(low: B1, high: B2) -> Self where B1: SampleBorrow<Self::X> + Sized, B2: SampleBorrow<Self::X> + Sized,
  in_impl="impl UniformSampler for UniformOrdered<$f>"  line 2836  fn new<B1, B2>(low: B1, high: B2) -> Self where B1: SampleBorrow<Self::X> + Sized, B2: SampleBorrow<Self::X> + Sized,
```

_No `rust_gate` run followed this edit, so whether it passes the tests is unknown._

### 9. `new` via replace_fn

**Byte-identical to attempt 5.** It produced the same result then.

```
Replaced `new` in src/lib.rs (line 1265, 1 lines -> 1). attempt 4 of 4 on `new` — LAST attempt on this function · 4 of 15 edits used in this cell.

--- cargo check ---
gates: check FAILED

GATE check FAILED (603ms)

error unknown start of token: \ (x14)
  src/lib.rs:1265:51
    1262 |     ///
    1263 |     /// Returns `Err` if `val` is NaN
    1264 |     #[allow(unused_variables, unused_mut)]
  > 1265 |     pub fn new(val: T) -> Result<Self, FloatIsNan>\n{\n    if val.is_nan() {\n        Err(FloatIsNan)\n    } else {\n        Ok(unsafe { NotNan::new_unchecked(val) })\n    }\n}
    1266 | }
    1267 | 
    1268 | impl<T> NotNan<T> {

error expected one of `!`, `+`, `::`, `where`, or `{`, found `n` (x2)
  src/lib.rs:1265:52
    1262 |     ///
    1263 |     /// Returns `Err` if `val` is NaN
    1264 |     #[allow(unused_variables, unused_mut)]
  > 1265 |     pub fn new(val: T) -> Result<Self, FloatIsNan>\n{\n    if val.is_nan() {\n        Err(FloatIsNan)\n    } else {\n        Ok(unsafe { NotNan::new_unchecked(val) })\n    }\n}
    1266 | }
    1267 | 
    1268 | impl<T> NotNan<T> {
  ^ expected one of `!`, `+`, `::`, `where`, or `{`
  also: src/lib.rs:1260 while parsing this item list starting here
  also: src/lib.rs:1266 the item list ends here

error[E0599] no associated function or constant named `new` found for struct `NotNan<_>` in the current scope (x2)
  src/lib.rs:1379:17
    1376 |     type Error = FloatIsNan;
    1377 |     #[inline]
    1378 |     fn try_from(v: f32) -> Result<Self, Self::Error> {
  > 1379 |         NotNan::new(v)
    1380 |     }
    1381 | }
    1382 | 
  ^ associated function or constant not found in `NotNan<_>`
  also: src/lib.rs:1258 associated function or constant `new` not found for this struct
  src/lib.rs:1258 declares:
  | pub struct NotNan<T>(T);
  help: if you're trying to build a new `NotNan<_>` consider using one of the following associated functions:
NotNan::<T>::new_unchecked
NotNan::<T>::unchecked_new
  help: there is a method `ne` with a similar name
  suggested: ne

error[E0599] no associated function or constant named `new` found for struct `NotNan<_>` in the current scope (x2)
  src/lib.rs:1387:17
    1384 |     type Error = FloatIsNan;
    1385 |     #[inline]
    1386 |     fn try_from(v: f64) -> Result<Self, Self::Error> {
  > 1387 |         NotNan::new(v)
    1388 |     }
    1389 | }
    1390 | 
  ^ associated function or constant not found in `NotNan<_>`
  also: src/lib.rs:1258 associated function or constant `new` not found for this struct
  help: if you're trying to build a new `NotNan<_>` consider using one of the following associated functions:
NotNan::<T>::new_unchecked
NotNan::<T>::unchecked_new
  help: there is a method `ne` with a similar name
  suggested: ne

error[E0599] no associated function or constant named `new` found for struct `NotNan<_>` in the current scope (x2)
  src/lib.rs:1457:17
    1454 | /// Panics if the provided value is NaN.
    1455 | impl<T: FloatCore + Sum> Sum for NotNan<T> {
    1456 |     fn sum<I: Iterator<Item = NotNan<T>>>(iter: I) -> Self {
  > 1457 |         NotNan::new(iter.map(|v| v.0).sum()).expect("Sum resulted in NaN")
    1458 |     }
    1459 | }
    1460 | 
  ^ associated function or constant not found in `NotNan<_>`
  also: src/lib.rs:1258 associated function or constant `new` not found for this struct
  help: if you're trying to build a new `NotNan<_>` consider using one of the following associated functions:
NotNan::<T>::new_unchecked
NotNan::<T>::unchecked_new
  help: there is a method `ne` with a similar name
  suggested: ne
  [226 errors, 0 warnings; 54 more not shown]

RESULT: FAIL
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check FAILED, test skipped, clippy skipped

GATE check FAILED (603ms)

error unknown start of token: \ (x14)
  src/lib.rs:1265:51
    1262 |     ///
    1263 |     /// Returns `Err` if `val` is NaN
    1264 |     #[allow(unused_variables, unused_mut)]
  > 1265 |     pub fn new(val: T) -> Result<Self, FloatIsNan>\n{\n    if val.is_nan() {\n        Err(FloatIsNan)\n    } else {\n        Ok(unsafe { NotNan::new_unchecked(val) })\n    }\n}
    1266 | }
    1267 | 
    1268 | impl<T> NotNan<T> {

error expected one of `!`, `+`, `::`, `where`, or `{`, found `n` (x2)
  src/lib.rs:1265:52
    1262 |     ///
    1263 |     /// Returns `Err` if `val` is NaN
    1264 |     #[allow(unused_variables, unused_mut)]
  > 1265 |     pub fn new(val: T) -> Result<Self, FloatIsNan>\n{\n    if val.is_nan() {\n        Err(FloatIsNan)\n    } else {\n        Ok(unsafe { NotNan::new_unchecked(val) })\n    }\n}
    1266 | }
    1267 | 
    1268 | impl<T> NotNan<T> {
  ^ expected one of `!`, `+`, `::`, `where`, or `{`
  also: src/lib.rs:1260 while parsing this item list starting here
  also: src/lib.rs:1266 the item list ends here

error[E0599] no associated function or constant named `new` found for struct `NotNan<_>` in the current scope (x2)
  src/lib.rs:1379:17
    1376 |     type Error = FloatIsNan;
    1377 |     #[inline]
    1378 |     fn try_from(v: f32) -> Result<Self, Self::Error> {
  > 1379 |         NotNan::new(v)
    1380 |     }
    1381 | }
    1382 | 
  ^ associated function or constant not found in `NotNan<_>`
  also: src/lib.rs:1258 associated function or constant `new` not found for this struct
  src/lib.rs:1258 declares:
  | pub struct NotNan<T>(T);
  help: if you're trying to build a new `NotNan<_>` consider using one of the following associated functions:
NotNan::<T>::new_unchecked
NotNan::<T>::unchecked_new
  help: there is a method `ne` with a similar name
  suggested: ne

error[E0599] no associated function or constant named `new` found for struct `NotNan<_>` in the current scope (x2)
  src/lib.rs:1387:17
    1384 |     type Error = FloatIsNan;
    1385 |     #[inline]
    1386 |     fn try_from(v: f64) -> Result<Self, Self::Error> {
  > 1387 |         NotNan::new(v)
    1388 |     }
    1389 | }
    1390 | 
  ^ associated function or constant not found in `NotNan<_>`
  also: src/lib.rs:1258 associated function or constant `new` not found for this struct
  help: if you're trying to build a new `NotNan<_>` consider using one of the following associated functions:
NotNan::<T>::new_unchecked
NotNan::<T>::unchecked_new
  help: there is a method `ne` with a similar name
  suggested: ne

error[E0599] no associated function or constant named `new` found for struct `NotNan<_>` in the current scope (x2)
  src/lib.rs:1457:17
    1454 | /// Panics if the provided value is NaN.
    1455 | impl<T: FloatCore + Sum> Sum for NotNan<T> {
    1456 |     fn sum<I: Iterator<Item = NotNan<T>>>(iter: I) -> Self {
  > 1457 |         NotNan::new(iter.map(|v| v.0).sum()).expect("Sum resulted in NaN")
    1458 |     }
    1459 | }
    1460 | 
  ^ associated function or constant not found in `NotNan<_>`
  also: src/lib.rs:1258 associated function or constant `new` not found for this struct
  help: if you're trying to build a new `NotNan<_>` consider using one of the following associated functions:
NotNan::<T>::new_unchecked
NotNan::<T>::unchecked_new
  help: there is a method `ne` with a similar name
  suggested: ne
  [226 errors, 0 warnings; 54 more not shown]

RESULT: FAIL
```

_6 of these 9 were repeats of an earlier attempt._

## What is in the file right now

The crate currently holds the body from attempt 9 above — the best-scoring one so far, restored for you.
It passes 0 of 28 tests for this function.

It is a starting point, not a verdict. Read its result above before replacing it.
