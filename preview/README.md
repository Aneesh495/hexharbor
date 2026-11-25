# Single-file browser edition

This build embeds the existing Rust game engine as WebAssembly. It supports
the four original modes with bots or pass-and-play on one device. Browser
storage holds the local save and its room record. Closing the file does not
affect a separately running Node room server.

Build with Rust 1.88.0 and its `wasm32-unknown-emscripten` standard library
component. The build uses the toolchain's bundled linker, TypeScript, and
Python. It links the Rust archive to a single-threaded browser adapter, so
the emitted file has no Emscripten or Node runtime dependency.

```sh
rustup target add wasm32-unknown-emscripten --toolchain 1.88.0
make portable-test
```

Open `preview/target/HexHarbor-Play.html` in a current browser. The optional
`PORTABLE_OUT` variable selects another HTML output path. The parity test
runs four complete six-seat matches through the WebAssembly engine and native
worker, comparing all commands, periodic public views, and final replay frames.
