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

# Error-class playbook

Look up the code before editing. The right-hand column is the fix rustc or
habit reaches for that usually makes the design worse.

## Ownership and borrowing

### E0502 — cannot borrow as mutable because also borrowed as immutable

The immutable borrow is still live when the mutable one starts.

**Fix:** end the immutable borrow before mutating. Copy the value you need out
of the collection first, or work with a key/index rather than a reference.

```rust
// broken: `item` borrows self.items across the insert
let item = self.items.get(id).ok_or(Error::NotFound)?;
self.items.insert(id.to_string(), item.qty - qty);

// fixed: the borrow ends at the semicolon
let qty_before = self.items.get(id).ok_or(Error::NotFound)?.qty;
self.items.insert(id.to_string(), qty_before - qty);
```

**Resist:** cloning the whole collection.

Note that two-phase borrows make some apparent conflicts legal — argument
evaluation completes before the mutable borrow activates. If it compiles, it
was never an error.

### E0382 — use of moved value

**Fix:** borrow instead of moving (`&x`), or reorder so the move happens last,
or restructure so only one owner is needed.

**Resist:** `.clone()`. Rustc suggests it directly and it is the single most
common way generated Rust acquires needless allocation. Clone only when the
value is genuinely cheap or genuinely needs a second owner.

### E0499 — cannot borrow as mutable more than once

**Fix:** `split_at_mut` / `iter_mut` for disjoint slice halves; indices instead
of references; or scope the first borrow into a block so it ends early.

**Resist:** `RefCell`, which moves the same error to runtime.

### E0597 / E0505 / E0716 — does not live long enough

**Fix:** hoist the owned value into a scope that outlives the borrow. Usually
the struct should *own* its data rather than borrow it — swap `&'a str` for
`String` and the problem disappears.

**Resist:** sprinkling lifetime parameters until it compiles. That propagates
the constraint outward to every caller.

### E0507 — cannot move out of borrowed content

You have a `&T` and are trying to take the `T`.

**Fix:** borrow instead (`&`), or match with `ref`. If you own the slot and
genuinely need the value out, `std::mem::take`/`replace`, or `Option::take`.
Often the method just wants `&self` and you reached for `self`.

**Resist:** `.clone()`. Rustc suggests it and it is the second most common way
generated Rust acquires needless allocation — see E0382. Also resist
`.to_owned()` on a `&str` you only ever read.

### E0515 — cannot return reference to local variable

**Fix:** return the owned value (`String`, `Vec<T>`), or take a `&mut` buffer
the caller owns, or return an index/range into data the caller already holds.

**Resist:** adding lifetime annotations to force it through. The data dies at
the end of the function; no annotation can outlive that. And never `Box::leak`.

### E0596 / E0594 — cannot borrow as mutable, or assign behind `&`

**Fix:** declare the binding `mut`, or change the receiver from `&self` to
`&mut self`. The fix is almost always one word.

**Resist:** `RefCell` to dodge the declaration. That converts a compile-time
error into a runtime panic, which is strictly worse.

## Traits and types

### E0277 — trait bound not satisfied

**Check first: is the trait in scope?** A missing `use` accounts for most of
these — `std::io::Write`, `std::fmt::Write`, `itertools::Itertools`,
`futures::StreamExt`, `anyhow::Context`. Read the note lines; rustc names the
required bound.

**Resist:** adding `where` clauses to satisfy the checker without understanding
which impl was expected.

### E0599 — no method named `x` found

Same root cause as E0277 nine times out of ten: the trait providing the method
is not imported. Otherwise the receiver type is not what you think — check
whether you have `Option<T>` where you expected `T`.

**Resist:** reimplementing the method by hand.

### E0308 — mismatched types

Usually one of a small set:

| Found | Expected | Fix |
|---|---|---|
| `&str` | `String` | `.to_string()` / `.into()` |
| `String` | `&str` | `&x` or `.as_str()` |
| `Vec<T>` | `&[T]` | `&x` |
| `Result<T, E>` | `T` | missing `?` |
| `Option<T>` | `T` | `?`, `unwrap_or`, or a match |
| integer widths | | `usize::try_from(x)?`, not `as` |

**Resist:** `as` casts to silence width mismatches — they truncate silently.
Use `try_from` and handle the error.

### E0369 — binary operation cannot be applied to this type

**Fix:** the type does not implement the operator's trait. Derive or implement
it (`PartialEq`, `PartialOrd`, `Add`), or compare the field you actually meant
rather than the whole value.

**Resist:** casting operands with `as` until something compiles, and deriving
`PartialEq` on a type whose equality is genuinely more subtle than field-wise.

### E0106 — missing lifetime specifier

The signature returns a reference with no input to borrow from. Almost always
means the function should return an owned value.

**Resist:** inventing `'static`.

### E0609 — no field on type

**Fix:** call `outline` on the type. The field is named differently, is
private, or you are holding a wrapper — a tuple struct wants `.0`, a newtype
wants a deref.

**Resist:** guessing a second field name. Same rule as E0599: the compiler has
already told you which file to read.

### E0061 — wrong number of arguments

**Fix:** read the signature the diagnostic points at with "defined here". The
usual cause is a method taking `self` called as an associated function, or a
builder step that returns `Self` being called with the receiver passed in.

**Resist:** padding the call with `Default::default()` or a dummy value to make
the count match.

### E0223 — ambiguous associated type

**Fix:** qualify it — `<Type as Trait>::Assoc`, not `Type::Assoc`.

**Resist:** adding type annotations elsewhere hoping inference resolves it.

### E0317 — if may be missing an else clause

An `if` used as an expression must produce the same type on both paths.

**Fix:** add the `else`, or make it a statement by ending the branch with `;`.

**Resist:** returning `()` from one arm and a value from the other.

