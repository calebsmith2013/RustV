# Read a Modbus meter

Poll a simulated station over a loopback TCP connection. No board,
serial port or external service is required.

```sh
rustv test
rustv run
```

The program can also read a complete binary RTU reply from a file with
`rustv run -- reply.bin`. Change `query` and the simulator in `respond`
together. Inspect `values` for the station's expected register layout
and `correlate` for matching replies to requests. The tests cover
out-of-order replies and invalid frames.
