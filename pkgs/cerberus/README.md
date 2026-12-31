# cerberus

Checks a model's tool calls before they run, in case a web page has tricked it into doing
something you never asked for. It sits between the chat page and llama-server.

- **Searches and reading files** in the sandbox always run.
- **Links** that you typed, or that came from a search, always open.
- **Everything else** gets checked by the model itself, in a separate chat that sees what you
  asked for and what it's about to do, but not the web pages it's been reading. That way a page
  can't talk to the guard directly.

Each call is allowed, blocked, or put to you with an Allow / Deny box on the page. Apps other than
the chat page can't show the box, so there the model asks you in the chat instead.

It will get some wrong, so the sandbox still matters. It can't see tools that run in your
browser, or anything that talks to llama-server from the rig itself.

It also shows the model its memories at the start of each chat (see `src/memory.rs`), and checks
anything it wants to add or remove, so a web page can't plant fake ones.

## Using it

```sh
journalctl -u cerberus -f          # watch what it allows and blocks
cerberus --test qwen4-35b-a3b      # see how well a model does as the guard
```

When it gets something wrong, add it to `src/examples.rs`. What the guard is told to look for
is at the top of `src/guard.rs`.
