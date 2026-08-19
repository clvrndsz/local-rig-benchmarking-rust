Exactly one function in this crate has had its body replaced with `todo!()`:

    fn matches_from( &self, mut follows_separator: bool, mut file: std::str::Chars, i: usize, options: MatchOptions, ) -> MatchResult

It is in `src/lib.rs` at line 800. Implement it so the crate's tests pass.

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

1. Call `contract` with path `src/lib.rs` and function `matches_from`. It returns the
   doc comment, the definition of every type in the signature **with its real
   field and variant names**, and the tests that specify this function. Those
   tests are the specification — read them before writing anything. Do not go
   hunting for tests yourself: they are often inside the same file rather than
   under `tests/`.
2. Call `fill_fn` with the file `src/lib.rs`, the function `matches_from`, and the body.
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

- Change only the body of `matches_from`. Do not edit any other function.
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

# contract for `matches_from` — src/lib.rs:801
in impl Pattern

    #[allow(unused_variables, unused_mut)]
fn matches_from( &self, mut follows_separator: bool, mut file: std::str::Chars, i: usize, options: MatchOptions, ) -> MatchResult

## types named above

/// Configuration options to modify the behaviour of `Pattern::matches_with(..)`.
#[allow(missing_copy_implementations)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct MatchOptions {
    /// Whether or not patterns should be matched in a case-sensitive manner.
    /// This currently only considers upper/lower case relationships between
    /// ASCII characters, but in future this might be extended to work with
    /// Unicode.
    pub case_sensitive: bool,

    /// Whether or not path-component separator characters (e.g. `/` on
    /// Posix) must be matched by a literal `/`, rather than by `*` or `?` or
    /// `[...]`.
    pub require_literal_separa
#[derive(Copy, Clone, PartialEq)]
enum MatchResult {
    Match,
    SubPatternDoesntMatch,
    EntirePatternDoesntMatch,
}
/// A compiled Unix shell style pattern.
///
/// - `?` matches any single character.
///
/// - `*` matches any (possibly empty) sequence of characters.
///
/// - `**` matches the current directory and arbitrary
///   subdirectories. To match files in arbitrary subdirectories, use
///   `**/*`.
///
///   This sequence **must** form a single path component, so both
///   `**a` and `b**` are invalid and will result in an error.  A
///   sequence of more than two consecutive `*` characters is also
///   invalid.
///
/// - `[...]` matches any character inside the brackets.  Character sequences
///   can also specify ranges of characters, as ordered by Unicode, so e.g.
///   `[0-9]` specifies any 

## tests that exercise `matches_from` (4)

