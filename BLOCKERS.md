# Blockers and open items

Items that could not be completed or verified in this workspace, with what is needed to close each.

| # | Item | Why blocked | What closes it |
|---|---|---|---|
| 1 | Build `glyph.exe`, the zip and the NSIS installer for Windows | The workspace is Linux x86-64. The `x86_64-pc-windows-msvc` target is installed for rustc, but there is no MSVC linker; `x86_64-pc-windows-gnu` has no `x86_64-w64-mingw32-gcc`. PowerShell, NSIS (`makensis`) and Wine are not installed. | Run `scripts\build-windows.ps1 -Package` on a Windows 10/11 x64 machine with Rust, MSVC Build Tools and (optionally) NSIS. See `docs/RELEASE.md`. |
| 2 | Execute `scripts/verify-windows.ps1` | Same as #1; smoke mode needs a Windows desktop session. | Run it on Windows after #1; every check should print `[PASS]`. |
| 3 | Windows `ffmpeg.exe` / `ffprobe.exe` in the package | `.tools/ffmpeg/bin/ffmpeg` is a Linux ELF binary; the Windows executable cannot be fetched or built here (no cross-toolchain). | Place a Windows x64 FFmpeg build at `.tools\ffmpeg\bin\ffmpeg.exe` before packaging. |
| 4 | Real-GPU verification of the post shaders | No Vulkan loader/driver in the container, so wgpu uses the NOOP validation backend. Shaders compile and pipelines validate, but pixel parity between GPU and CPU grade has not been observed on a real adapter. | Run `cargo test -p glyph-tests --test render gpu_post` and `glyph --gpu` on a machine with Vulkan or Direct3D 12; the test then compares GPU vs CPU grade (≤ 3 per channel). |
| 5 | Visual review of the GPUI window | No display server and no Windows desktop here. Layout, overflow and contrast of the window were not inspected; only source-level checks, unit tests and scripted smoke runs exist. | Launch `glyph.exe` on Windows; check Studio, Flow, Media at 1440×900 and smaller. |
| 6 | Live generative provider calls | No ComfyUI server and no hosted endpoint/credentials in the workspace. Only protocol shape (workflow JSON, request/response parsing), credits and refund logic are tested. | Start ComfyUI locally and run a preset, or set `GLYPH_AI_BASE_URL` + key env var with sign-in enabled. |
| 7 | Deep links and MCP tools from the reference product | These are features of the reference web product (URL parameters, remote tool calls). The native desktop specification does not use URLs; no MCP server was requested. | Decide whether they are in scope; functions to build them on exist (`glyph_presets::recipe`, `glyph_render::pipeline`). |
| 8 | `LICENSE` file | `Cargo.toml` declares `Apache-2.0`; the licence text and third-party notices (DejaVu fonts licence is in `assets/fonts/DejaVu-LICENSE.txt`; FFmpeg's own licence for the bundled binary) were not added. | Add `LICENSE` (Apache-2.0 text) and an FFmpeg licence copy next to the bundled binary. |
| 9 | Mode WGSL shaders (`shaders/ascii`, `geometric`, …) | The 91 modes are implemented in Rust on the CPU and covered by golden tests; the empty shader folders are placeholders from the original scaffold. Porting them to GPU was not part of the crop/GPU-post/golden/benchmark/doc milestones and would change output. | Decide if GPU mode rendering is wanted; it is a new feature (see `FEATURE_MATRIX.md`). |
| 10 | Git push / GitHub | No remote is configured and this chat is not linked to a GitHub repository. | Connect GitHub (Settings → Connectors) with a repository, then push. |

Non-blockers worth noting: no git remote, benchmark numbers come from a shared virtualised container, and `benchmarks/` results should be re-measured on the release machine.
