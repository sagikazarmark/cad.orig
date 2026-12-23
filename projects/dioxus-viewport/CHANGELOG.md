# Unreleased · 0.1.0 candidate

- The three shipping packages can be packaged together with no path patches.
  The experimental three-d host is a separate, unpublished demo manifest.
- Added optional orientation, grid, dimensions, hover and x-ray context.
  Keyboard navigation, two-contact gestures and fresh-canvas retry are
  available on the Web component. Mount-level diagnostic callbacks can
  change between frames.
- Coincident triangles now honor first-body order in the solid pass.
  Picks exclude the far plane. Zero-sized views reset backing to 1×1.
  Classic colors on linear targets are encoded for display. Review
  screenshot baselines. Floor depth and edge bias have changed.
- `Streams::new` is fallible. Invalid normals, insufficient world precision,
  excessive import sizes and invalid target settings may now be rejected.
  Treat public struct literals and pre-1.0 feature names as unstable.
- WebGL2 fallback covers acquisition. A connected WebGPU browser missing
  `getConfiguration`, device error events or the loss promise reports an
  initialization failure. Use a `webgl`-only build on affected browsers.
- Release remains on hold pending the gates in [RELEASE](RELEASE.md).
