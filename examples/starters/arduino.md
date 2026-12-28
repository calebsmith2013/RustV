# Blink on an Arduino Uno

Build an Intel HEX image for the ATmega328P with the SDK board compiler.

```sh
rustv-arduino uno main.rv blink.hex
```

This command only writes an image. It does not flash a device. Use
the image in an Uno simulator to observe the built-in LED on pin 13.
The initial program changes the LED every 500 milliseconds.

Change the two delays in `cycle` to set the on and off intervals.
The board runtime calls `setup` once before the first cycle. Rebuild
with `rustv-arduino` after each edit.
