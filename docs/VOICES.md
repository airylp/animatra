# Voices

Characters speak with generated voices, made on your computer: free, without accounts and without sending
the script anywhere. There are 10 voices, and they speak English, Spanish and French.

## First time

The voices are a separate download of 135 MB. Use the button in **Project → Voices**, or:

```sh
animatra voices
```

They work on Windows and Linux (Intel/AMD and ARM) and on macOS (Intel and Apple Silicon). No graphics card
is needed. FFmpeg must be installed, as for exporting.

## How they work

- Every character gets a voice according to its description. Change it in **Characters → Look → Voice**:
  speaker, pitch, speed and effect (robot, radio, giant).
- The lines are recorded by themselves when the script or a voice changes. The shot adjusts to the length of
  the line, unless you chose a longer duration.
- The mouth follows the volume of the sound, also with recorded voices.
- To use your own recording, choose the shot and **Use a recorded voice**. It replaces the generated one.
- Your assistant can do all this too: "give Tuercas a deeper, slower voice".

The lines are saved in the `voices` folder next to the project. Take it with the project and it will sound
the same on a computer without the voices.

## License

The voices are [Supertonic 3](https://huggingface.co/Supertone/supertonic-3), under OpenRAIL-M, and the engine
is [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), under Apache 2.0. Commercial use is allowed, with
conditions. Among them: **say that the voices are machine-generated** (a line in the description of the video
is enough) and do not use them to impersonate or harm anyone. Animatra downloads them; it does not include them.
