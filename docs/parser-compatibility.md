# Parser Compatibility Notes

## Additional Layer Info Length

PSB Additional Layer Info blocks are expected to use 8-byte length fields, while
some real-world PSB files still appear with PSD-style 4-byte block lengths.

The parser supports both forms. For PSB, it evaluates both candidate block
boundaries and accepts the one that lands on the next `8BIM`/`8B64` block
signature or on the end of the layer extra-data section.

Current regression coverage includes:

- PSB block with strict 8-byte length.
- PSB block with 4-byte compatibility length.
- Mixed PSB layer extra data containing both 4-byte and 8-byte Additional Layer
  Info length blocks.

When adding real fixtures, prefer samples that cover Photoshop-native PSB,
Photopea/Krita-like variants, and blocks larger than 4 GiB if such samples are
available.

## Descriptor Fields

Descriptor parsing is intentionally best-effort in the first parser version.
The parser currently attempts:

- RGB fill color from `SoCo`.
- RGB stroke color from `vscg` / `vstk`.
- RGB text color from `TySh` / `tySh`.
- Shape corner radius from `vogk`.

If a descriptor does not match the supported lightweight patterns, the output
keeps the corresponding field as `null` and records a structured warning. This
is expected behavior for first-version compatibility, not a fatal parse error.
