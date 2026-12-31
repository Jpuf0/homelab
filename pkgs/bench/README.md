# bench

A little terminal app that finds the fastest models and settings for the GPU rig.

```sh
ssh -t root@brontes bench
```

- **Enter** tests how fast a model is with the settings it has now.
- **a** asks it 36 questions and marks the answers.
- **t** tries different settings, then tells you what to change in `llama.nix`, if anything.

A test takes a few minutes, and nothing else can use the GPUs while it runs. Whatever model
was loaded before gets loaded again afterwards.

## Changing it

`cargo run -- --demo` runs it with made-up numbers on any machine.

To add quiz questions, edit `src/questions.rs`. To try other settings or values, edit the list at the top of `src/settings.rs`. How it
looks is all in `src/ui.rs`.
