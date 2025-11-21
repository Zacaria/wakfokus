# Capture buffer stripes / IndexSizeError (Mac & Windows)

Context: Twice we hit preview corruption (striped / mangled thumbnails) and runtime errors like `IndexSizeError: sh value is not equal to height` when converting captured window pixels to RGBA for the calibration overlay.

## Symptoms
- Preview shows black/striped or tinted image even though capture succeeds.
- Browser throws `IndexSizeError` when creating `ImageData`.
- Raw buffers are longer/shorter than `width * height * 4` or include unexpected stride padding.

## Root cause
- Platform capture APIs (CGWindowListCreateImage on macOS, BitBlt on Windows) return BGRA buffers with per-row stride that can be larger than `width * 4`. Passing the raw buffer straight to the frontend causes mismatched lengths and wrong channel order/alpha.

## Fix pattern
1) Repack each row to the expected width: copy `row_bytes = width * 4` from each row using the source stride; pad/truncate per row to `row_bytes`.
2) Resize the packed buffer to exactly `width * height * 4`.
3) Swap B and R channels and force alpha=255 (many captures deliver premultiplied alpha).
4) Return the sanitized RGBA buffer to the UI.

Reference implementation (Rust): `apps/desktop/src-tauri/src/main.rs` in `frame_to_rgba`.

## Validation steps
- Log expected vs. actual buffer len (`width * height * 4` vs. `pixels.len()`).
- Check stride: `pixels.len() / height` and ensure per-row copy uses that stride.
- Verify preview renders correctly after BGR -> RGB swap and alpha normalization.

## When to reuse
- Any time a new capture path feeds images to the frontend (overlays, screenshots, previews) or platform APIs change. Use the repack-and-swap approach before encoding or sending pixels.
