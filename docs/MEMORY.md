# Decisions and corrections

Memories are explicit notes with a type, status and source. Imported assistant messages remain assistant messages. Mnemos does not infer facts or preferences in the background.

Use a new demo vault and a fictional project. In this example the first project has ID 1. The first imported transcript is the source. Use the returned IDs in your own vault.

```sh
mnemos --vault demo.vault import examples/madar.json --project 1
printf '%s\n' 'Store route edits offline.' > note.txt
mnemos --vault demo.vault remember note.txt --project 1 --kind decision --status decided --source-conversation 1 --tag offline --pinned --shareable
mnemos --vault demo.vault memories --project 1
```

A new private note stays in local search. Use `--shareable` deliberately. A sensitive source, a likely secret or an unconfirmed suggestion still prevents sharing. An expiration removes a note from shareable retrieval without deleting its history. Dates are UTC Unix seconds.

For a note returned as ID 3 at version 1, first read the note. Replace all fields, specifying sensitivity, status, tags and pinning again. The default on replacement is private.

```sh
mnemos --vault demo.vault memory 3
printf '%s\n' 'Store each route edit in its own local transaction.' > correction.txt
mnemos --vault demo.vault revise 3 correction.txt --version 1 --kind decision --status decided --pinned --shareable --tag offline
mnemos --vault demo.vault memory 3 --history
```

If another client has edited the note, inspect the current value and reconcile it before retrying. Up to 20 previous versions are retained in the encrypted vault. The original text files are outside Mnemos and require separate protection. See [field definitions and deletion behavior](API.md).
