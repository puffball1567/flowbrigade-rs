# flowbrigade Rust bindings

Rust bindings for FlowBrigade's experimental C ABI.

The Nim package remains the reference implementation. This crate is a thin,
safe wrapper around the exported C ABI and intentionally starts with the stable
subset already present in `include/flowbrigade.h`.

## Build

Build the FlowBrigade shared library from the main Nim project first:

```sh
nimble cabi
```

By default this crate links against `/tmp/libflowbrigade.so`. To use another
directory:

```sh
FLOWBRIGADE_LIB_DIR=/path/to/lib cargo test
```

## Example

```rust
use std::time::Duration;

use flowbrigade::TokenBucket;

let mut bucket = TokenBucket::new(10, Duration::from_secs(1), 20)?;
let decision = bucket.consume(1)?;

assert!(decision.allowed);
# Ok::<(), flowbrigade::Error>(())
```

## Current Surface

- ABI version and feature checks
- duration parsing and formatting
- fixed, linear, and exponential backoff policies
- token bucket limiter
- fixed-window limiter
- keyed fixed-window limiter
- bulkhead
- budget ledger
- timeout and deadline

The C ABI does not yet expose every Nim feature. GCRA and RetryAllowance should
be added here after they are exported through the C ABI.

