# Local evidence archive · 22 December 2026

[Part-Studio-M6.2.zip](../../Part-Studio-M6.2.zip) · 4,700,890 bytes.
SHA-256 `84886db50f6256352433252d2b58f72daa3d3876b3801cda61a955f4be4dfda1`.
Keep private. The [decision](decision.md) applies to the tested application
at `63256a8bab5df862925d5932bd363a27637e7eca`. Checks at
`c3217736952237f3bc2b9ad05622902ebb4044b3`, recorded evidence at
`5f22bfb2ef90387da392c1edd7db5ac3fc95f903`.

The archive contains 513 entries including its checksum manifest.
Of those, 126 are STEP, 126 STL, 130 Core 3MF and 13 screenshots.
It includes synthetic Designs, project and rescue backups, command logs,
measurements, reader scripts and instructions. The archive omits browser
profiles, application binaries and private reference models.

* `just editor-artifact` passed in a fresh extraction. Checked local
  reader versions and SHA-256 sums, reran the summary and independently
  reread all 382 geometry files. The geometry report matched byte for byte.
* Ran `just editor-readers` on a second disposable extraction with the
  matching CLI. The four parity files and regenerated geometry report
  matched the checked-in evidence byte for byte.
* Checked unique relative paths, manifest coverage, all included scripts
  against the checkout and selected path and credential markers including
  decompressed 3MF members. Download bytes can vary between runs. Compare
  measurements and source on regeneration.

See [testing](testing.md) for the reader environment and reproduction.
