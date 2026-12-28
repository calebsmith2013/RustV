# Train a shape classifier

Train a small dense network on generated images. The samples and initial
weights are deterministic. The project needs no network or dataset download.

```sh
rustv test
rustv run -- marks.model
```

The program writes a model, reads it back and checks predictions on a
second dataset. Each row of the confusion matrix shows one actual class.
The diagonal counts correct predictions. Run `rustv run` to keep the
encoded model in memory.

Change the noise in `marks` or the hidden layer in `train`. Keep the
validation seed separate from training and check the held-out score
again. If you increase the network size, review the model file read limit.
