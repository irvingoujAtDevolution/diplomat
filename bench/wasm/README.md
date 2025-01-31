# WASM_benchmarking for `IronVNC`

This folder houses WASM benchmarks for IronVNC. 

This benchmark suite is copied from the [wasm-bindgen benchmarks][wasm-bindgen].

[wasm-bindgen]: (https://github.com/rustwasm/wasm-bindgen/blob/c35cc9369d5e0dc418986f7811a0dd702fb33ef9/benchmarks/README.md)

## Building and Running

```
$ cd wasm
$ wasm-pack build --release --target web
```

Next, use your favorite static file server to host the current directory. For
example using the [`https` crate](https://crates.io/crates/https):

```
$ http
```

Then open up a web browser and view http://localhost:8000, for example.

You should be presented a page with `(run)` links, where when you click
them it will execute the benchmark and then display the result.

## Benchmark Architecture

Benchmarks are listed one by one in `index.html` where a `td` exists 
for each benchmark. In `index.js` each of the `td`'s `id` properties 
are hooked up to an actual function to benchmark, depending on 
what's being benchmarked.

Relevant files are:

* `index.html` - the page showing all benchmarks
* `index.js` - the driver JS for all benchmarks
* `src/lib.rs` - the Rust/`wasm-bindgen` functions we're benchmarking
* `utils.js` - the helper JS functions 