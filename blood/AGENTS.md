# Working on SIPcore

These instructions apply to `blood/`, including changes prepared by PR Worker. Read the [architecture decision](SIPCORE.md), [plugin contract](PLUGIN-CONTRACT.md) and [delivery plan](ROADMAP.md). The [quick start](README.md) describes the current executable.

## Placement rule

**Every proposed addition to SIPcore must explain why a plugin cannot reasonably implement it.**

- Implement the host and native SDK in Blood. Prefer Blood for first-party domain packages. External clients can use other languages through versioned contracts.
- Put business behavior in its plugin. Keep provider clients and transport details behind adapters. Wire concrete implementations in the app. The kernel must work without business packages.
- For a kernel or SDK addition, include the shared invariant, the plugin approach considered, the reason it falls short and a regression test. Verify that unrelated features still work with the plugin disabled.
- Preserve the Rust reference, current migration history and existing web contracts. Separate a proposed change in behavior from a port of existing behavior.

## Preparing a change

Follow the assigned scope. For queued work use [issue #82](https://github.com/jesseakc/sip/issues/82), check the actual branch and existing claims, and preserve active leases. A historical proposal or worker report does not establish implemented behavior.

Run `./blood/verify.sh` from the repository root for implementation changes. Include a positive case, a direct denial after discovery and a relevant failure case. Use synthetic records. Check that events contain no private inputs. For documentation changes verify links and any commands or examples that changed.

## Review evidence

Include the following in the pull request.

- The operation, affected package and relevant proposal.
- Why the change belongs there, including the placement rule above for host changes.
- The tested revision, toolchain, commands, results and remaining gaps.
- Compatibility, disablement and rollback behavior for changes that affect stored data or callers.

Keep the [development log](DEVLOG.md) and [progress tracker](../docs/PROGRESS.md#blood-prototype) accurate when behavior changes. Preserve independent Repogan review and human merge approval. Do not merge automatically.
