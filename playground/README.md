# Browser playground

The [WebAssembly bindings](wasm/README.md) connect the compiler frontend to the browser build.
[Worker replies](reply.rv) use the SDK JSON writer. [The bridge](wasm/wire.rv)
supplies typed results and reuses the response buffer.
The scripts in this folder run examples and coordinate input, previews
and downloads. The [manual builder](../tools/build_docs.py) brings in
[lessons](../docs/tutorials/README.md) and the [API reference](../docs/api/README.md).

Run `make docs` to refresh the local site. Verify examples with
`node tests/browser/docs_api.cjs` and use [browser tests](../tests/browser/README.md)
for worker and target behavior.
