# Token program fixtures

Pinned SPL Token and Token-2022 ELFs used by the token and CPI cases.

| File | Program | Version | SHA-256 |
| --- | --- | --- | --- |
| `spl_token-3.5.0.so` | SPL Token | 3.5.0 | `7b44674b9704fa7640fbebfac68389f338b500b8c2bc29175c27ed66838b5a3c` |
| `spl_token_2022-11.0.0.so` | Token-2022 | 11.0.0 | `495e9d7680dd555cb126a6a8e5464af5be9b01f02f2cd70634352722d22e3cad` |

Both files are copied unchanged from the `litesvm` 0.18.2 crate, which ships
them as test fixtures. The upstream programs are Apache-2.0 licensed.

These are loaded as non-builtin programs in the qedsvm cases. The Agave baseline
also loads them as ELF programs instead of using its native builtin, so both
sides run the same bytes. That keeps the comparison about the VM, not about
which loader path each side took.

Cases that reference a token program ID as a step account must declare the
program in `[[programs]]`. The harness excludes declared program IDs from the
watch set because loader accounts are not program state.
