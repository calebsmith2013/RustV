# Night Pass

Run the visitor desk with a Lantern SDK.

```sh
rustv test
rustv run
```

Edit the form, try the display options and issue a pass. You can also
render the initial frame without opening a window.

```sh
rustv preview . -o desk.png
```

Change the field definitions in `visit`, the submission logic in
`edit_desk` and the drawing in `ticket`. The test drives the form with
synthetic input. For a separate point-and-click layout designer, use
`rustv new --form DIRECTORY` to start another project.
