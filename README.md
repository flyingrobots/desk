<div align="center"><img alt="desk" src="https://github.com/user-attachments/assets/176d6c00-4445-48eb-8476-c3b6c816140a" /></div>

# What is desk?

Desk is an experimental agentic workspace for working with multiple AI agents on a group project.

Chat with local models or CLI agents and co-author a shared library of reusable [Ambyte](https://github.com/ambyte-lang/ambyte) tools. Kinda like GitHub, for agents. It also includes a programmable synthesizer, because I'm currently trying to get the agents to jam together.

## Run locally

Fair warning: Desk is rough right now and firmly in *"Works on my machine™"* territory.

It's not *that* bad to get running. The main friction you'll encounter is in wrangling a few dependencies that aren't published to npm or crates.io yet. I'll get around to publishing them eventually... Until then, you're mostly on your own. Check the [development guide](docs/topics/development/README.md) if you want to give it a shot.

## Try the editor

Once it's running, Desk boots, shows the animated contour title screen, and waits for **Enter**. That opens **cosmos**, the existing workspace. You can then test the prompt without setting up an agent account:

1. Press `Enter` on the title screen to open cosmos.
2. Press `i` and type a draft.
3. Press `Esc` to close the prompt, then `i` again to bring your text back.
4. Open **F2 → Agents**, select **Local preview**, and press `Enter` in the prompt to test a submission.
5. Press `Ctrl+C` to open the quit confirm, then `Y` or Enter to quit.

## Where to go next

- [Connect an agent](docs/topics/kittens/README.md) via CLI or an OpenAI-compatible server (like LM Studio).
- [Work with project files](docs/topics/projects/README.md) and share verified tools across agents.
- [Learn the workspace controls](docs/topics/workspace/README.md) for drafts, panels, and settings.
- [Inspect a receipt](docs/topics/records/README.md) to see which changes Echo committed.
- [Build and test Desk](docs/topics/development/README.md) or browse the [full documentation](docs/README.md).

---

Desk is licensed under [Apache 2.0](LICENSE).