## Async

### Future is not `Send`

A non-`Send` value (`Rc`, `RefCell`, a `MutexGuard`) is held across an `.await`.

**Fix:** end the guard's scope before the await — bind it in an inner block and
drop it. Or swap `Rc` for `Arc`.

### E0521 — borrowed data escapes into a spawned task

`tokio::spawn` requires `'static`.

**Fix:** move owned clones of the specific fields in, not the whole struct.

## Constructors and shapes

Mined from 163 transcripts: these outnumber borrow-checker errors in this
harness roughly 400 to zero, because filling a body into an already-typed crate
goes wrong at *names and shapes*, not at ownership.

### E0533 / E0423 / E0532 / E0164 — expected value, found struct variant

The variant carries fields and you used it as a bare value.

**Fix:** construct it with them — `FromHexError::InvalidHexCharacter { c, index }`.
In a *pattern*, bind or ignore them — `Variant { c, .. }`. Call `outline` on the
enum to read the real field names.

**Resist:** inventing a unit variant that "ought to" exist alongside it.

### E0063 / E0559 / E0560 — wrong fields in an initializer

**Fix:** `outline` the type and use exactly the fields it declares. E0063 means
one is missing; E0559/E0560 mean a name does not exist.

**Resist:** `..Default::default()` to paper over a missing field. It compiles
only if the type implements Default, and it hides which field you forgot.

### E0762 / E0763 — unterminated character or byte literal

Not a logic error: the body was cut off mid-literal because the reply ran out
of room.

**Fix:** send a shorter body. If the function needs that much code, do it in two
edits rather than one.

**Resist:** re-sending the same text — it will truncate at the same place.

### E0605 / E0606 — non-primitive cast

**Fix:** `as` converts primitives and pointers only. Between other types use
`From`/`Into`, `TryFrom` when it can fail, or the named conversion
(`.to_string()`, `.as_bytes()`, `.as_str()`).

**Resist:** stacking `as` casts until it compiles.

### E0574 — expected struct or variant, found enum

**Fix:** name the variant, not the enum — `Enum::Variant`, not `Enum`.

## Names and visibility

### E0425 / E0433 — cannot find value, or undeclared crate or module

The name does not exist as written.

**Fix:** call `outline` on the file the error points at and use a name that is
actually there. For E0433 the path is wrong or the `use` is missing.

**Resist:** inventing a second plausible name. One wrong guess is a typo; two
is a search strategy, and it is the wrong one.

### E0603 — item is private

**Fix:** use the public re-export path — crates commonly re-export internals at
the root — or accept that the item is internal and find the public API that
exposes what you need.

**Resist:** editing the dependency to make it `pub`.

## Cargo and features

### E0432 — unresolved import that "should" exist

A feature gate is off. Check the crate's feature table on docs.rs and the
`features = [...]` in `Cargo.toml`. `tokio` in particular puts nearly
everything behind features (`rt-multi-thread`, `macros`, `net`, `time`).

### Trait/type exists in docs but not in your version

You read docs for `latest`, not the pinned version. Re-read at the version in
`Cargo.lock`.

## Already attempted (1)

Each entry is a body that was sent, and what the tools said about it.
The tool output is quoted exactly as it was returned.

### 1. `numeric_identifier` via fill_fn

```rust
    let bytes = input.as_bytes();

    // Count consecutive digits from the start
    let mut len = 0;
    for b in bytes {
        if matches!(b, b'0'..=b'9') {
            len += 1;
        } else {
            break;
        }
    }

    // Need at least one digit
    if len == 0 {
        return Err(Error::new(ErrorKind::UnexpectedEnd(pos)));
    }

    // No leading zeros allowed in semver numeric identifiers
    if bytes[0] == b'0' && len > 1 {
        return Err(Error::new(ErrorKind::LeadingZero(pos)));
    }

    // Parse digits into u64 with overflow checking
    let mut value: u64 = 0;
    for b in &bytes[..len] {
        let digit = (b - b'0') as u64;
        value = match value.checked_mul(10).and_then(|v| v.checked_add(digit)) {
            Some(v) => v,
            None => return Err(Error::new(ErrorKind::Overflow(pos))),
        };
    }

    Ok((value, &input[len..]))
```

```
Filled `numeric_identifier` in src/parse.rs. attempt 1 of 1 on `numeric_identifier` — LAST attempt on this function · 1 of 15 edits used in this cell.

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

  FAILED test_multiple at tests/test_version_req.rs:145:5
    thread 'test_multiple' panicked at tests/test_version_req.rs:145:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character ',' while parsing major version number"

  FAILED test_parse at tests/test_version_req.rs:335:5
    thread 'test_parse' panicked at tests/test_version_req.rs:335:5:
    assertion `left == right` failed
      left: "unexpected end of input while parsing major version number"
     right: "unexpected character '\\0' while parsing major version number"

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

error[clippy::manual_is_ascii_check] manual check for common ascii range (x2)
  src/parse.rs:163:12
    160 |     // Count consecutive digits from the start
    161 |     let mut len = 0;
    162 |     for b in bytes {
  > 163 |         if matches!(b, b'0'..=b'9') {
    164 |             len += 1;
    165 |         } else {
    166 |             break;
  help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#manual_is_ascii_check
  help: `-D clippy::manual-is-ascii-check` implied by `-D warnings`
  help: to override `-D warnings` add `#[allow(clippy::manual_is_ascii_check)]`
  suggested: b.is_ascii_digit()
  [4 errors, 0 warnings]

RESULT: FAIL
```

## What is in the file right now

The crate currently holds the body from attempt 1 above — the best-scoring one so far, restored for you.
It passes 29 of 32 tests for this function.

It is a starting point, not a verdict. Read its result above before replacing it.
