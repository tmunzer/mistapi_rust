# 1 · Your first Rust library

**Goal** — Read and change a small library from a program that uses it. Set aside about 45–75 minutes. You need a terminal and an editor. All commands in this course use the `sdk/` directory as the working directory unless a lesson says otherwise.

## Get to the first green test

From the course root, run `cd sdk` and check that the example and its test work.

```sh
rustc --version
cargo --version
cargo run --example first_site
cargo test
```

Rustup manages toolchains. `rustc` compiles Rust, and Cargo resolves dependencies, builds packages, runs tests, and prepares releases. This starter uses Rust's 2024 edition, which requires Rust 1.85 or newer. On this Mac, Homebrew has Rustup and a stable toolchain. If your shell finds `rustup` but cannot find `cargo` or `rustc`, run `export PATH="$(brew --prefix rustup)/bin:$PATH"` in that shell, then repeat the four commands. On a new machine, install stable with Rustup and reopen the shell. [Install Rust](https://rust-lang.org/tools/install/) · [Cargo first steps](https://doc.rust-lang.org/cargo/getting-started/first-steps.html)

Inspect [Cargo.toml](../sdk/Cargo.toml), [src/lib.rs](../sdk/src/lib.rs), and [examples/first_site.rs](../sdk/examples/first_site.rs) side by side. A Cargo **package** has a manifest, like `pyproject.toml`. A **crate** is one compilation unit. The package currently builds a library crate and an example executable that imports it with `use mistapi::Site;`. A Rust integration test or consumer can reach only the library's public API. `cargo check` gives fast compiler feedback without building an executable.

## Read the example as a caller

```rust
let site = Site::new(
    "00000000-0000-4000-8000-000000000001".to_owned(),
    "Paris".to_owned(),
);
println!("{} ({})", site.name(), site.id());
```

`let` introduces a binding. Its type is inferred. `Site::new` calls an associated function defined in `impl Site`. The function returns `Self`, the type being implemented. `Self { id, name }` constructs it using field shorthand. The final expression supplies the return value. A trailing semicolon discards that value. `println!` is a macro. Its braces are checked against the arguments at compile time.

A string literal is a borrowed `&str` backed by the program. `to_owned()` creates a `String` that owns storage. Calling `Site::new` transfers those two strings into the site. When the site leaves scope, Rust drops its fields. In Go, assigning a struct containing strings still lets you use the original struct. In Rust, assigning this `Site` moves it. This distinction will matter when you build a login challenge that can be consumed exactly once. [Rust Book on ownership](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html)

## Make the compiler teach you

1. In the example, add `let selected = site;` immediately before `println!`. Predict whether the print will compile, then run `cargo check --example first_site`. Find the diagnostic's two locations for the move and the later use.
2. Change it to `let selected = &site;` and print `selected.name()` and `site.id()`. Both bindings can read the same value. A shared borrow, `&Site`, gives temporary access to the owner. Write a sentence explaining who frees the site name.
3. Examine `fn name(&self) -> &str`. `&self` borrows the receiver. The returned string slice is valid while the site is borrowed. Try replacing the tail expression with `self.name`. The compiler will tell you the returned type differs from the signature. Restore the borrowing expression.
4. Now add a method `rename(&mut self, name: String)`. Write the test below in the existing test module first. See it fail to compile, implement the method, and run it again.

```rust
#[test]
fn rename_preserves_identity() {
    let mut site = Site::new("site-1".to_owned(), "Paris".to_owned());
    site.rename("Paris HQ".to_owned());
    assert_eq!(site.name(), "Paris HQ");
    assert_eq!(site.id(), "site-1");
}
```

<details><summary>Hint after your first attempt</summary>

Use `self.name = name;` inside the method. `mut` on the local binding permits an exclusive borrow for `rename`. While a shared borrow such as `let old = site.name();` is still needed by a later print, Rust will reject the intervening mutation. Move that print before the rename. If the caller truly needs the historical name afterward, that is a reason to take an owned snapshot with `to_owned()`.

</details>

## Checkpoint

Run `cargo fmt`, `cargo test`, and `cargo clippy --all-targets -- -D warnings`. Both tests should pass. Explain why `name()` can avoid an allocation while a method returning an independent historical name might need one. The ability to mutate a local `Site` in this drill changes only memory. Sending a change to Mist will eventually be an explicit request.

[Next · Types at the API boundary](02-types.md)