// src/lib.rs  (via `matches_with`)
fn test_range_pattern() {
        let pat = Pattern::new("a[0-9]b").unwrap();
        for i in 0..10 {
            assert!(pat.matches(&format!("a{}b", i)));
        }
        assert!(!pat.matches("a_b"));

        let pat = Pattern::new("a[!0-9]b").unwrap();
        for i in 0..10 {
            assert!(!pat.matches(&format!("a{}b", i)));
        }
        assert!(pat.matches("a_b"));

        let pats = ["[a-z123]", "[1a-z23]", "[123a-z]"];
        for &p in pats.iter() {
            let pat = Pattern::new(p).unwrap();
            for c in "abcdefghijklmnopqrstuvwxyz".chars() {
                assert!(pat.matches(&c.to_string()));
            }
            for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars() {
                let options = MatchOptions {
                    case_sensitive: false,
                    ..MatchOptions::new()
                };
                assert!(pat.matches_with(&c.to_string(), options));
            }
            assert!(pat.matches("1"));
            assert!(pat.matches("2"));
            assert!(pat.matches("3"));
        }

        let pats = ["[abc-]", "[-abc]", "[a-c-]"];
        for &p in pats.iter() {
            let pat = Pattern::new(p).unwrap

// src/lib.rs  (via `matches_with`)
fn test_pattern_matches_case_insensitive() {
        let pat = Pattern::new("aBcDeFg").unwrap();
        let options = MatchOptions {
            case_sensitive: false,
            require_literal_separator: false,
            require_literal_leading_dot: false,
        };

        assert!(pat.matches_with("aBcDeFg", options));
        assert!(pat.matches_with("abcdefg", options));
        assert!(pat.matches_with("ABCDEFG", options));
        assert!(pat.matches_with("AbCdEfG", options));
    }

// src/lib.rs  (via `matches_with`)
fn test_pattern_matches_case_insensitive_range() {
        let pat_within = Pattern::new("[a]").unwrap();
        let pat_except = Pattern::new("[!a]").unwrap();

        let options_case_insensitive = MatchOptions {
            case_sensitive: false,
            require_literal_separator: false,
            require_literal_leading_dot: false,
        };
        let options_case_sensitive = MatchOptions {
            case_sensitive: true,
            require_literal_separator: false,
            require_literal_leading_dot: false,
        };

        assert!(pat_within.matches_with("a", options_case_insensitive));
        assert!(pat_within.matches_with("A", options_case_insensitive));
        assert!(!pat_within.matches_with("A", options_case_sensitive));

        assert!(!pat_except.matches_with("a", options_case_insensitive));
        assert!(!pat_except.matches_with("A", options_case_insensitive));
        assert!(pat_except.matches_with("A", options_case_sensitive));
    }

// src/lib.rs  (via `matches_with`)
fn test_pattern_matches_require_literal_separator() {
        let options_require_literal = MatchOptions {
            case_sensitive: true,
            require_literal_separator: true,
            require_literal_leading_dot: false,
        };
        let options_not_require_literal = MatchOptions {
            case_sensitive: true,
            require_literal_separator: false,
            require_literal_leading_dot: false,
        };

        assert!(Pattern::new("abc/def")
            .unwrap()
            .matches_with("abc/def", options_require_literal));
        assert!(!Pattern::new("abc?def")
            .unwrap()
            .matches_with("abc/def", options_require_literal));
        assert!(!Pattern::new("abc*def")
            .unwrap()
            .matches_with("abc/def", options_require_literal));
        assert!(!Pattern::new("abc[/]def")
            .unwrap()
            .matches_with("abc/def", options_require_literal));

        assert!(Pattern::new("abc/def")
            .unwrap()
            .matches_with("abc/def", options_not_require_literal));
        assert!(Pattern::new("abc?def")
            .unwrap()
            .matches_with("abc/def", options_not_require


## how src/lib.rs writes its other functions

Shown so the style you write matches the code around it.

pub fn as_str(&self) -> &str {
        &self.original
    }

pub fn matches_path_with(&self, path: &Path, options: MatchOptions) -> bool {
        // FIXME (#9639): This needs to handle non-utf8 paths
        path.to_str()
            .map_or(false, |s| self.matches_with(s, options))
    }

## Already attempted (4)

Each entry is a body that was sent, and what the tools said about it.
The tool output is quoted exactly as it was returned.

### 1. `matches_from` via fill_fn

```rust
        // This function recursively matches the pattern tokens against the input string chars
        let mut pattern_index = i;
        let mut file_index = 0;
        let mut chars = file.collect::<Vec<char>>();
        let pattern_tokens = &self.tokens;

        // If we've consumed all pattern tokens, then we have a match
        if pattern_index >= pattern_tokens.len() {
            return Match;
        }

        let token = &pattern_tokens[pattern_index];

        match *token {
            PatternToken::Char(c) => {
                if file_index < chars.len() && chars[file_index] == c {
                    // Continue matching with next pattern token and next character
                    return self.matches_from(follows_separator, file, i + 1, options);
                } else {
                    return SubPatternDoesntMatch;
                }
            },
            PatternToken::AnyChar => {
                if file_index < chars.len() {
                    // Any single character matches, move to next pattern token and char
                    return self.matches_from(follows_separator, file, i + 1, options);
                } else {
                    return SubPatternDoesntMatch;
                }
            },
            PatternToken::AnySequence => {
                // Handle * - it can match any sequence of characters (including empty)
                // Try matching different lengths
                for j in file_index..=chars.len() {
                    // Recursively try to match from next token with the rest of the input
                    let inner_result = self.matches_from(follows_separator, 
    // ... 77 lines elided ...
                return SubPatternDoesntMatch;
            }
        }
```

```
Filled `matches_from` in src/lib.rs. attempt 1 of 4 on `matches_from` · 1 of 15 edits used in this cell.

--- cargo check ---
gates: check FAILED

GATE check FAILED (354ms)

error[E0308] mismatched types (x2)
  src/lib.rs:845:25
    842 |                     // Recursively try to match from next token with the rest of the input
    843 |                     let inner_result = self.matches_from(
    844 |                         follows_separator,
  > 845 |                         chars[j..].iter().cloned(),
    846 |                         i + 1,
    847 |                         options,
    848 |                     );
  ^ expected `Chars<'_>`, found `Cloned<Iter<'_, char>>`
  also: src/lib.rs:843 arguments to this method are incorrect
  help: expected struct `Chars<'_>`
   found struct `Cloned<std::slice::Iter<'_, char>>`
  help: method defined here

error[E0308] mismatched types (x2)
  src/lib.rs:875:25
    872 |                 for j in file_index..=chars.len() {
    873 |                     let inner_result = self.matches_from(
    874 |                         follows_separator,
  > 875 |                         chars[j..].iter().cloned(),
    876 |                         i + 1,
    877 |                         options,
    878 |                     );
  ^ expected `Chars<'_>`, found `Cloned<Iter<'_, char>>`
  also: src/lib.rs:873 arguments to this method are incorrect
  help: expected struct `Chars<'_>`
   found struct `Cloned<std::slice::Iter<'_, char>>`
  help: method defined here
  [4 errors, 2 warnings]

RESULT: FAIL
```

_No `rust_gate` run followed this edit, so whether it passes the tests is unknown._

### 2. `matches_from` via fill_fn

```rust
        let pattern_tokens = &self.tokens;

        // Base case: if we've consumed all pattern tokens, we match
        if i >= pattern_tokens.len() {
            return Match;
        }

        let token = &pattern_tokens[i];
        let mut file_chars = file.clone();  // Clone chars to work with them

        match *token {
            PatternToken::Char(c) => {
                // Check if there's a character and it matches
                if let Some(file_char) = file_chars.next() {
                    if chars_eq(file_char, c, options.case_sensitive) {
                        return self.matches_from(follows_separator, file_chars, i + 1, options);
                    }
                }
                return SubPatternDoesntMatch;
            },
            PatternToken::AnyChar => {
                // Any single character matches (but not empty)
                if let Some(_) = file_chars.next() {
                    return self.matches_from(follows_separator, file_chars, i + 1, options);
                }
                return SubPatternDoesntMatch;
            },
            PatternToken::AnySequence => {
                // * wildcard - match zero or more characters
                // Try matching at current position with empty sequence first (0-length match)
                let result = self.matches_from(follows_separator, file, i + 1, options);
                if result == Match {
                    return Match;
                }
                
                // Try to match one character and then continue with the same token
    // ... 53 lines elided ...
                return SubPatternDoesntMatch;
            },
        }
```

```
Filled `matches_from` in src/lib.rs. attempt 2 of 4 on `matches_from` · 2 of 15 edits used in this cell.

--- cargo check ---
gates: check FAILED

GATE check FAILED (253ms)

error[E0382] borrow of moved value: `file` (x2)
  src/lib.rs:844:40
    841 |                 }
    842 | 
    843 |                 // Try to match one character and then continue with the same token
  > 844 |                 let mut current_file = file.clone();
    845 |                 if let Some(_) = current_file.next() {
    846 |                     // Move through the file chars one by one trying to match
    847 |                     while let Some(_) = current_file.next() {
  ^ value borrowed here after move
  also: src/lib.rs:838 value moved here
  also: src/lib.rs:804 move occurs because `file` has type `Chars<'_>`, which does not implement the `Copy` trait
  help: consider changing this parameter type in method `matches_from` to borrow instead if owning the value isn't necessary
  help: consider cloning the value if the performance cost is acceptable
  suggested: .clone()

error[E0382] borrow of moved value: `file` (x2)
  src/lib.rs:866:40
    863 |                     return Match;
    864 |                 }
    865 | 
  > 866 |                 let mut current_file = file.clone();
    867 |                 while let Some(file_char) = current_file.next() {
    868 |                     // If we encounter a separator and require literal separators, then we can't match across it
    869 |                     // This is complex logic - for now, let's try simple approach first:
  ^ value borrowed here after move
  also: src/lib.rs:861 value moved here
  also: src/lib.rs:804 move occurs because `file` has type `Chars<'_>`, which does not implement the `Copy` trait
  help: consider changing this parameter type in method `matches_from` to borrow instead if owning the value isn't necessary
  help: consider cloning the value if the performance cost is acceptable
  suggested: .clone()
  [4 errors, 2 warnings]

RESULT: FAIL
```

_No `rust_gate` run followed this edit, so whether it passes the tests is unknown._

### 3. `matches_from` via fill_fn

```rust
        // This is a recursive helper to match patterns against chars
        fn match_pattern_recursive(
            pattern: &Pattern,
            pattern_index: usize,
            file_chars: std::str::Chars,
            options: MatchOptions,
            follows_separator: bool,
        ) -> MatchResult {
            let pattern_tokens = &pattern.tokens;
            
            if pattern_index >= pattern_tokens.len() {
                return Match;
            }
            
            let token = &pattern_tokens[pattern_index];
            
            match *token {
                PatternToken::Char(c) => {
                    let mut chars = file_chars.clone();
                    if let Some(file_char) = chars.next() {
                        if chars_eq(file_char, c, options.case_sensitive) {
                            return match_pattern_recursive(pattern, pattern_index + 1, chars, options, follows_separator);
                        }
                    }
                    SubPatternDoesntMatch
                },
                PatternToken::AnyChar => {
                    let mut chars = file_chars.clone();
                    if let Some(_) = chars.next() {
                        return match_pattern_recursive(pattern, pattern_index + 1, chars, options, follows_separator);
                    }
                    SubPatternDoesntMatch
                },
                PatternToken::AnySequence => {
                    // Try to match empty sequence first (0 length)
                    let result = match_pattern_recursive(pattern, pattern_index + 1, file_chars, options, follows_separator);
    // ... 52 lines elided ...

        // Call helper function  
        match_pattern_recursive(self, i, file, options, follows_separator)
```

```
Filled `matches_from` in src/lib.rs. attempt 3 of 4 on `matches_from` · 3 of 15 edits used in this cell.

--- cargo check ---
gates: check FAILED

GATE check FAILED (253ms)

error[E0382] borrow of moved value: `file_chars` (x2)
  src/lib.rs:867:37
    864 |                     }
    865 | 
    866 |                     // For non-empty sequences, we try matching one char then continuing with same token
  > 867 |                     let mut chars = file_chars.clone();
    868 |                     while let Some(_) = chars.next() {
    869 |                         // Try the rest of the string from this point on with the same token
    870 |                         let next_result = match_pattern_recursive(
  ^ value borrowed here after move
  also: src/lib.rs:858 value moved here
  also: src/lib.rs:812 move occurs because `file_chars` has type `Chars<'_>`, which does not implement the `Copy` trait
  help: consider changing this parameter type in function `match_pattern_recursive` to borrow instead if owning the value isn't necessary
  help: consider cloning the value if the performance cost is acceptable
  suggested: .clone()

error[E0382] borrow of moved value: `chars` (x2)
  src/lib.rs:868:41
    865 | 
    866 |                     // For non-empty sequences, we try matching one char then continuing with same token
    867 |                     let mut chars = file_chars.clone();
  > 868 |                     while let Some(_) = chars.next() {
    869 |                         // Try the rest of the string from this point on with the same token
    870 |                         let next_result = match_pattern_recursive(
    871 |                             pattern,
  ^ value borrowed here after move
  also: src/lib.rs:868 inside of this loop
  also: src/lib.rs:873 value moved here, in previous iteration of loop
  also: src/lib.rs:867 move occurs because `chars` has type `Chars<'_>`, which does not implement the `Copy` trait
  help: consider changing this parameter type in function `match_pattern_recursive` to borrow instead if owning the value isn't necessary
  help: consider moving the expression out of the loop so it is only moved once
  help: consider cloning the value if the performance cost is acceptable
  suggested: let mut value = match_pattern_recursive( /                             pattern, /                             pattern_index,

error[E0382] borrow of moved value: `file_chars` (x2)
  src/lib.rs:896:37
    893 |                         return Match;
    894 |                     }
    895 | 
  > 896 |                     let mut chars = file_chars.clone();
    897 |                     while let Some(ch) = chars.next() {
    898 |                         // With recursive sequence, we don't need to be as restrictive
    899 |                         let next_result = match_pattern_recursive(
  ^ value borrowed here after move
  also: src/lib.rs:888 value moved here
  also: src/lib.rs:812 move occurs because `file_chars` has type `Chars<'_>`, which does not implement the `Copy` trait
  help: consider changing this parameter type in function `match_pattern_recursive` to borrow instead if owning the value isn't necessary
  help: consider cloning the value if the performance cost is acceptable
  suggested: .clone()

error[E0382] borrow of moved value: `chars` (x2)
  src/lib.rs:897:42
    894 |                     }
    895 | 
    896 |                     let mut chars = file_chars.clone();
  > 897 |                     while let Some(ch) = chars.next() {
    898 |                         // With recursive sequence, we don't need to be as restrictive
    899 |                         let next_result = match_pattern_recursive(
    900 |                             pattern,
  ^ value borrowed here after move
  also: src/lib.rs:897 inside of this loop
  also: src/lib.rs:902 value moved here, in previous iteration of loop
  also: src/lib.rs:896 move occurs because `chars` has type `Chars<'_>`, which does not implement the `Copy` trait
  help: consider changing this parameter type in function `match_pattern_recursive` to borrow instead if owning the value isn't necessary
  help: consider moving the expression out of the loop so it is only moved once
  help: consider cloning the value if the performance cost is acceptable
  suggested: let mut value = match_pattern_recursive( /                             pattern, /                             pattern_index,
  [8 errors, 2 warnings]

RESULT: FAIL
```

_No `rust_gate` run followed this edit, so whether it passes the tests is unknown._

### 4. `matches_from` via fill_fn

```rust
        // Base case: no more pattern tokens, so match succeeded
        if i >= self.tokens.len() {
            return Match;
        }

        let token = &self.tokens[i];
        
        // Helper to get next character from the file chars. We need this to avoid 
        // complications with moving/ownership of Chars
        let mut next_char = file.clone();
        let next_char_result = next_char.next();
        
        match *token {
            PatternToken::Char(c) => {
                if let Some(file_char) = next_char_result {
                    if chars_eq(file_char, c, options.case_sensitive) {
                        // Matched character, continue with rest
                        return self.matches_from(follows_separator, next_char, i + 1, options);
                    }
                }
                SubPatternDoesntMatch
            },
            PatternToken::AnyChar => {
                if next_char_result.is_some() {
                    // Any character matches
                    return self.matches_from(follows_separator, next_char, i + 1, options);
                }
                SubPatternDoesntMatch
            },
            PatternToken::AnySequence => {
                // Try matching empty sequence (0 characters) first
                let result = self.matches_from(follows_separator, file, i + 1, options);
                if result == Match {
                    return Match;
                }
                
    // ... 36 lines elided ...
                SubPatternDoesntMatch
            },
        }
```

```
Filled `matches_from` in src/lib.rs. attempt 4 of 4 on `matches_from` — LAST attempt on this function · 4 of 15 edits used in this cell.

--- cargo check ---
gates: check ok

check passed. TESTS WERE NOT RUN — this does not mean the code is correct, only that it compiles. Run rust_gate with tier=full to check behaviour against the tests.
```

and the full gate, run on the crate this left behind:

```
gates: policy ok, fmt ok, check ok, test FAILED, clippy FAILED

GATE test FAILED (1753ms)
  16 passed, 8 failed, 2 ignored

  FAILED test::test_pattern_from_str at src/lib.rs:1118:9
    thread 'test::test_pattern_from_str' panicked at src/lib.rs:1118:9:
    assertion failed: "a*b".parse::<Pattern>().unwrap().matches("a_b")

  FAILED test::test_pattern_matches at src/lib.rs:1333:9
    thread 'test::test_pattern_matches' panicked at src/lib.rs:1333:9:
    assertion failed: txt_pat.matches("gareth_says_hello.txt")

  FAILED test::test_pattern_matches_require_literal_separator at src/lib.rs:1410:9
    thread 'test::test_pattern_matches_require_literal_separator' panicked at src/lib.rs:1410:9:
    assertion failed: !Pattern::new("abc?def").unwrap().matches_with("abc/def",
            options_require_literal)

  FAILED test::test_pattern_matches_require_literal_leading_dot at src/lib.rs:1452:9
    thread 'test::test_pattern_matches_require_literal_leading_dot' panicked at src/lib.rs:1452:9:
    assertion failed: f(options_not_require_literal_leading_dot)

  FAILED test::test_wildcards at src/lib.rs:1208:9
    thread 'test::test_wildcards' panicked at src/lib.rs:1208:9:
    assertion failed: Pattern::new("a*b").unwrap().matches("a_b")

GATE clippy FAILED (552ms)

error[unused_imports] unused import: `EntirePatternDoesntMatch` (x2)
  src/lib.rs:82:19
    79 | use std::str::FromStr;
    80 | 
    81 | use CharSpecifier::{CharRange, SingleChar};
  > 82 | use MatchResult::{EntirePatternDoesntMatch, Match, SubPatternDoesntMatch};
    83 | use PatternToken::AnyExcept;
    84 | use PatternToken::{AnyChar, AnyRecursiveSequence, AnySequence, AnyWithin, Char};
    85 | 
  help: `-D unused-imports` implied by `-D warnings`
  help: to override `-D warnings` add `#[allow(unused_imports)]`
  help: remove the unused import
  suggested: 

error[dead_code] variant `EntirePatternDoesntMatch` is never constructed (x2)
  src/lib.rs:600:5
    597 | enum MatchResult {
    598 |     Match,
    599 |     SubPatternDoesntMatch,
  > 600 |     EntirePatternDoesntMatch,
    601 | }
    602 | 
    603 | const ERROR_WILDCARDS: &str = "wildcards are either regular `*` or recursive `**`";
  also: src/lib.rs:597 variant in this enum
  help: `MatchResult` has a derived impl for the trait `Clone`, but this is intentionally ignored during dead code analysis
  help: `-D dead-code` implied by `-D warnings`
  help: to override `-D warnings` add `#[expect(dead_code)]` or `#[allow(dead_code)]`

error[clippy::only_used_in_recursion] parameter is only used in recursion (x2)
  src/lib.rs:803:13
    800 |     #[allow(unused_variables, unused_mut)]
    801 |     fn matches_from(
    802 |         &self,
  > 803 |         mut follows_separator: bool,
    804 |         mut file: std::str::Chars,
    805 |         i: usize,
    806 |         options: MatchOptions,
  help: parameter used here
  help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.97.0/index.html#only_used_in_recursion
  help: `-D clippy::only-used-in-recursion` implied by `-D warnings`
  suggested: _follows_separator
  [7 errors, 0 warnings; 1 pre-existing suppressed]

RESULT: FAIL
```

## What is in the file right now

The crate currently holds the body from attempt 4 above — the best-scoring one so far, restored for you.
It passes 7 of 15 tests for this function.

It is a starting point, not a verdict. Read its result above before replacing it.
