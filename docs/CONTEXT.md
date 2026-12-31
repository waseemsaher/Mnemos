# Continue a project with fewer repeated excerpts

The desktop and extension prepare drafts you can review, edit and copy. The desktop and CLI can also skip excerpts you personally confirmed sharing with an ongoing conversation. This optional workflow never connects to a provider. It applies only when you explicitly say the destination still has those excerpts.

## On the desktop

[See the Arabic handoff controls with fictional data in the desktop renderer.](desktop/handoff-ar.png)

1. Open **Context builder**, pick a project and select **Continue an existing chat**. Give this one conversation a short alias such as `trail-07`. Use separate aliases for different chats, accounts and platforms. Choose how long confirmations should last.
2. Start with a full preview. Check the text, sources and intended recipient. Excluding a source keeps it out of future drafts in this builder until you restore the exclusions, switch projects or leave the builder.
3. Choose **Allow manual sharing** if necessary. Use **Copy context** and paste the unchanged text into the intended chat. A copy alone never records a handoff. The app cannot verify what you pasted. If you edited the draft or are unsure, leave it unconfirmed.
4. After pasting, check **I pasted the unchanged text** and choose **Record handoff**. A change to the request, privacy profile or selected content can prevent confirmation. **Privacy** shows the local running totals.
5. Next time, reuse the alias and check **This chat still has the earlier excerpts** only after checking that conversation. Prepare a new preview. Leaving the box unchecked always gives a full preview. **Clear confirmations** removes the saved fingerprints for this project and alias. It leaves the vault totals and any external copies intact.

### Editing before copying

The desktop and extension check the edited text for likely credentials, email addresses and invisible Unicode direction controls. Ordinary Arabic and English text can be mixed. On the desktop, **Remove direction controls** edits the draft only. Check the new reading order and the account you plan to use before copying. Pattern checks can miss private details or flag harmless text. They apply to the app's copy action and cannot prevent manual selections, screenshots or clipboard history.

## Choose a budget

Use the project ID from `mnemos projects` and an estimate such as 250, 500, 1000, 2000 or 5000. Any integer from 1 to 5000 is accepted. The byte estimate rounds UTF-8 length divided by three up to the next whole number. Tokenization depends on the model, and labels and JSON framing outside the prepared text add overhead.

| Level | Approximate cap | Selection |
| --- | ---: | --- |
| 0 | 30 | Project name and a short excerpt when space permits |
| 1 | 150 | Short extracts |
| 2 | 500 | Decisions and recent excerpts |
| 3 | 2,000 | Longer technical detail |
| 4 | 5,000 | Longer source extracts on demand |

The smaller of the selected budget and the level cap applies. A tiny budget or missing eligible sources can produce an empty preview. Context uses up to 40 candidates. Use `--query` to find a specific topic, `--conversation` to select one source and repeated `--exclude MESSAGE_ID` flags to omit individual records. Review the numbered sources. Excerpts are untrusted quotations and may be incomplete. A decision and an assistant suggestion have different status. The latter cannot become a confirmed preference through retrieval.

## Explicitly record an unchanged handoff

Use a different, non-personal alias for each receiving app, account and thread. The example uses a fictional destination, `desk-04`. It is a local label. Mnemos cannot authenticate an external destination or check its retention settings.

```sh
mnemos --vault demo.vault context --project 1 --destination desk-04 --level 2 --budget 500
```

Inspect the entire `text` string, intended destination and `sources`. The preview returns a `review` value when text is available. No history has been recorded. If you manually pasted the **exact** text, repeat the command with the review value. When you changed the text or are uncertain, skip confirmation.

```sh
mnemos --vault demo.vault context --project 1 --destination desk-04 --level 2 --budget 500 --confirm-shared REVIEW_CODE
```

The owner command rebuilds the draft from a single vault snapshot. A changed profile, source, destination, filter or budget invalidates the confirmation. The review code detects a change to the draft. It grants no access. To change the 60-minute lifetime, use the same `--valid-minutes` value from 1 to 1440 in the preview and confirmation.

When you know the same destination conversation still contains those excerpts, request a delta explicitly.

```sh
mnemos --vault demo.vault context --project 1 --destination desk-04 --retained
```

Only matching excerpts with a current confirmation and adequate previously quoted length can be suppressed. A changed quote, higher detail level or different alias can result in repeated material. An empty draft means no new excerpts were selected in the current window. Omit `--retained` whenever earlier context might have been removed or compressed. To remove a destination’s confirmations, run the following command.

```sh
mnemos --vault demo.vault clear-handoffs --project 1 --destination desk-04
```

## Privacy and limits

- The encrypted vault stores a digest of the local alias, source IDs, excerpt fingerprints, quoted byte counts and expiry. The feature stores no additional transcript text. Expired rows are ignored and reclaimed on the next confirmation. There are at most 4,096 rows per vault and at most 512 are considered per destination.
- Forgetting, reclassifying, moving or revising a source invalidates its confirmation. Encrypted backups and restores omit the per-source confirmations. Portable exports omit them too. Incognito, Local Only and restricted clients cannot use the confirmation workflow. Local owner previews without a destination remain available.
- `mnemos privacy` reports local totals for manually confirmed drafts and their estimated tokens. These totals do not count arbitrary clipboard use or establish actual provider charges or savings. A second confirmation of a full preview counts as another reported handoff. No analytics leave the vault.
