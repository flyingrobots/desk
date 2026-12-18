# Desk

Desk is an experimental agentic workspace. I just wanted to see what it'd be like to work together with multiple agents on a group project. So far, you can chat with local models or CLI agents, and they can write a shared library of reusable [Ambyte](https://github.com/ambyte-lang/ambyte) tools that you all build together. It's kind of like GitHub, for agents. There's also a programmable synthesizer, and I'm currently trying to get the agents to jam together.

## Run locally

Currently, it's rough. But, if you wanna check it out, well... Honestly, I'm just gonna say you're kinda on your own, for now, to be honest. _"Works on my machine™!"_

It's honestly not that bad. The worst part is probably dealing with dependencies I've got that aren't published on npm or crates.io yet. I'll get around to it eventually.

## If you get it running, try the editor

Press **i** and type a draft. Press **Esc** to close the prompt, then **i** to bring your text back. To try a submission without an agent account, select **Local preview** under **F2 → Agents** and press **Enter** in the prompt. Press **Ctrl+C** to quit.

## Where to go next

- [Connect an agent](docs/topics/kittens/README.md) using a CLI or an OpenAI-compatible server such as LM Studio.
- [Work with project files](docs/topics/projects/README.md) and share a verified tool across agents.
- [Learn the workspace controls](docs/topics/workspace/README.md) for drafts, panels and settings.
- [Inspect a receipt](docs/topics/records/README.md) to see which changes Echo committed.
- [Build and test Desk](docs/topics/development/README.md) or explore the [full documentation](docs/README.md).

Desk is licensed under [Apache 2.0](LICENSE).
