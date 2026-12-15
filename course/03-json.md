# 3 · From JSON to domain types

**Goal** — Turn untrusted JSON bytes into a value the rest of the SDK can rely on. Make a conscious choice about what a missing field means.

Enable Serde derives and UUID decoding in `sdk/`.

```sh
cargo add serde@1 --features derive
cargo add serde_json@1
cargo add uuid@1 --features serde
```

## Decode a wire representation

A TypeScript interface disappears at runtime. A Rust struct deriving Serde's `Deserialize` gets code that checks types while it reads data. A wire struct can follow the service's optional fields while a domain type enforces what a particular operation promises its caller. The pinned `site` schema lists properties without making `id` and `name` universally required. For the inventory operation, choose what to do with a record missing either. This lesson returns an error that names the field. A raw JSON operation later can still expose such a record for diagnostics. [Pinned schema](https://github.com/mistsys/mist_openapi/blob/41b0b1b1e1e89ea70e8f6cc5c13c48994c267eef/mist.openapi.json) · [Serde field attributes](https://serde.rs/field-attrs.html)

In `ids.rs` add `serde::Deserialize` to the derive list for `SiteId` and add `#[serde(transparent)]` to the struct. A transparent newtype decodes the same JSON scalar as its inner value. In a new private `src/models.rs` module, implement the conversion from the wire type into a site.

```rust
use crate::{Site, SiteId};
use serde::Deserialize;

#[derive(Deserialize)]
pub(crate) struct WireSite {
    id: Option<SiteId>,
    name: Option<String>,
}

impl TryFrom<WireSite> for Site {
    type Error = &'static str;

    fn try_from(raw: WireSite) -> Result<Self, Self::Error> {
        let id = raw.id.ok_or("missing site id")?;
        let name = raw.name.ok_or("missing site name")?;
        Ok(Self::new(id, name))
    }
}
```

`Option<T>` is `Some(T)` or `None`. `ok_or` turns an absent value into the supplied error. `?` unwraps an `Ok` for the next line, or returns an `Err` from the enclosing function, converting the error type when needed. It resembles a Go `if err != nil { return … }` at each fallible step. On this *read* path, a missing field and JSON `null` have the same result with `Option`. On an *update* path, omission can mean “preserve” and null can mean “clear.” Design separate request models when the wire contract distinguishes them.

Add `mod models;` in `lib.rs`. Put the following unit test in `models.rs` inside `#[cfg(test)] mod tests { use super::*; … }`. For a crate under `sdk/`, the relative path below is from `sdk/src/models.rs`. The fixture stays with the course. Lesson 9 deals with files that must ship inside the crate archive.

```rust
#[test]
fn decodes_inventory_and_accepts_new_fields() {
    let input = include_str!("../../course/labs/sites.json");
    let wire: Vec<WireSite> = serde_json::from_str(input).unwrap();
    let sites: Result<Vec<Site>, _> = wire.into_iter().map(Site::try_from).collect();
    let sites = sites.unwrap();
    let names: Vec<_> = sites.iter().map(Site::name).collect();
    assert_eq!(names, ["Paris", "Lyon", "Lille"]);
}
```

`Vec<T>` is a growable sequence. `into_iter()` moves each wire value into the conversion. `collect` on an iterator of `Result` can produce a single `Result<Vec<_>, _>` and stop at the first error. The second pass uses `iter()` to borrow the sites. The names borrow data owned by that vector. Returning the names alone from this function would leave them referencing dropped storage.

## Exercise the two failure boundaries

| Input | Expected observation |
| --- | --- |
| `[{"name":"Paris"}]` | JSON decoding succeeds. Conversion reports `missing site id`. |
| `[{"id":19,"name":[]}]` | Serde returns a decoding error. No valid list is returned. |
| `[]` | A successful, empty list. |
| The third record of `sites.json` | The extra `future_field` does not break a valid site. |

Write one test per row. Then introduce a generic `Page<T>` with `items: Vec<T>`. Instantiate `Page<Site>` for inventory and `Page<String>` in a small test. Generics express the relation between the items the caller supplies and the items it gets back. In lesson 5 you'll add the continuation data once for all item types.

**Design exercise** — Choose between failing a whole inventory and yielding a per-record error. Sketch both return types and write the consuming loop for the monitoring script you would actually maintain. Record your choice and its cost. The following lessons use the whole-page error contract.

**Checkpoint** — `cargo test` passes for all four inputs. Explain which failures arise during deserialization, which arise from the inventory contract, and why existing consumers can keep reading after Mist adds a field. [Serde derives](https://serde.rs/derive.html) · [Next · An asynchronous HTTP client](04-http.md)
